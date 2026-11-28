import * as cdk from 'aws-cdk-lib';
import * as appconfig from 'aws-cdk-lib/aws-appconfig';
import { Construct } from 'constructs';

/**
 * Foundation for feature flags: one shared AppConfig Application/Environment
 * for the whole repo. No HostedConfiguration (actual flag) exists yet —
 * add one with `type: appconfig.ConfigurationType.FEATURE_FLAGS` the first
 * time a service needs to gate a change behind a flag (see docs/adr/0004).
 */
export class AppConfigStack extends cdk.Stack {
  public readonly application: appconfig.Application;
  public readonly appConfigEnvironment: appconfig.Environment;

  constructor(scope: Construct, id: string, props?: cdk.StackProps) {
    super(scope, id, props);

    this.application = new appconfig.Application(this, 'Application', {
      applicationName: 'turbo-octo-funicular',
    });

    this.appConfigEnvironment = new appconfig.Environment(this, 'Production', {
      application: this.application,
      environmentName: 'production',
    });
  }
}
