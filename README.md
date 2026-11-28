# turbo-octo-funicular

今まで学んできたことの復習のリポジトリ。AWS上にマイクロサービス構成のアプリを構築する。

## 構成

- `proto/` — サービス間のgRPC契約(`.proto`)
- `pkg/` — サービス間で共有するGoライブラリ(`authmw`: Cognito JWT検証、`ledgerpb`: `proto/`から生成したgRPCコード)
- `services/` — マイクロサービス本体(Go)。サービスごとに独立したGoモジュール。
  - `sample-service/` — Cognito認証付きのサンプルHTTP API(`/health`, `/me`)
  - `ledger-service/` — 台帳システムの最初の一歩(ユーザー管理)。Aurora PostgreSQLを使用。公開HTTP API(`/health`, `/users/me`, `/users/{id}`)と、内部専用gRPC(`:9090`, 台帳のコア操作のスケルトン。[ADR 0006](docs/adr/0006-ledger-core-internal-only-boundary.md))
  - `admin-bff/` — 管理画面用のGraphQL BFF(`gqlgen`)。Cognitoトークンを素通しして`ledger-service`を呼び、集約する([ADR 0007](docs/adr/0007-admin-bff-graphql.md))
- `infra/` — AWS CDK(TypeScript)。共有: `NetworkStack` / `AuthStack`(Cognito) / `AppConfigStack` / `GithubOidcProviderStack`。サービスごと(`infra/bin/infra.ts`の`services`配列): `EcrStack` / `GithubOidcRoleStack` / `FargateServiceStack` / `ServicePipelineStack` / (DBを持つ場合)`DatabaseStack` / (他サービスを呼ぶ場合)`dependsOn`で依存先のURLを自動注入
- `docs/adr/` — アーキテクチャ決定の記録
- `.github/workflows/` — `service-release.yml`(再利用可能ワークフロー本体)+ サービスごとの薄い呼び出し元(`ci-sample-service.yml`, `ci-ledger-service.yml`, `ci-admin-bff.yml`)

設計の全体像(システム構成図・ADR一覧・既知のギャップ)は [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) を参照。個々の決定の背景は [docs/adr/](docs/adr/) 配下の各ADR(0001〜0010)に記録している。

## 開発フロー

GitHub Flowを採用。`main`は常にデプロイ可能な状態を保ち、短命な作業ブランチをPR経由でマージする。

マージ後、そのサービスのディレクトリに差分があれば GitHub Actions がイメージをそのサービス専用のECRへpushし、そのサービス専用のCodePipelineが検知して(手動承認 →(DBを持つ場合)マイグレーション → )ECSへデプロイする(詳細は ADR 0002, 0003, 0004)。新サービスの追加手順は ADR 0003 に記載。

## ローカルでの動作確認

```sh
cd services/sample-service   # または services/ledger-service
go build ./...
go test ./...

cd infra
npm ci
npx cdk synth
```

Dockerビルドはリポジトリルートをコンテキストにする(`pkg/`を参照するため):

```sh
docker build -f services/sample-service/Dockerfile -t sample-service .
```
