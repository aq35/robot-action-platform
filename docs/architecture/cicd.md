---
covers:
  - .github/workflows/service-release.yml
  - .github/workflows/ci-*.yml
  - infra/lib/pipeline-stack.ts
  - infra/lib/github-oidc-*.ts
---

# CI/CD とデプロイ

【現行】サービスごとに、GitHub Actions がイメージを作り、CodePipeline がデプロイする。
分担の理由は [ADR 0002](../adr/0002-cicd-hybrid-pipeline.md)、サービス単位にした理由は [ADR 0003](../adr/0003-per-service-pipeline.md) を参照する。

## CI/CD の流れ

1. 短命ブランチでPRを作成 → GitHub Actionsがlint/test/dockerビルド確認。レビューとチェックの結果を確認してからマージする。
2. `main`マージ、かつそのサービスのディレクトリに差分がある場合のみ → GitHub Actionsがそのサービス専用ECRへOIDC(GitHub Environmentで権限分離)でpush
3. ECRへのpush(EventBridge)がそのサービス専用CodePipelineを起動
4. CodePipeline: Build(デプロイ用ファイル生成) → **Approve(手動承認)** → **Migrate**(DBを持つサービスのみ、`ecs run-task`でマイグレーション実行・完了待ち) → Deploy(ECSローリング or CodeDeploy Blue/Green、`-c deploymentStrategy`で切替)

[ADR 0027](../adr/0027-compatible-database-releases.md)は移行とデプロイを同一の不変イメージダイジェストに固定すると決めているが、Migrateステージの実装(`infra/lib/pipeline-stack.ts`)は固定のタスク定義ARNを使っており、このイベントが指すイメージのダイジェストをまだ移行タスクへ渡していない(承認待ち中に別ビルドが`main`に入ると、移行と後続デプロイが異なる版を見る可能性が残る)。[既知のギャップ](known-gaps.md)を参照。

## 初回デプロイの順序（ブートストラップ）

リリースの Build は ECR の成果物からイメージダイジェストを固定する。Migrate と Deploy は同じ Build 成果物を使う。
移行用タスク定義は実行ごとに登録される。古いリビジョンの整理は運用側で行う。
AWS 上のリリース競合と旧新互換性は [ADR 0027](../adr/0027-compatible-database-releases.md) の手順で検証する。

1. `GithubOidcProviderStack`(シングルトン)
2. 各サービスについて: `Ecr-<name>` → `GithubOidcRole-<name>`(出力されたロールARNをGitHubの`<name>-deploy`環境変数`AWS_DEPLOY_ROLE_ARN`に設定) → (DBがあれば)`Database-<name>` → `Service-<name>` → `Pipeline-<name>`
3. `NetworkStack` / `AuthStack` / `AppConfigStack`は共有のため、上記のどこかで一度だけデプロイされていればよい(`cdk deploy --all`で依存関係はCDKが解決する)

## PR で動くチェック

| ワークフロー | 動く条件 | 確かめること |
| --- | --- | --- |
| [ci-&lt;service&gt;.yml](../../.github/workflows/service-release.yml) | そのサービスか `pkg/` の変更 | vet、単体テスト、ビルド、go.work を使わないビルド（[ADR 0018](../adr/0018-go-workspace-and-module-builds.md)）、Docker ビルド。`main` では ECR へ push |
| [ci-pkg.yml](../../.github/workflows/ci-pkg.yml) | `pkg/` かサービスの Go コードの変更 | 共有ライブラリのテストと ADR 0011 のテスト |
| [ci-ledger-integration.yml](../../.github/workflows/ci-ledger-integration.yml) | ledger-service か `pkg/` の変更 | Postgres を使う台帳の受け入れテスト |
| [ci-user-integration.yml](../../.github/workflows/ci-user-integration.yml) | user-service か `pkg/` の変更 | Postgres を使うプロフィール認可テスト |
| [ci-infra.yml](../../.github/workflows/ci-infra.yml) | `infra/` と、テストが読むファイル（README など）の変更 | 型検査、ADR のテスト、cdk-nag のラチェット、合成 |
| [ci-docs.yml](../../.github/workflows/ci-docs.yml) | すべての PR | 文書の規則、コードが指す文書と ADR、`covers`、生成物が最新か |
| [ci-robot-edge.yml](../../.github/workflows/ci-robot-edge.yml) | `robot-edge/` の変更 | `cargo test`・`cargo clippy`（[ADR 0051](../adr/0051-robot-edge-scope-and-repo-placement.md)）。ECR へは push しない |

各テストが確かめる文書の主張は [文書を確かめるテスト](fitness-functions.md) を参照する。

プロフィールを分離するため、user-service に既存と同じ CDK 構成を適用した。
cdk-nag の基準には、その構成で既知の指摘が複製された分を記録する。
対象は CloudFront・ALB・ECS の監視設定、DB の監視とシークレット管理、CDK が生成するパイプラインの権限など。[基準ファイル](../../infra/test/nag-baseline.json)

## プロフィール分離時のデプロイ順

新しい GitHub Environment `user-service-deploy` に対象の OIDC ロール ARN を設定する。
既存環境を更新する場合は、台帳のリリース承認を保留したまま次の順序で確認する。

1. user-service の基盤とイメージを準備し、専用 DB のマイグレーションと API の準備完了を確認する。
2. admin-bff の新しいタスク定義とイメージで、内部経路のプロフィール取得を確認する。直接呼ぶクライアントも新しい入口へ切り替える。
3. [ADR 0019 の移行条件](../adr/0019-user-profile-service-boundary.md#移行条件)を満たすと確認してから、台帳のリリースを承認する。

台帳の SQL マイグレーションがプロフィール行を検出したら、パイプラインを止めて移行を計画する。

[全体アーキテクチャに戻る](README.md)

移行用 CodeBuild ロールの `ecs:RunTask` は、対象クラスターと各サービスの移行専用タスク定義ファミリーに限定する。
リビジョンは実行時に発行するため、ARN のリビジョン部分にはワイルドカードを使う。
