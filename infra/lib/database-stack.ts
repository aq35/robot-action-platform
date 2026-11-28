import * as cdk from 'aws-cdk-lib';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as rds from 'aws-cdk-lib/aws-rds';
import { Construct } from 'constructs';

export interface DatabaseStackProps extends cdk.StackProps {
  serviceName: string;
  vpc: ec2.IVpc;
  databaseName: string;
}

/**
 * One Aurora PostgreSQL Serverless v2 cluster dedicated to a single service
 * (database-per-service). Scales to 0 ACUs and auto-pauses when idle, which
 * keeps this cheap for a low-traffic/learning environment.
 *
 * If a second service needs its own database, reconsider: either give it its
 * own cluster too, or share one cluster with a database + role per service
 * (see docs/adr/0004) to control cost as the number of services grows.
 */
export class DatabaseStack extends cdk.Stack {
  public readonly cluster: rds.DatabaseCluster;
  public readonly databaseName: string;

  constructor(scope: Construct, id: string, props: DatabaseStackProps) {
    super(scope, id, props);

    this.databaseName = props.databaseName;

    this.cluster = new rds.DatabaseCluster(this, 'Cluster', {
      engine: rds.DatabaseClusterEngine.auroraPostgres({ version: rds.AuroraPostgresEngineVersion.VER_16_4 }),
      vpc: props.vpc,
      vpcSubnets: { subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS },
      writer: rds.ClusterInstance.serverlessV2('Writer'),
      serverlessV2MinCapacity: 0,
      serverlessV2MaxCapacity: 2,
      serverlessV2AutoPauseDuration: cdk.Duration.hours(1),
      defaultDatabaseName: props.databaseName,
      credentials: rds.Credentials.fromGeneratedSecret('postgres'),
      removalPolicy: cdk.RemovalPolicy.DESTROY,
    });
  }
}
