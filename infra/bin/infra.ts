#!/usr/bin/env node
import * as cdk from 'aws-cdk-lib';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecs from 'aws-cdk-lib/aws-ecs';
import { NetworkStack } from '../lib/network-stack';
import { AuthStack } from '../lib/auth-stack';
import { AppConfigStack } from '../lib/appconfig-stack';
import { GithubOidcProviderStack } from '../lib/github-oidc-provider-stack';
import { GithubOidcRoleStack } from '../lib/github-oidc-role-stack';
import { EcrStack } from '../lib/ecr-stack';
import { DatabaseStack } from '../lib/database-stack';
import { FargateServiceStack, DeploymentStrategy } from '../lib/services/fargate-service-stack';
import { ServicePipelineStack } from '../lib/pipeline-stack';

const app = new cdk.App();
const env = { account: process.env.CDK_DEFAULT_ACCOUNT, region: process.env.CDK_DEFAULT_REGION };

const repo = app.node.tryGetContext('repo') ?? 'kazumahosobe/turbo-octo-funicular';
// cdk deploy -c deploymentStrategy=blueGreen   (default: rolling)
const deploymentStrategy: DeploymentStrategy =
  app.node.tryGetContext('deploymentStrategy') === 'blueGreen' ? 'blueGreen' : 'rolling';
// cdk deploy -c manualApproval=false   (default: true)
const requireManualApproval = app.node.tryGetContext('manualApproval') !== 'false';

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

// One entry per microservice. Add a new service by adding a line here —
// its own ECR repo, OIDC deploy role, ECS service and release pipeline all
// follow. Set `database` if the service owns its own Aurora database
// (database-per-service — see docs/adr/0004).
interface ServiceConfig {
  name: string;
  containerPort: number;
  healthCheckPath: string;
  database?: { name: string };
  /** Other services (already earlier in this array) this one calls directly; injects `<NAME>_SERVICE_URL`. */
  dependsOn?: string[];
}

// /health/ready (not /health/live): the ALB should only route to tasks that
// are actually ready, not merely alive (see pkg/httpserver, docs/reliability-checklist.md).
const services: ServiceConfig[] = [
  { name: 'sample-service', containerPort: 8080, healthCheckPath: '/health/ready' },
  {
    name: 'ledger-service',
    containerPort: 8080,
    healthCheckPath: '/health/ready',
    database: { name: 'ledger_service' },
  },
  { name: 'admin-bff', containerPort: 8080, healthCheckPath: '/health/ready', dependsOn: ['ledger-service'] },
];

const fargateServicesByName = new Map<string, FargateServiceStack>();

function serviceUrlEnvVarName(serviceName: string): string {
  return `${serviceName.toUpperCase().replace(/-/g, '_')}_URL`;
}

for (const svc of services) {
  const ecrStack = new EcrStack(app, `Ecr-${svc.name}`, { env, serviceName: svc.name });

  // Scoped to GitHub Actions runs under this service's own `environment:` —
  // a push job for one service can never assume another service's role.
  new GithubOidcRoleStack(app, `GithubOidcRole-${svc.name}`, {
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
    containerEnvironment[serviceUrlEnvVarName(depName)] = dep.serviceUrl;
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

  new ServicePipelineStack(app, `Pipeline-${svc.name}`, {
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
}
