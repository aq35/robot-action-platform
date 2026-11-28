/**
 * Architecture fitness functions: ADR decisions written as tests, so a change
 * that breaks a decision fails CI instead of silently drifting from the ADR.
 * Each describe() names the ADR it enforces. Listed in docs/architecture/fitness-functions.md.
 */
import * as fs from 'node:fs';
import * as path from 'node:path';
import * as cdk from 'aws-cdk-lib';
import { Template } from 'aws-cdk-lib/assertions';
import { buildApp, ServiceStacks } from '../lib/app';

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
