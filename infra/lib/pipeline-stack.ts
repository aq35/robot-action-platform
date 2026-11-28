import * as cdk from 'aws-cdk-lib';
import * as codepipeline from 'aws-cdk-lib/aws-codepipeline';
import * as actions from 'aws-cdk-lib/aws-codepipeline-actions';
import * as codebuild from 'aws-cdk-lib/aws-codebuild';
import * as ec2 from 'aws-cdk-lib/aws-ec2';
import * as ecr from 'aws-cdk-lib/aws-ecr';
import * as ecs from 'aws-cdk-lib/aws-ecs';
import * as iam from 'aws-cdk-lib/aws-iam';
import * as codedeploy from 'aws-cdk-lib/aws-codedeploy';
import * as logs from 'aws-cdk-lib/aws-logs';
import { Construct } from 'constructs';
import { DeploymentStrategy } from './services/fargate-service-stack';

export interface MigrationConfig {
  cluster: ecs.ICluster;
  vpc: ec2.IVpc;
  securityGroup: ec2.ISecurityGroup;
}

export interface ServicePipelineStackProps extends cdk.StackProps {
  serviceName: string;
  containerPort: number;
  ecrRepository: ecr.IRepository;
  service: ecs.FargateService;
  taskDefinition: ecs.FargateTaskDefinition;
  taskCpu: number;
  taskMemoryLimitMiB: number;
  logGroup: logs.ILogGroup;
  deploymentStrategy: DeploymentStrategy;
  requireManualApproval: boolean;
  deploymentGroup?: codedeploy.EcsDeploymentGroup;
  /** Extra container environment variables needed to re-render the task definition (blueGreen only). */
  containerEnvironment?: Record<string, string>;
  /** When set, runs `<image> migrate` as a one-off ECS task before Deploy. */
  migration?: MigrationConfig;
}

/**
 * One release pipeline per service: GitHub Actions pushes a new image to
 * `ecrRepository`, which (via EventBridge) triggers this pipeline to roll it
 * out to ECS. Building/testing the code happens in GitHub Actions, not here.
 */
export class ServicePipelineStack extends cdk.Stack {
  constructor(scope: Construct, id: string, props: ServicePipelineStackProps) {
    super(scope, id, props);

    const isBlueGreen = props.deploymentStrategy === 'blueGreen';

    const sourceOutput = new codepipeline.Artifact('SourceOutput');
    const buildOutput = new codepipeline.Artifact('BuildOutput');

    const sourceAction = new actions.EcrSourceAction({
      actionName: 'ECR',
      repository: props.ecrRepository,
      imageTag: 'latest',
      output: sourceOutput,
    });

    const containerEnvironment = props.containerEnvironment ?? {};

    const buildProject = new codebuild.PipelineProject(this, 'RenderDeploymentFiles', {
      environment: { buildImage: codebuild.LinuxBuildImage.STANDARD_7_0 },
      // Explicit log group: CodeBuild's default one never expires and keeps costing.
      logging: {
        cloudWatch: {
          logGroup: new logs.LogGroup(this, 'RenderDeploymentFilesLogs', {
            retention: logs.RetentionDays.ONE_MONTH,
            removalPolicy: cdk.RemovalPolicy.DESTROY,
          }),
        },
      },
      environmentVariables: isBlueGreen
        ? {
            REPOSITORY_URI: { value: props.ecrRepository.repositoryUri },
            TASK_FAMILY: { value: props.taskDefinition.family },
            TASK_CPU: { value: String(props.taskCpu) },
            TASK_MEMORY: { value: String(props.taskMemoryLimitMiB) },
            EXECUTION_ROLE_ARN: { value: props.taskDefinition.executionRole!.roleArn },
            TASK_ROLE_ARN: { value: props.taskDefinition.taskRole.roleArn },
            LOG_GROUP: { value: props.logGroup.logGroupName },
            ...Object.fromEntries(
              Object.entries(containerEnvironment).map(([key, value]) => [key, { value }]),
            ),
          }
        : { REPOSITORY_URI: { value: props.ecrRepository.repositoryUri } },
      buildSpec: codebuild.BuildSpec.fromObject(
        isBlueGreen
          ? blueGreenBuildSpec(props.serviceName, props.containerPort, Object.keys(containerEnvironment))
          : rollingBuildSpec(props.serviceName),
      ),
    });

    if (isBlueGreen) {
      buildProject.addToRolePolicy(
        new iam.PolicyStatement({
          actions: ['ecs:RegisterTaskDefinition'],
          resources: ['*'],
        }),
      );
      buildProject.addToRolePolicy(
        new iam.PolicyStatement({
          actions: ['iam:PassRole'],
          resources: [props.taskDefinition.executionRole!.roleArn, props.taskDefinition.taskRole.roleArn],
        }),
      );
    }

    const buildAction = new actions.CodeBuildAction({
      actionName: 'RenderDeploymentFiles',
      project: buildProject,
      input: sourceOutput,
      outputs: [buildOutput],
    });

    const deployAction = isBlueGreen
      ? new actions.CodeDeployEcsDeployAction({
          actionName: 'Deploy',
          deploymentGroup: props.deploymentGroup!,
          appSpecTemplateInput: buildOutput,
          taskDefinitionTemplateInput: buildOutput,
        })
      : new actions.EcsDeployAction({
          actionName: 'Deploy',
          service: props.service,
          imageFile: buildOutput.atPath('imagedefinitions.json'),
        });

    const stages: codepipeline.StageProps[] = [
      { stageName: 'Source', actions: [sourceAction] },
      { stageName: 'Build', actions: [buildAction] },
    ];

    if (props.requireManualApproval) {
      stages.push({
        stageName: 'Approve',
        actions: [new actions.ManualApprovalAction({ actionName: 'ApproveProductionRelease' })],
      });
    }

    if (props.migration) {
      stages.push({
        stageName: 'Migrate',
        actions: [this.createMigrateAction(props, props.migration, buildOutput)],
      });
    }

    stages.push({ stageName: 'Deploy', actions: [deployAction] });

    new codepipeline.Pipeline(this, 'Pipeline', {
      pipelineName: `${props.serviceName}-release`,
      stages,
    });
  }

  private createMigrateAction(
    props: ServicePipelineStackProps,
    migration: MigrationConfig,
    buildOutput: codepipeline.Artifact,
  ): actions.CodeBuildAction {
    const subnetIds = migration.vpc.selectSubnets({ subnetType: ec2.SubnetType.PRIVATE_WITH_EGRESS }).subnetIds;
    const family = `${props.taskDefinition.family}-migration`;
    const migrationDefinitionArn = this.formatArn({
      service: 'ecs',
      resource: 'task-definition',
      resourceName: `${family}:*`,
    });

    const migrateProject = new codebuild.PipelineProject(this, 'RunMigration', {
      environment: { buildImage: codebuild.LinuxBuildImage.STANDARD_7_0 },
      // Kept for a year: when the ledger schema changed is worth tracing back to.
      logging: {
        cloudWatch: {
          logGroup: new logs.LogGroup(this, 'RunMigrationLogs', {
            retention: logs.RetentionDays.ONE_YEAR,
            removalPolicy: cdk.RemovalPolicy.DESTROY,
          }),
        },
      },
      environmentVariables: {
        CLUSTER_ARN: { value: migration.cluster.clusterArn },
        TASK_DEFINITION_ARN: { value: props.taskDefinition.taskDefinitionArn },
        MIGRATION_TASK_FAMILY: { value: family },
        CONTAINER_NAME: { value: props.serviceName },
        SUBNET_IDS: { value: cdk.Fn.join(',', subnetIds) },
        SECURITY_GROUP_ID: { value: migration.securityGroup.securityGroupId },
      },
      buildSpec: codebuild.BuildSpec.fromObject({
        version: '0.2',
        phases: {
          build: {
            commands: [
              'IMAGE_URI=$(cat pinned-image.txt)',
              'echo "Migration image: $IMAGE_URI"',
              'aws ecs describe-task-definition --task-definition "$TASK_DEFINITION_ARN" --query taskDefinition --output json > source-task.json',
              `jq --arg image "$IMAGE_URI" --arg name "$CONTAINER_NAME" --arg family "$MIGRATION_TASK_FAMILY" '
                {family: $family, networkMode, requiresCompatibilities, cpu, memory, executionRoleArn,
                 taskRoleArn, containerDefinitions, volumes, runtimePlatform, ephemeralStorage}
                | with_entries(select(.value != null))
                | if ([.containerDefinitions[] | select(.name == $name)] | length) != 1 then error("migration container missing")
                  else (.containerDefinitions[] | select(.name == $name) | .image) = $image end
              ' source-task.json > migration-task.json`,
              'MIGRATION_TASK_ARN=$(aws ecs register-task-definition --cli-input-json file://migration-task.json --query taskDefinition.taskDefinitionArn --output text)',
              'TASK_ARN=$(aws ecs run-task' +
                ' --cluster "$CLUSTER_ARN"' +
                ' --task-definition "$MIGRATION_TASK_ARN"' +
                ' --launch-type FARGATE' +
                ' --network-configuration "awsvpcConfiguration={subnets=[$SUBNET_IDS],securityGroups=[$SECURITY_GROUP_ID],assignPublicIp=DISABLED}"' +
                ' --overrides "{\\"containerOverrides\\":[{\\"name\\":\\"$CONTAINER_NAME\\",\\"command\\":[\\"migrate\\"]}]}"' +
                " --query 'tasks[0].taskArn' --output text)",
              'aws ecs wait tasks-stopped --cluster "$CLUSTER_ARN" --tasks "$TASK_ARN"',
              "EXIT_CODE=$(aws ecs describe-tasks --cluster \"$CLUSTER_ARN\" --tasks \"$TASK_ARN\" --query 'tasks[0].containers[0].exitCode' --output text)",
              [
                'if [ "$EXIT_CODE" != "0" ]; then',
                '  echo "Migration task failed with exit code $EXIT_CODE"',
                '  exit 1',
                'fi',
              ].join('\n'),
            ],
          },
        },
      }),
    });

    migrateProject.addToRolePolicy(
      new iam.PolicyStatement({
        actions: ['ecs:RunTask'],
        resources: [migrationDefinitionArn],
        conditions: { ArnEquals: { 'ecs:cluster': migration.cluster.clusterArn } },
      }),
    );
    migrateProject.addToRolePolicy(new iam.PolicyStatement({
      actions: ['ecs:DescribeTaskDefinition', 'ecs:RegisterTaskDefinition'],
      resources: ['*'],
    }));
    migrateProject.addToRolePolicy(
      new iam.PolicyStatement({
        actions: ['ecs:DescribeTasks', 'ecs:StopTask'],
        resources: ['*'],
      }),
    );
    migrateProject.addToRolePolicy(
      new iam.PolicyStatement({
        actions: ['iam:PassRole'],
        resources: [props.taskDefinition.executionRole!.roleArn, props.taskDefinition.taskRole.roleArn],
      }),
    );

    return new actions.CodeBuildAction({
      actionName: 'RunMigration',
      project: migrateProject,
      input: buildOutput,
    });
  }
}

const pinImageCommands = [
  `IMAGE_DIGEST=$(jq -er '.ImageDigest | select(test("^sha256:[0-9a-f]{64}$"))' imageDetail.json)`,
  'IMAGE_URI="$REPOSITORY_URI@$IMAGE_DIGEST"',
  'printf "%s\\n" "$IMAGE_URI" > pinned-image.txt',
  'echo "Release image: $IMAGE_URI"',
];

function rollingBuildSpec(containerName: string): object {
  return {
    version: '0.2',
    phases: {
      build: {
        commands: [
          ...pinImageCommands,
          `printf '[{"name":"%s","imageUri":"%s"}]' "${containerName}" "$IMAGE_URI" > imagedefinitions.json`,
        ],
      },
    },
    artifacts: { files: ['imagedefinitions.json', 'pinned-image.txt'] },
  };
}

function blueGreenBuildSpec(containerName: string, containerPort: number, extraEnvKeys: string[]): object {
  const extraEnvJson = extraEnvKeys
    .map((key) => `        {"name": "${key}", "value": "$${key}"}`)
    .join(',\n');

  return {
    version: '0.2',
    phases: {
      build: {
        commands: [
          ...pinImageCommands,
          [
            'cat > taskdef.json <<EOF',
            '{',
            '  "family": "' + '$TASK_FAMILY' + '",',
            '  "networkMode": "awsvpc",',
            '  "requiresCompatibilities": ["FARGATE"],',
            '  "cpu": "' + '$TASK_CPU' + '",',
            '  "memory": "' + '$TASK_MEMORY' + '",',
            '  "executionRoleArn": "' + '$EXECUTION_ROLE_ARN' + '",',
            '  "taskRoleArn": "' + '$TASK_ROLE_ARN' + '",',
            '  "containerDefinitions": [',
            '    {',
            `      "name": "${containerName}",`,
            '      "image": "' + '$IMAGE_URI' + '",',
            `      "portMappings": [{"containerPort": ${containerPort}, "protocol": "tcp"}],`,
            '      "logConfiguration": {',
            '        "logDriver": "awslogs",',
            '        "options": {',
            '          "awslogs-group": "' + '$LOG_GROUP' + '",',
            '          "awslogs-region": "' + '$AWS_REGION' + '",',
            `          "awslogs-stream-prefix": "${containerName}"`,
            '        }',
            '      }' + (extraEnvKeys.length > 0 ? ',' : ''),
            ...(extraEnvKeys.length > 0 ? ['      "environment": [', extraEnvJson, '      ]'] : []),
            '    }',
            '  ]',
            '}',
            'EOF',
          ].join('\n'),
          "NEW_TASK_DEF_ARN=$(aws ecs register-task-definition --cli-input-json file://taskdef.json --query 'taskDefinition.taskDefinitionArn' --output text)",
          [
            'cat > appspec.yaml <<EOF',
            'version: 0.0',
            'Resources:',
            '  - TargetService:',
            '      Type: AWS::ECS::Service',
            '      Properties:',
            '        TaskDefinition: "' + '$NEW_TASK_DEF_ARN' + '"',
            '        LoadBalancerInfo:',
            `          ContainerName: "${containerName}"`,
            `          ContainerPort: ${containerPort}`,
            'EOF',
          ].join('\n'),
        ],
      },
    },
    artifacts: { files: ['appspec.yaml', 'taskdef.json', 'pinned-image.txt'] },
  };
}
