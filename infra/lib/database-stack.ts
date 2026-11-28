import * as cdk from 'aws-cdk-lib';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as rds from 'aws-cdk-lib/aws-rds';
import { Construct } from 'constructs';

export interface DatabaseStackProps extends cdk.StackProps {
  serviceName: string;
  vpc: ec2.IVpc;
  databaseName: string;
  /**
   * Allow `cdk destroy` to delete the cluster and its data. Off by default:
   * ledger data cannot be recreated (docs/adr/0017). Turn on only for a
   * throwaway sandbox with `-c allowDatabaseDeletion=true`.
   */
  allowDeletion?: boolean;
}

/**
 * Aurora PostgreSQL engine version. Integration tests run against the same
 * major.minor (.github/workflows/ci-ledger-integration.yml); an infra test
 * checks the two stay equal.
 */
export const POSTGRES_ENGINE_VERSION = rds.AuroraPostgresEngineVersion.VER_16_4;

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
      engine: rds.DatabaseClusterEngine.auroraPostgres({ version: POSTGRES_ENGINE_VERSION }),
      vpc: props.vpc,
      vpcSubnets: { subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS },
      writer: rds.ClusterInstance.serverlessV2('Writer'),
      serverlessV2MinCapacity: 0,
      serverlessV2MaxCapacity: 2,
      serverlessV2AutoPauseDuration: cdk.Duration.hours(1),
      defaultDatabaseName: props.databaseName,
      credentials: rds.Credentials.fromGeneratedSecret('postgres'),
      // NOTE: protected by default; a deleted stack keeps a final snapshot (docs/adr/0017).
      deletionProtection: !props.allowDeletion,
      removalPolicy: props.allowDeletion ? cdk.RemovalPolicy.DESTROY : cdk.RemovalPolicy.SNAPSHOT,
    });
  }
}
