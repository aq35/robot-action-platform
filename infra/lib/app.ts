import * as cdk from 'aws-cdk-lib';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecs from 'aws-cdk-lib/aws-ecs';
import { NetworkStack } from './network-stack';
import { AuthStack } from './auth-stack';
import { AppConfigStack } from './appconfig-stack';
import { GithubOidcProviderStack } from './github-oidc-provider-stack';
import { GithubOidcRoleStack } from './github-oidc-role-stack';
import { EcrStack } from './ecr-stack';
import { DatabaseStack } from './database-stack';
import { FargateServiceStack, DeploymentStrategy } from './services/fargate-service-stack';
import { ServicePipelineStack } from './pipeline-stack';

// One entry per microservice. Add a new service by adding a line to SERVICES —
// its own ECR repo, OIDC deploy role, ECS service and release pipeline all
// follow. Set `database` if the service owns its own Aurora database
// (database-per-service — see docs/adr/0004).
/** The GitHub repository whose Actions may push images (owner/name). */
export const DEFAULT_REPO = 'aq35/robot-action-platform';

export interface ServiceConfig {
  name: string;
  containerPort: number;
  healthCheckPath: string;
  database?: { name: string };
  /** Other services (already earlier in this array) this one calls directly; injects `<NAME>_SERVICE_URL`. */
  dependsOn?: string[];
}

// /health/ready (not /health/live): the ALB should only route to tasks that
// are actually ready, not merely alive (see pkg/httpserver, docs/architecture/reliability-checklist.md).
export const SERVICES: ServiceConfig[] = [
  { name: 'sample-service', containerPort: 8080, healthCheckPath: '/health/ready' },
  {
    name: 'ledger-service',
    containerPort: 8080,
    healthCheckPath: '/health/ready',
    database: { name: 'ledger_service' },
  },
  {
    name: 'user-service',
    containerPort: 8080,
    healthCheckPath: '/health/ready',
    database: { name: 'user_service' },
  },
  { name: 'admin-bff', containerPort: 8080, healthCheckPath: '/health/ready', dependsOn: ['user-service'] },
];

export interface ServiceStacks {
  config: ServiceConfig;
  ecr: EcrStack;
  oidcRole: GithubOidcRoleStack;
  database?: DatabaseStack;
  fargate: FargateServiceStack;
  pipeline: ServicePipelineStack;
}

function serviceUrlEnvVarName(serviceName: string): string {
  return `${serviceName.toUpperCase().replace(/-/g, '_')}_URL`;
}

/**
 * Builds every stack of the app. Shared by bin/infra.ts (synth/deploy) and the
 * architecture tests in test/, so the tests check exactly what gets deployed.
 */
export function buildApp(app: cdk.App, services: ServiceConfig[] = SERVICES): ServiceStacks[] {
  const env = { account: process.env.CDK_DEFAULT_ACCOUNT, region: process.env.CDK_DEFAULT_REGION };

  // NOTE: must equal the GitHub repository (owner/name); the OIDC roles trust only it.
  // An infra test compares this with the actual remote (GITHUB_REPOSITORY in CI).
  const repo = app.node.tryGetContext('repo') ?? DEFAULT_REPO;
  // cdk deploy -c deploymentStrategy=blueGreen   (default: rolling)
  const deploymentStrategy: DeploymentStrategy =
    app.node.tryGetContext('deploymentStrategy') === 'blueGreen' ? 'blueGreen' : 'rolling';
  // cdk deploy -c manualApproval=false   (default: true)
  const requireManualApproval = app.node.tryGetContext('manualApproval') !== 'false';
  // cdk deploy -c allowDatabaseDeletion=true   (default: false — see docs/adr/0017)
  const allowDatabaseDeletion = app.node.tryGetContext('allowDatabaseDeletion') === 'true';

  const network = new NetworkStack(app, 'NetworkStack', { env });

  const auth = new AuthStack(app, 'AuthStack', {
    env,
    domainPrefix: 'turbo-octo-funicular-sample', // must be globally unique; change before deploying
    callbackUrls: ['https://example.com/callback'],
    logoutUrls: ['https://example.com/logout'],
  });

  // Shared feature-flag foundation (no flags defined yet — see docs/adr/0004).
  new AppConfigStack(app, 'AppConfigStack', { env });

  // Singleton: only one GitHub OIDC provider can exist per AWS account.
  const oidcProvider = new GithubOidcProviderStack(app, 'GithubOidcProviderStack', { env });

  const fargateServicesByName = new Map<string, FargateServiceStack>();
  const built: ServiceStacks[] = [];

  for (const svc of services) {
    const ecrStack = new EcrStack(app, `Ecr-${svc.name}`, { env, serviceName: svc.name });

    // Scoped to GitHub Actions runs under this service's own `environment:` —
    // a push job for one service can never assume another service's role.
    const oidcRole = new GithubOidcRoleStack(app, `GithubOidcRole-${svc.name}`, {
      env,
      serviceName: svc.name,
      repo,
      githubEnvironment: `${svc.name}-deploy`,
      oidcProviderArn: oidcProvider.provider.openIdConnectProviderArn,
      ecrRepository: ecrStack.repository,
    });

    const databaseStack = svc.database
      ? new DatabaseStack(app, `Database-${svc.name}`, {
          env,
          serviceName: svc.name,
          vpc: network.vpc,
          databaseName: svc.database.name,
          allowDeletion: allowDatabaseDeletion,
        })
      : undefined;

    const containerEnvironment: Record<string, string> = {
      COGNITO_REGION: cdk.Aws.REGION,
      COGNITO_USER_POOL_ID: auth.userPool.userPoolId,
    };
    if (databaseStack && svc.database) {
      containerEnvironment.DB_HOST = databaseStack.cluster.clusterEndpoint.hostname;
      containerEnvironment.DB_PORT = databaseStack.cluster.clusterEndpoint.port.toString();
      containerEnvironment.DB_NAME = svc.database.name;
    }
    for (const depName of svc.dependsOn ?? []) {
      const dep = fargateServicesByName.get(depName);
      if (!dep) {
        throw new Error(`${svc.name} depends on "${depName}", which must come earlier in the services array`);
      }
      // Internal ALB URL: service-to-service calls stay inside the VPC (docs/adr/0014).
    containerEnvironment[serviceUrlEnvVarName(depName)] = dep.internalUrl;
    }

    const containerSecrets = databaseStack
      ? {
          DB_USER: ecs.Secret.fromSecretsManager(databaseStack.cluster.secret!, 'username'),
          DB_PASSWORD: ecs.Secret.fromSecretsManager(databaseStack.cluster.secret!, 'password'),
        }
      : undefined;

    const fargateService = new FargateServiceStack(app, `Service-${svc.name}`, {
      env,
      serviceName: svc.name,
      vpc: network.vpc,
      ecrRepository: ecrStack.repository,
      deploymentStrategy,
      containerPort: svc.containerPort,
      healthCheckPath: svc.healthCheckPath,
      environment: containerEnvironment,
      secrets: containerSecrets,
    });
    fargateServicesByName.set(svc.name, fargateService);

    if (databaseStack) {
      // CIDR-based (not security-group-based) on purpose: an SG-to-SG rule here
      // would reference fargateService's SG from the Database stack while
      // fargateService's own stack references the database's endpoint/secret,
      // a cross-stack dependency cycle CloudFormation can't deploy.
      databaseStack.cluster.connections.allowDefaultPortFrom(
        ec2.Peer.ipv4(network.vpc.vpcCidrBlock),
        `${svc.name} service and migration tasks (VPC-wide)`,
      );
    }

    const pipeline = new ServicePipelineStack(app, `Pipeline-${svc.name}`, {
      env,
      serviceName: svc.name,
      containerPort: svc.containerPort,
      ecrRepository: ecrStack.repository,
      service: fargateService.service,
      taskDefinition: fargateService.taskDefinition,
      taskCpu: fargateService.cpu,
      taskMemoryLimitMiB: fargateService.memoryLimitMiB,
      logGroup: fargateService.logGroup,
      deploymentStrategy,
      requireManualApproval,
      deploymentGroup: fargateService.deploymentGroup,
      containerEnvironment,
      migration: databaseStack
        ? { cluster: fargateService.cluster, vpc: network.vpc, securityGroup: fargateService.securityGroup }
        : undefined,
    });

    built.push({ config: svc, ecr: ecrStack, oidcRole, database: databaseStack, fargate: fargateService, pipeline });
  }

  return built;
}
