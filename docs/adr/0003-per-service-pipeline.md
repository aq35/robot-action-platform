# ADR 0003: パイプラインの単位はサービスごと

## ステータス

承認

## コンテキスト

モノレポに複数のマイクロサービスを置く前提で、CodePipelineをどの単位で走らせるかを決める必要がある。マイクロサービスの原則上、あるサービスの変更が他サービスのデプロイを引き起こしたり、ブロックしたりしてはならない(一斉デプロイの禁止)。

## 決定事項

- **1マイクロサービス = 1 ECRリポジトリ = 1 CodePipeline**。`services/<name>/`ディレクトリを増やすごとに、そのサービス専用の`EcrStack` / `GithubOidcRoleStack` / `FargateServiceStack` / `ServicePipelineStack`を1組追加する(`infra/bin/infra.ts`の`services`配列にエントリを追加するだけで済むように汎用化した)。
- **トリガー条件は「`main`へのマージ」かつ「そのサービスのディレクトリに差分がある」**。これはAWS側(CodePipeline)ではなくGitHub Actions側のpathフィルタで判定する(`.github/workflows/ci-<service>.yml`の`paths: ["services/<name>/**", ...]`)。CodePipeline自体はそのサービス専用のECRリポジトリへのpushイベント(EventBridge)だけを見ているため、他サービスの変更では起動しない。
- **GitHub ActionsのCI/CD本体は再利用可能ワークフロー化**: `.github/workflows/service-release.yml`が本体(test → docker-build → push-to-ecr)で、サービスごとの`.github/workflows/ci-<service>.yml`は`service_name`を渡すだけの薄い呼び出し元にする。
- **サービスごとにOIDC権限を分離**: GitHub OIDC Providerはアカウントに1つしか作れないため、`GithubOidcProviderStack`で1回だけ作成する。各サービスの`push-to-ecr`ジョブはGitHub Actionsの`environment: <service>-deploy`で実行し、そのサービス専用のIAMロール(`GithubOidcRoleStack`)だけがその`environment`からのOIDCトークンを引き受けられるようにする。これにより、あるサービスのCIがAWS上で他サービスのECRリポジトリへpushすることはできない。
- `infra/**`の変更はどのサービスのパイプラインも起動しない(ADR 0002の通り、別管理)。

## 影響

- 新サービスを追加する手順:
  1. `services/<name>/`にGoモジュールを作成
  2. `infra/bin/infra.ts`の`services`配列にエントリを追加
  3. `.github/workflows/ci-<name>.yml`を追加(`ci-sample-service.yml`をコピーして`service_name`とpathを変更)
  4. GitHubリポジトリに`environment: <name>-deploy`を作成し、`cdk deploy`後に出力される`GithubOidcRole-<name>`スタックの`DeployRoleArn`をその環境の変数`AWS_DEPLOY_ROLE_ARN`に設定
- 初回デプロイ順序: `GithubOidcProviderStack` → (各サービスについて) `Ecr-<name>` → `GithubOidcRole-<name>` → `NetworkStack`/`AuthStack`(共有) → `Service-<name>` → `Pipeline-<name>`。
- DBを持つサービスを追加する際は、`ServicePipelineStack`の`Approve`と`Deploy`の間に`Migrate`ステージ(VPC内CodeBuildでのマイグレーション実行)を追加する。Expand & Contractパターン(カラム追加→新旧両方書き込み→旧カラム削除の3段階デプロイ)を前提に設計し、このADRに追記する。
