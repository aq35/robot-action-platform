import * as cdk from 'aws-cdk-lib';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as ecr from 'aws-cdk-lib/aws-ecr';
import { Construct } from 'constructs';

export interface GithubOidcRoleStackProps extends cdk.StackProps {
  serviceName: string;
  /** "owner/repo" */
  repo: string;
  /** GitHub Actions `environment:` name the service's deploy job runs under. */
  githubEnvironment: string;
  oidcProviderArn: string;
  ecrRepository: ecr.IRepository;
}

/**
 * One role per service, trusted only for GitHub Actions runs under that
 * service's own GitHub environment — so a push-to-ECR job for one service
 * can never assume another service's role, even in this monorepo.
 */
export class GithubOidcRoleStack extends cdk.Stack {
  public readonly deployRole: iam.Role;

  constructor(scope: Construct, id: string, props: GithubOidcRoleStackProps) {
    super(scope, id, props);

    const provider = iam.OpenIdConnectProvider.fromOpenIdConnectProviderArn(
      this,
      'GithubOidcProvider',
      props.oidcProviderArn,
    );

    this.deployRole = new iam.Role(this, 'GithubActionsEcrPushRole', {
      roleName: `github-actions-${props.serviceName}-ecr-push`,
      assumedBy: new iam.WebIdentityPrincipal(provider.openIdConnectProviderArn, {
        StringEquals: { 'token.actions.githubusercontent.com:aud': 'sts.amazonaws.com' },
        StringLike: {
          'token.actions.githubusercontent.com:sub': `repo:${props.repo}:environment:${props.githubEnvironment}`,
        },
      }),
      description: `Assumed by GitHub Actions to push ${props.serviceName} images to ECR`,
    });

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        actions: ['ecr:GetAuthorizationToken'],
        resources: ['*'],
      }),
    );

    this.deployRole.addToPolicy(
      new iam.PolicyStatement({
        actions: [
          'ecr:BatchCheckLayerAvailability',
          'ecr:PutImage',
          'ecr:InitiateLayerUpload',
          'ecr:UploadLayerPart',
          'ecr:CompleteLayerUpload',
        ],
        resources: [props.ecrRepository.repositoryArn],
      }),
    );

    new cdk.CfnOutput(this, 'DeployRoleArn', {
      value: this.deployRole.roleArn,
      description: `Set as the AWS_DEPLOY_ROLE_ARN variable in the GitHub "${props.githubEnvironment}" environment`,
    });
  }
}
