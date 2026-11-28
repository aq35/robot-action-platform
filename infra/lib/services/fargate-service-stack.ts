import * as cdk from 'aws-cdk-lib';
import * as cloudfront from 'aws-cdk-lib/aws-cloudfront';
import * as origins from 'aws-cdk-lib/aws-cloudfront-origins';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecs from 'aws-cdk-lib/aws-ecs';
import * as elbv2 from 'aws-cdk-lib/aws-elasticloadbalancingv2';
import * as codedeploy from 'aws-cdk-lib/aws-codedeploy';
import * as ecr from 'aws-cdk-lib/aws-ecr';
import * as logs from 'aws-cdk-lib/aws-logs';
import { Construct } from 'constructs';

export type DeploymentStrategy = 'rolling' | 'blueGreen';

export interface FargateServiceStackProps extends cdk.StackProps {
  serviceName: string;
  vpc: ec2.IVpc;
  ecrRepository: ecr.IRepository;
  deploymentStrategy: DeploymentStrategy;
  containerPort: number;
  healthCheckPath: string;
  cpu?: number;
  memoryLimitMiB?: number;
  environment?: Record<string, string>;
  secrets?: Record<string, ecs.Secret>;
}

/**
 * A reusable "one always-on HTTP service" shape: ECS/Fargate behind an
 * internal ALB, reached from the internet only through CloudFront over HTTPS
 * (docs/adr/0014). The image is kept up to date by that service's own release
 * pipeline (see ServicePipelineStack), not by this stack. Instantiate one of
 * these (plus Ecr/GithubOidcRole/ServicePipeline stacks) per microservice.
 */
export class FargateServiceStack extends cdk.Stack {
  public readonly service: ecs.FargateService;
  public readonly taskDefinition: ecs.FargateTaskDefinition;
  public readonly logGroup: logs.LogGroup;
  public readonly deploymentGroup?: codedeploy.EcsDeploymentGroup;
  public readonly cpu: number;
  public readonly memoryLimitMiB: number;
  public readonly securityGroup: ec2.SecurityGroup;
  public readonly cluster: ecs.Cluster;
  /** HTTPS URL for clients on the internet (CloudFront). */
  public readonly publicUrl: string;
  /** HTTP URL of the internal ALB, for other services inside the VPC. */
  public readonly internalUrl: string;

  constructor(scope: Construct, id: string, props: FargateServiceStackProps) {
    super(scope, id, props);

    this.cpu = props.cpu ?? 256;
    this.memoryLimitMiB = props.memoryLimitMiB ?? 512;

    this.cluster = new ecs.Cluster(this, 'Cluster', { vpc: props.vpc });

    this.logGroup = new logs.LogGroup(this, 'LogGroup', {
      retention: logs.RetentionDays.ONE_WEEK,
      removalPolicy: cdk.RemovalPolicy.DESTROY,
    });

    this.taskDefinition = new ecs.FargateTaskDefinition(this, 'TaskDef', {
      cpu: this.cpu,
      memoryLimitMiB: this.memoryLimitMiB,
    });

    this.taskDefinition.addContainer(props.serviceName, {
      // Deploys only ever change the running image via that service's release
      // pipeline; this `latest` reference is just what the *first* `cdk deploy`
      // provisions, before any image has been pushed by the pipeline.
      image: ecs.ContainerImage.fromEcrRepository(props.ecrRepository, 'latest'),
      portMappings: [{ containerPort: props.containerPort }],
      logging: ecs.LogDrivers.awsLogs({ streamPrefix: props.serviceName, logGroup: this.logGroup }),
      environment: props.environment,
      secrets: props.secrets,
      // Give the app's graceful-shutdown drain (pkg/httpserver.Run: readiness
      // flip + grace period + srv.Shutdown) room to finish before ECS SIGKILLs
      // it. 120s is the Fargate maximum.
      stopTimeout: cdk.Duration.seconds(120),
    });

    const isBlueGreen = props.deploymentStrategy === 'blueGreen';

    // Created explicitly (rather than left to FargateService) so other
    // constructs — a database's ingress rule, a one-off migration task — can
    // reference exactly the security group this service's tasks run with.
    this.securityGroup = new ec2.SecurityGroup(this, 'ServiceSecurityGroup', { vpc: props.vpc });

    this.service = new ecs.FargateService(this, 'Service', {
      cluster: this.cluster,
      taskDefinition: this.taskDefinition,
      desiredCount: 1,
      securityGroups: [this.securityGroup],
      deploymentController: {
        type: isBlueGreen ? ecs.DeploymentControllerType.CODE_DEPLOY : ecs.DeploymentControllerType.ECS,
      },
    });

    // Internal: not reachable from the internet. CloudFront reaches it through a
    // VPC origin, and other services call it inside the VPC (docs/adr/0014).
    const alb = new elbv2.ApplicationLoadBalancer(this, 'Alb', {
      vpc: props.vpc,
      internetFacing: false,
    });
    // CloudFront's VPC origin connects from network interfaces inside this VPC,
    // as do the other services, so the VPC CIDR is the whole set of callers.
    const fromVpc = ec2.Peer.ipv4(props.vpc.vpcCidrBlock);

    const healthCheck: elbv2.HealthCheck = {
      path: props.healthCheckPath,
      healthyHttpCodes: '200',
    };

    if (!isBlueGreen) {
      const listener = alb.addListener('Listener', { port: 80, open: false });
      listener.connections.allowFrom(fromVpc, ec2.Port.tcp(80), 'CloudFront VPC origin and in-VPC services');
      listener.addTargets('Target', {
        port: props.containerPort,
        protocol: elbv2.ApplicationProtocol.HTTP,
        targets: [this.service],
        healthCheck,
      });
    } else {
      const blueTargetGroup = new elbv2.ApplicationTargetGroup(this, 'BlueTG', {
        vpc: props.vpc,
        port: props.containerPort,
        protocol: elbv2.ApplicationProtocol.HTTP,
        targetType: elbv2.TargetType.IP,
        healthCheck,
      });
      const greenTargetGroup = new elbv2.ApplicationTargetGroup(this, 'GreenTG', {
        vpc: props.vpc,
        port: props.containerPort,
        protocol: elbv2.ApplicationProtocol.HTTP,
        targetType: elbv2.TargetType.IP,
        healthCheck,
      });

      // Production traffic -> blue initially. CodeDeploy flips the listener's
      // default action to green during a deployment, then back if it rolls back.
      const prodListener = alb.addListener('ProdListener', {
        port: 80,
        open: false,
        defaultAction: elbv2.ListenerAction.forward([blueTargetGroup]),
      });
      // CodeDeploy routes a slice of "test" traffic to the new (green) task set
      // on this port before shifting production traffic over.
      const testListener = alb.addListener('TestListener', {
        port: 8081,
        protocol: elbv2.ApplicationProtocol.HTTP,
        open: false,
        defaultAction: elbv2.ListenerAction.forward([greenTargetGroup]),
      });

      prodListener.connections.allowFrom(fromVpc, ec2.Port.tcp(80), 'CloudFront VPC origin and in-VPC services');
      testListener.connections.allowFrom(fromVpc, ec2.Port.tcp(8081), 'CodeDeploy test traffic from inside the VPC');

      blueTargetGroup.addTarget(this.service);

      this.deploymentGroup = new codedeploy.EcsDeploymentGroup(this, 'DeploymentGroup', {
        service: this.service,
        blueGreenDeploymentConfig: {
          blueTargetGroup,
          greenTargetGroup,
          listener: prodListener,
          testListener,
        },
        deploymentConfig: codedeploy.EcsDeploymentConfig.ALL_AT_ONCE,
      });
    }

    // APIs must never be served from a shared cache. Authorization is part of
    // the cache key (which also makes CloudFront forward it to the origin), and
    // the default TTL is 0, so responses without Cache-Control are not cached.
    const apiCachePolicy = new cloudfront.CachePolicy(this, 'ApiCachePolicy', {
      minTtl: cdk.Duration.seconds(0),
      defaultTtl: cdk.Duration.seconds(0),
      maxTtl: cdk.Duration.seconds(1),
      headerBehavior: cloudfront.CacheHeaderBehavior.allowList('Authorization'),
      queryStringBehavior: cloudfront.CacheQueryStringBehavior.all(),
      cookieBehavior: cloudfront.CacheCookieBehavior.none(),
    });

    const distribution = new cloudfront.Distribution(this, 'Distribution', {
      comment: `${props.serviceName} (HTTPS in front of the internal ALB)`,
      defaultBehavior: {
        origin: origins.VpcOrigin.withApplicationLoadBalancer(alb, {
          protocolPolicy: cloudfront.OriginProtocolPolicy.HTTP_ONLY,
        }),
        viewerProtocolPolicy: cloudfront.ViewerProtocolPolicy.REDIRECT_TO_HTTPS,
        allowedMethods: cloudfront.AllowedMethods.ALLOW_ALL,
        cachePolicy: apiCachePolicy,
        originRequestPolicy: cloudfront.OriginRequestPolicy.ALL_VIEWER_EXCEPT_HOST_HEADER,
      },
    });

    this.publicUrl = `https://${distribution.distributionDomainName}`;
    this.internalUrl = `http://${alb.loadBalancerDnsName}`;
    new cdk.CfnOutput(this, 'PublicUrl', { value: this.publicUrl });
    new cdk.CfnOutput(this, 'InternalUrl', { value: this.internalUrl });
  }
}
