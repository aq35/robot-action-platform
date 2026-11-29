# turbo-octo-funicular

**このリポジトリは学習目的です。**
本番サービスを最速で作るための選択ではなく、本番のマイクロサービスで実際に起きること(サービス間認証、Outbox の配送失敗、デプロイパイプラインの分離、DB-per-service の運用コスト)を手で触って理解することを目的にしています。

世界規模へ段階的に拡張できる分散システムを AWS 上で構築・検証するプロジェクトです。まず、対象利用者の課題を解くために必要な範囲を定め、その範囲で運用できる最小構成を作ります。利用状況と進出先の制約を確認しながら、対応市場、機能、処理容量を増やします。

このリポジトリは、サービスの責務、共通の要件、サービス間の契約、AWS インフラとデプロイ方法を一元管理します。現在は認証のサンプル、台帳、管理画面向け BFF を足場にしており、初期の対象利用者と提供市場は選定中です。

何を提供し、どの条件で提供範囲を広げるかは [サービス群の共通要件](docs/prd/global-service-platform.md) を参照してください。

## 一言呟き

このリポジトリは、学習を目的としています。

モノリス、泥団子を作ってでも売上が立ち、後から金と人で殴って作り直す。

事業が伸びる前に開発効率が落ちる選択して、事業が終わったら元も子もない

でも、ユーザーの端末に古いバージョンのアプリが残り続けると、泥団子が残り続ける。

古いアプリからの変なリクエストを新システム用に変換する層が増え続ける。


## 構成

- `proto/` — サービス間のgRPC契約(`.proto`)
- `pkg/` — サービス間で共有するGoライブラリ(`authmw`: Cognito JWT検証、`ledgerpb`: `proto/`から生成したgRPCコード)
- `services/` — マイクロサービス本体(Go)。サービスごとに独立したGoモジュール。
  - `sample-service/` — Cognito認証付きのサンプルHTTP API(`/health`, `/me`)
  - `ledger-service/` — 台帳サービス。HTTP はヘルスチェックのみ。記帳・残高照会は内部 gRPC で提供する（[ADR 0006](docs/adr/0006-ledger-core-internal-only-boundary.md)）
  - `user-service/` — プロフィール API と専用 Aurora PostgreSQL を持つ（[ADR 0019](docs/adr/0019-user-profile-service-boundary.md)）
  - `admin-bff/` — 管理画面用のBFF。契約は`.proto`(Connect-RPC)。Cognitoトークンを素通しして`user-service`を呼び、集約する([ADR 0029](docs/adr/0029-admin-bff-connect-rpc.md))
- `infra/` — AWS CDK(TypeScript)。共有: `NetworkStack` / `AuthStack`(Cognito) / `AppConfigStack` / `GithubOidcProviderStack`。サービスごと(`infra/lib/app.ts`の`SERVICES`): `EcrStack` / `GithubOidcRoleStack` / `FargateServiceStack` / `ServicePipelineStack` / (DBを持つ場合)`DatabaseStack` / (他サービスを呼ぶ場合)`dependsOn`で依存先のURLを自動注入
- `docs/` — 文書。開発の指針、種類ごとのフォルダ、読む順番は [docs/README.md](docs/README.md)
- `.github/workflows/` — `service-release.yml`(再利用可能ワークフロー本体)+ サービスごとの薄い呼び出し元(`ci-sample-service.yml`, `ci-ledger-service.yml`, `ci-user-service.yml`, `ci-admin-bff.yml`)

設計の全体像(システム構成図・サービス一覧・既知のギャップ)は [docs/architecture/](docs/architecture/README.md) を参照。個々の決定の背景は [ADR 一覧](docs/adr/README.md) からたどれる。

## 開発フロー

日々の Git 操作や復旧手順は [Git コマンド逆引き集](docs/guides/git-commands.md) を参照してください。

GitHub Flowを採用。`main`は常にデプロイ可能な状態を保ち、短命な作業ブランチをPR経由でマージする。

マージ後、そのサービスのディレクトリに差分があれば GitHub Actions がイメージをそのサービス専用のECRへpushし、そのサービス専用のCodePipelineが検知して(手動承認 →(DBを持つ場合)マイグレーション → )ECSへデプロイする(詳細は ADR 0002, 0003, 0004)。新サービスの追加手順は ADR 0003 に記載。

## ローカルでの動作確認

前提は Go 1.26.11（`go.work`）と Node.js 22 系（インフラ CI に合わせる）です。
リポジトリのルートで次のブロックを実行します。各括弧内の作業が終わるとルートに戻ります。

```sh
(cd services/sample-service && go build ./... && go test ./...)
(cd infra && npm ci && npx cdk synth)
```

Go のビルドは成功すると通常は何も出力しません。テストは `ok` または `[no test files]` を表示します。
CDK の合成に成功すると `infra/cdk.out/` に CloudFormation テンプレートが生成されます。
現在の構成では、このローカル合成に AWS の認証情報は不要です。

台帳の受け入れテストは Postgres を使います。Docker で起動してから実行します（未設定ならスキップされます）。

```sh
docker run --rm -d --name ledger-test-db -p 5432:5432 -e POSTGRES_PASSWORD=postgres postgres:16.4
(cd services/ledger-service && LEDGER_TEST_DATABASE_URL='postgres://postgres:postgres@localhost:5432/postgres?sslmode=disable' go test ./...)
(cd services/user-service && USER_TEST_DATABASE_URL='postgres://postgres:postgres@localhost:5432/postgres?sslmode=disable' go test ./...)
(cd infra && npm test)
```

テストが文書のどの主張を確かめているかは [文書を確かめるテスト](docs/architecture/fitness-functions.md) を参照してください。

Dockerビルドはリポジトリルートをコンテキストにする(`pkg/`を参照するため):

```sh
docker build -f services/sample-service/Dockerfile -t sample-service .
```

### admin-bff を起動する

`admin-bff` は Cognito の JWT 検証を使うため、`COGNITO_REGION` と `COGNITO_USER_POOL_ID` に実在するユーザープールを指定しないと、認証付きの呼び出しは常に失敗します(JWKS が取得できない)。
ただし起動自体は失敗せず、JWKS の取得に失敗したというログを出したまま `/health/live` で応答します。ルーティングだけを確かめたいときは、値がダミーのままでも起動できます。

```sh
cd services/admin-bff
COGNITO_REGION=ap-northeast-1 COGNITO_USER_POOL_ID=ap-northeast-1_example USER_SERVICE_URL=http://localhost:9999 go run ./cmd/admin-bff
```

別のターミナルから、Connect-RPC は素のHTTP+JSONで呼べるので `grpcurl` は不要です。

```sh
curl http://localhost:8080/health/live
curl -X POST http://localhost:8080/admin.v1.AdminService/GetMe -H "Content-Type: application/json" -d '{}'
```

有効な Cognito トークンがないため、`GetMe` は `401`(`missing bearer token` または `invalid token`)を返します。
実際にユーザー情報を取得するには、実在する Cognito ユーザープールが発行した JWT を `Authorization: Bearer <token>` に付けて呼びます。
