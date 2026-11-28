/**
 * Architecture fitness functions: ADR decisions written as tests, so a change
 * that breaks a decision fails CI instead of silently drifting from the ADR.
 * Each describe() names the ADR it enforces. Listed in docs/architecture/fitness-functions.md.
 */
import * as fs from 'node:fs';
import * as path from 'node:path';
import { execSync } from 'node:child_process';
import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import { buildApp, DEFAULT_REPO, ServiceStacks } from '../lib/app';
import { POSTGRES_ENGINE_VERSION } from '../lib/database-stack';

const REPO_ROOT = path.resolve(__dirname, '../..');

/** The ledger's internal gRPC port, read from the service itself so there is one source of truth. */
function ledgerGrpcPort(): number {
  const main = fs.readFileSync(path.join(REPO_ROOT, 'services/ledger-service/cmd/ledger-service/main.go'), 'utf8');
  const match = main.match(/grpcAddr\s*:=\s*":(\d+)"/);
  if (!match) throw new Error('grpcAddr not found in ledger-service main.go; update this test');
  return Number(match[1]);
}

type Resource = { Type: string; Properties?: Record<string, any> };

function build(context: Record<string, string> = {}): { app: cdk.App; services: ServiceStacks[] } {
  const app = new cdk.App({ context });
  return { app, services: buildApp(app) };
}

function allTemplates(app: cdk.App): [string, Template][] {
  return app.node.children
    .filter((c): c is cdk.Stack => cdk.Stack.isStack(c))
    .map((stack) => [stack.stackName, Template.fromStack(stack)]);
}

function resourcesOf(template: Template, type: string): Resource[] {
  return Object.values(template.findResources(type)) as Resource[];
}

/** Every ingress rule in a template, whether standalone or inline on a security group. */
function ingressRules(template: Template): Record<string, any>[] {
  const standalone = resourcesOf(template, 'AWS::EC2::SecurityGroupIngress').map((r) => r.Properties ?? {});
  const inline = resourcesOf(template, 'AWS::EC2::SecurityGroup').flatMap((r) => r.Properties?.SecurityGroupIngress ?? []);
  return [...standalone, ...inline];
}

function coversPort(rule: Record<string, any>, port: number): boolean {
  if (String(rule.IpProtocol) === '-1') return true;
  return typeof rule.FromPort === 'number' && rule.FromPort <= port && port <= (rule.ToPort ?? rule.FromPort);
}

function isFromInternet(rule: Record<string, any>): boolean {
  return rule.CidrIp === '0.0.0.0/0' || rule.CidrIpv6 === '::/0';
}

const GRPC_PORT = ledgerGrpcPort();

describe.each(['rolling', 'blueGreen'])('ADR 0006: 台帳のコア操作（gRPC）は公開しない [%s]', (strategy) => {
  const { app, services } = build({ deploymentStrategy: strategy });

  test.each(allTemplates(app))('%s: インターネットから gRPC ポートに届く入口がない', (_name, template) => {
    const exposed = ingressRules(template).filter((rule) => isFromInternet(rule) && coversPort(rule, GRPC_PORT));
    expect(exposed).toEqual([]);
  });

  test.each(services.map((s) => [s.config.name, s] as const))('%s: ALB のリスナーとターゲットに gRPC ポートがない', (_name, svc) => {
    const template = Template.fromStack(svc.fargate);
    const listenerPorts = resourcesOf(template, 'AWS::ElasticLoadBalancingV2::Listener').map((r) => r.Properties?.Port);
    const targetPorts = resourcesOf(template, 'AWS::ElasticLoadBalancingV2::TargetGroup').map((r) => r.Properties?.Port);
    expect(listenerPorts).not.toContain(GRPC_PORT);
    expect(targetPorts).not.toContain(GRPC_PORT);
  });

  test.each(services.map((s) => [s.config.name, s] as const))('%s: タスクが公開するポートに gRPC ポートがない', (_name, svc) => {
    const template = Template.fromStack(svc.fargate);
    const mappedPorts = resourcesOf(template, 'AWS::ECS::TaskDefinition')
      .flatMap((r) => r.Properties?.ContainerDefinitions ?? [])
      .flatMap((c: any) => c.PortMappings ?? [])
      .map((m: any) => m.ContainerPort);
    expect(mappedPorts).not.toContain(GRPC_PORT);
  });
});

describe('ADR 0003: パイプラインと権限はサービスごとに分ける', () => {
  const { services } = build();

  test.each(services.map((s) => [s.config.name, s] as const))('%s: OIDC ロールは自分の GitHub Environment だけを信頼する', (name, svc) => {
    const [role] = resourcesOf(Template.fromStack(svc.oidcRole), 'AWS::IAM::Role');
    const conditions = role.Properties?.AssumeRolePolicyDocument?.Statement?.[0]?.Condition ?? {};
    const sub = conditions.StringLike?.['token.actions.githubusercontent.com:sub'];
    expect(sub).toMatch(new RegExp(`:environment:${name}-deploy$`));
  });

  test.each(services.map((s) => [s.config.name, s] as const))('%s: ECR への push は自分のリポジトリだけに許可する', (_name, svc) => {
    const statements = resourcesOf(Template.fromStack(svc.oidcRole), 'AWS::IAM::Policy')
      .flatMap((r) => r.Properties?.PolicyDocument?.Statement ?? [])
      .filter((s: any) => [s.Action].flat().includes('ecr:PutImage'));
    expect(statements).toHaveLength(1);
    const resources = [statements[0].Resource].flat();
    expect(resources).toHaveLength(1);
    expect(resources[0]).not.toBe('*');
  });
});

describe.each(['rolling', 'blueGreen'])('ADR 0014: インターネットからは CloudFront の HTTPS だけで入る [%s]', (strategy) => {
  const { app, services } = build({ deploymentStrategy: strategy });

  test.each(allTemplates(app))('%s: インターネットに公開された ALB がない', (_name, template) => {
    const schemes = resourcesOf(template, 'AWS::ElasticLoadBalancingV2::LoadBalancer').map((r) => r.Properties?.Scheme);
    expect(schemes.filter((scheme) => scheme !== 'internal')).toEqual([]);
  });

  test.each(allTemplates(app))('%s: どのポートにもインターネットから届く入口がない', (_name, template) => {
    expect(ingressRules(template).filter(isFromInternet)).toEqual([]);
  });

  test.each(services.map((s) => [s.config.name, s] as const))('%s: CloudFront が HTTPS に転送し、内部 ALB を VPC オリジンにする', (_name, svc) => {
    const template = Template.fromStack(svc.fargate);
    const [distribution] = resourcesOf(template, 'AWS::CloudFront::Distribution');
    const behavior = distribution.Properties?.DistributionConfig?.DefaultCacheBehavior ?? {};
    expect(behavior.ViewerProtocolPolicy).toBe('redirect-to-https');
    expect(resourcesOf(template, 'AWS::CloudFront::VpcOrigin')).toHaveLength(1);
  });

  test.each(services.map((s) => [s.config.name, s] as const))('%s: API の応答を共有キャッシュに残さない', (_name, svc) => {
    const [policy] = resourcesOf(Template.fromStack(svc.fargate), 'AWS::CloudFront::CachePolicy');
    const config = policy.Properties?.CachePolicyConfig ?? {};
    expect(config.DefaultTTL).toBe(0);
    expect(config.ParametersInCacheKeyAndForwardedToOrigin?.HeadersConfig?.Headers).toContain('Authorization');
  });

  test('サービス間の呼び出しは内部 ALB の URL を使う（CloudFront を経由しない）', () => {
    const callers = services.filter((s) => (s.config.dependsOn ?? []).length > 0);
    expect(callers.length).toBeGreaterThan(0);
    for (const caller of callers) {
      const env = resourcesOf(Template.fromStack(caller.fargate), 'AWS::ECS::TaskDefinition')
        .flatMap((r) => r.Properties?.ContainerDefinitions ?? [])
        .flatMap((c: any) => c.Environment ?? [])
        .filter((e: any) => e.Name.endsWith('_SERVICE_URL'));
      expect(env.length).toBe(caller.config.dependsOn!.length);
      for (const e of env) {
        const value = JSON.stringify(e.Value);
        expect(value).toMatch(/Alb[0-9A-F]+DNSName/);
        expect(value).not.toMatch(/Distribution/);
      }
    }
  });
});

describe.each(['rolling', 'blueGreen'])('ADR 0027: リリース成果物が移行イメージを決める [%s]', (strategy) => {
  test('移行ステージはデプロイと同じ成果物を読み、ダイジェスト固定のタスク定義を起動する', () => {
    const { services } = build({ deploymentStrategy: strategy });
    const ledger = services.find(({ config }) => config.name === 'ledger-service')!;
    const template = Template.fromStack(ledger.pipeline);
    const [pipeline] = resourcesOf(template, 'AWS::CodePipeline::Pipeline');
    const stages = pipeline.Properties!.Stages;
    const buildAction = stages.find((stage: any) => stage.Name === 'Build').Actions[0];
    const migrate = stages.find((stage: any) => stage.Name === 'Migrate').Actions[0];
    const deploy = stages.find((stage: any) => stage.Name === 'Deploy').Actions[0];
    expect(migrate.InputArtifacts).toEqual(buildAction.OutputArtifacts);
    expect(deploy.InputArtifacts).toEqual(buildAction.OutputArtifacts);
    const specs = resourcesOf(template, 'AWS::CodeBuild::Project')
      .map((project) => JSON.stringify(project.Properties?.Source?.BuildSpec));
    expect(specs.some((spec) => spec.includes('ImageDigest') && spec.includes('pinned-image.txt'))).toBe(true);
    expect(specs.some((spec) => spec.includes('cat pinned-image.txt') && spec.includes('MIGRATION_TASK_ARN'))).toBe(true);
  });
});

describe('ADR 0019: プロフィールと台帳の所有境界', () => {
  test('専用 DB を持ち、Admin のプロフィール参照は user-service へ送る', () => {
    const { services } = build();
    const ledger = services.find(({ config }) => config.name === 'ledger-service')!;
    const user = services.find(({ config }) => config.name === 'user-service')!;
    const admin = services.find(({ config }) => config.name === 'admin-bff')!;
    Template.fromStack(ledger.database!).hasResourceProperties('AWS::RDS::DBCluster', {
      DatabaseName: 'ledger_service',
    });
    Template.fromStack(user.database!).hasResourceProperties('AWS::RDS::DBCluster', {
      DatabaseName: 'user_service',
    });
    const env = resourcesOf(Template.fromStack(admin.fargate), 'AWS::ECS::TaskDefinition')
      .flatMap((resource) => resource.Properties?.ContainerDefinitions ?? [])
      .flatMap((container: any) => container.Environment ?? []);
    const serviceUrls = env.filter((entry: any) => entry.Name.endsWith('_SERVICE_URL'));
    expect(serviceUrls.map((entry: any) => entry.Name)).toEqual(['USER_SERVICE_URL']);
    expect(JSON.stringify(serviceUrls[0].Value)).toContain(`${user.fargate.stackName}:`);
  });
});

describe('ADR 0017: 台帳のデータベースは削除から守る', () => {
  test('既定ではスタックを消しても DB が消えず、削除保護が有効', () => {
    const { services } = build();
    const databases = services.filter((s) => s.database).map((s) => Template.fromStack(s.database!));
    expect(databases.length).toBeGreaterThan(0);
    for (const template of databases) {
      const clusters = Object.values(template.findResources('AWS::RDS::DBCluster')) as any[];
      expect(clusters).toHaveLength(1);
      expect(clusters[0].Properties.DeletionProtection).toBe(true);
      expect(clusters[0].DeletionPolicy).toBe('Snapshot');
    }
  });

  test('明示的に許したときだけ削除できる（使い捨ての検証環境用）', () => {
    const { services } = build({ allowDatabaseDeletion: 'true' });
    const [cluster] = Object.values(Template.fromStack(services.find((s) => s.database)!.database!).findResources('AWS::RDS::DBCluster')) as any[];
    expect(cluster.Properties.DeletionProtection).toBe(false);
    expect(cluster.DeletionPolicy).toBe('Delete');
  });
});

describe('テスト環境と本番の Postgres を揃える', () => {
  const version = POSTGRES_ENGINE_VERSION.auroraPostgresFullVersion; // e.g. "16.4"

  test.each([
    '.github/workflows/ci-ledger-integration.yml',
    '.github/workflows/ci-user-integration.yml',
    'README.md',
    'services/ledger-service/internal/testdb/testdb.go',
  ])('%s の postgres イメージが Aurora のバージョンと同じ', (file) => {
    const text = fs.readFileSync(path.join(REPO_ROOT, file), 'utf8');
    const images = [...text.matchAll(/postgres:(\d+(?:\.\d+)*)/g)].map((m) => m[1]);
    expect(images.length).toBeGreaterThan(0);
    expect(new Set(images)).toEqual(new Set([version]));
  });
});

describe('ログを無期限に残さない', () => {
  const { app } = build();

  test.each(allTemplates(app))('%s: ロググループに保持期間がある', (_name, template) => {
    const groups = resourcesOf(template, 'AWS::Logs::LogGroup');
    expect(groups.filter((g) => g.Properties?.RetentionInDays === undefined)).toEqual([]);
  });

  test.each(allTemplates(app))('%s: CodeBuild が既定の（無期限の）ロググループを使わない', (_name, template) => {
    const projects = resourcesOf(template, 'AWS::CodeBuild::Project');
    expect(projects.filter((p) => !p.Properties?.LogsConfig?.CloudWatchLogs?.GroupName)).toEqual([]);
  });
});

describe('OIDC ロールが信頼するのは実際のリポジトリ', () => {
  /** owner/name of this checkout: GITHUB_REPOSITORY in Actions, otherwise the origin remote. */
  function actualRepo(): string | undefined {
    if (process.env.GITHUB_REPOSITORY) return process.env.GITHUB_REPOSITORY;
    try {
      const url = execSync('git remote get-url origin', { cwd: REPO_ROOT, encoding: 'utf8' }).trim();
      return url.match(/github\.com[:/](.+?)(?:\.git)?$/)?.[1];
    } catch {
      return undefined;
    }
  }

  test('既定のリポジトリ名が GitHub のリポジトリと一致する（ずれると CI が AWS のロールを引き受けられない）', () => {
    const repo = actualRepo();
    if (!repo) return; // no remote (e.g. a bare export): nothing to compare
    expect(DEFAULT_REPO).toBe(repo);
  });
});
