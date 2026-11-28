import * as cdk from 'aws-cdk-lib';
import * as iam from 'aws-cdk-lib/aws-iam';
import { Construct } from 'constructs';

/**
 * The GitHub OIDC provider is a singleton per AWS account — create it once here,
 * and have each service's GithubOidcRoleStack reference it by ARN.
 */
export class GithubOidcProviderStack extends cdk.Stack {
  public readonly provider: iam.OpenIdConnectProvider;

  constructor(scope: Construct, id: string, props?: cdk.StackProps) {
    super(scope, id, props);

    this.provider = new iam.OpenIdConnectProvider(this, 'GithubOidcProvider', {
      url: 'https://token.actions.githubusercontent.com',
      clientIds: ['sts.amazonaws.com'],
    });

    new cdk.CfnOutput(this, 'ProviderArn', { value: this.provider.openIdConnectProviderArn });
  }
}
