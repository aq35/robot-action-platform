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

## 初回デプロイの順序（ブートストラップ）

1. `GithubOidcProviderStack`(シングルトン)
2. 各サービスについて: `Ecr-<name>` → `GithubOidcRole-<name>`(出力されたロールARNをGitHubの`<name>-deploy`環境変数`AWS_DEPLOY_ROLE_ARN`に設定) → (DBがあれば)`Database-<name>` → `Service-<name>` → `Pipeline-<name>`
3. `NetworkStack` / `AuthStack` / `AppConfigStack`は共有のため、上記のどこかで一度だけデプロイされていればよい(`cdk deploy --all`で依存関係はCDKが解決する)

[全体アーキテクチャに戻る](README.md)
