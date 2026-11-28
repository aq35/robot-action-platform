# turbo-octo-funicular 全体アーキテクチャ

現行サービスと将来候補の責務は [サービス一覧](service-catalog.md) を参照してください。

プロジェクトの目的と提供範囲は [サービス群の共通要件](prd/global-service-platform.md) を参照してください。
初期構成と市場を広げる際の判断基準は [世界展開を見据えた設計ルール](global-architecture.md) にまとめています。

このドキュメントは [docs/adr/](adr/) にある決定事項（承認済みの判断と提案を含む）を1枚に統合したものです。個々の決定の背景・理由はADR本文を参照してください。無停止・冪等性の観点での網羅的なチェックリストは [docs/reliability-checklist.md](reliability-checklist.md) を参照。

## システム構成図

```mermaid
flowchart TB
    Dev[開発者] -->|push / PR| GH[GitHub: main + 短命ブランチ]

    subgraph CI[GitHub Actions - サービスごと]
        GHA["service-release.yml<br/>test → docker build → push"]
    end
    GH --> GHA

    subgraph ECRs[ECR - サービスごとに1リポジトリ]
        ECR1[sample-service]
        ECR2[ledger-service]
        ECR3[admin-bff]
    end
    GHA -->|OIDC, GitHub Environmentで権限分離| ECRs

    ECRs -->|イメージpushイベント| EB[EventBridge]

    subgraph CP[CodePipeline - サービスごとに1本]
        direction LR
        Src[Source: ECR] --> Build[Build] --> Appr[Approve<br/>手動承認] --> Mig["Migrate<br/>(DBを持つサービスのみ)"] --> Dep[Deploy]
    end
    EB --> CP

    subgraph VPC[VPC - ap-northeast-1]
        subgraph ECS[ECS Fargate]
            S1["sample-service<br/>/health /me"]
            S2["ledger-service<br/>/health /users/*<br/>:9090 gRPC（呼び出し経路未構成）"]
            S3["admin-bff<br/>GraphQL /query (ADR0007)"]
        end
        DB[(Aurora PostgreSQL<br/>Serverless v2)]
        S2 --- DB
    end
    Dep --> ECS

    S1 -.->|JWT検証| Cognito[Amazon Cognito User Pool]
    S2 -.->|JWT検証| Cognito
    S3 -.->|JWT検証| Cognito
    S3 -->|Bearerトークンを転送| S2

    AppConfig[AWS AppConfig<br/>土台のみ、フラグ未定義]
```

## リポジトリ構成

```
proto/                  サービス間のgRPC契約(.proto)
pkg/                     共有Goライブラリ: authmw(Cognito JWT検証), ledgerpb(protoから生成)
services/
  sample-service/        最初のサンプルAPI
  ledger-service/        ユーザー管理と台帳コア + Aurora PostgreSQL
  admin-bff/              管理画面用GraphQL BFF
infra/                   AWS CDK(TypeScript)。bin/infra.ts の services配列でサービスを追加
docs/adr/                決定事項(本ドキュメントの元ネタ)
.github/workflows/       service-release.yml(本体) + サービスごとの薄い呼び出し元
```

## CI/CDの流れ(ADR 0002, 0003)

1. 短命ブランチでPRを作成 → GitHub Actionsがlint/test/dockerビルド確認。レビューとチェックの結果を確認してからマージする。
2. `main`マージ、かつそのサービスのディレクトリに差分がある場合のみ → GitHub Actionsがそのサービス専用ECRへOIDC(GitHub Environmentで権限分離)でpush
3. ECRへのpush(EventBridge)がそのサービス専用CodePipelineを起動
4. CodePipeline: Build(デプロイ用ファイル生成) → **Approve(手動承認)** → **Migrate**(DBを持つサービスのみ、`ecs run-task`でマイグレーション実行・完了待ち) → Deploy(ECSローリング or CodeDeploy Blue/Green、`-c deploymentStrategy`で切替)

## サービス一覧

| サービス | 役割 | 外部公開 | DB |
|---|---|---|---|
| `sample-service` | 学習用サンプルAPI(`/health`, `/me`) | ○(Cognito認証) | なし |
| `ledger-service` | ユーザー管理(`/users/*`) + 台帳コア(`accounts`/`journal_entries`、gRPC `:9090`、ADR0006) | `/users/*`は○、gRPCは内部専用(未配線) | Aurora PostgreSQL専用クラスター |
| `admin-bff` | 管理画面用GraphQL BFF。Cognitoトークンを素通しして`ledger-service`を集約(ADR0007) | ○(Cognito認証) | なし |

## ADR一覧

| # | タイトル | 要点 |
|---|---|---|
| [0001](adr/0001-initial-architecture.md) | 初期アーキテクチャ方針 | モノレポ、GitHub Flow、最初のサービスはECS/Fargate常時稼働型。CI/CD分担部分は0002で置き換え |
| [0002](adr/0002-cicd-hybrid-pipeline.md) | GitHub Actions(CI)とCodePipeline(CD)のハイブリッド | GitHub ActionsはECR pushまで、CodePipelineはデプロイのみ。OIDC認証。デプロイ戦略(rolling/blueGreen)と手動承認を切替可能に |
| [0003](adr/0003-per-service-pipeline.md) | パイプラインはサービスごと | 1サービス=1 ECR=1パイプライン。トリガーはGitHub Actionsのpathフィルタ。OIDCロールはGitHub Environmentでサービスごとに分離 |
| [0004](adr/0004-ledger-service-database.md) | ledger-serviceとDB | ユーザー管理から着手。Aurora PostgreSQL専用クラスター。マイグレーションは同一イメージの`migrate`サブコマンド+`ecs run-task`。AppConfigは土台のみ |
| [0005](adr/0005-db-client-and-connection-pooling.md) | DBクライアントとプール設定 | GORMではなくpgx/pgxpoolを直接使用。RDS Proxyは今の接続パターン(ECS常駐+クライアント側プール)では不要。pgxpoolの接続数・寿命を明示的に固定 |
| [0006](adr/0006-ledger-core-internal-only-boundary.md) | 台帳のコア操作は内部専用 | 公開プロフィール API と内部台帳 API を区別。gRPC と記帳処理は実装済み。内部の呼び出し経路は未構成 |
| [0007](adr/0007-admin-bff-graphql.md) | admin-bffはGraphQL | gqlgenを採用。Cognitoトークンをそのまま転送して`ledger-service`を呼ぶ(新しいサービス間認証は作らない) |
| [0008](adr/0008-global-expansion-readiness.md) | 複数国展開への備え(通貨・時刻・データレジデンシー) | 金額はint64最小単位+通貨コード(対応済み)、UTC/TIMESTAMPTZ(対応済み)。口座のユーザー×通貨単位化、business_date、台帳からのPII分離、CDKのリージョン複製は将来対応 |
| [0009](adr/0009-scheduling-and-i18n-readiness.md) | スケジュール・多言語通知への備え | IANAタイムゾーン+UTC保存+EventBridge Scheduler、冪等性キー。翻訳責務は通知ワーカーに集約。いずれも未着手 |
| [0010](adr/0010-global-expansion-pitfalls.md) | KYC/AML・GDPR・同意履歴・CDN | KYCはアダプター構造、GDPR削除権は暗号シュレッディングで台帳の不変性と両立、フィーチャーフラグに`country_code`、同意履歴テーブル、氏名住所の国際化、CDN配信。いずれも未着手 |
| [0011](adr/0011-authorization-permission-based.md) | 認可はpermissionベースで外部化 | コードにロール名を書かない。`pkg/authz`にCasbin(RBACエンジンをPBAC的に使う)の認可ミドルウェアをテンプレートとして実装済み。どのサービスもまだ未使用 |
| [0012](adr/0012-aurora-connection-lifetime.md) | 【案】Aurora の接続寿命と一時停止 | 接続更新と自動停止を分けて扱う。障害時の再接続と停止・復帰を検証する |

## 既知のギャップ・技術的負債

- **サービス間認証はエンドユーザーのトークン転送のみ**: `admin-bff → ledger-service`は呼び出し元ユーザーのCognitoトークンを転送する前提。バックグラウンド処理(ユーザーが存在しない呼び出し)のための仕組みはまだない(ADR0007)。
- **`ledger-service`の`:9090` gRPCはどのセキュリティグループ/リスナーにも接続されていない**: 記帳ロジック自体は実装済みだが、呼び出し元となる業務サービスができた時点でネットワーク境界を実装する(ADR0006)。
- **`ledger-service`の`users`テーブルはPIIと台帳データが同居**: ADR0006/0008で指摘した既知のズレ。多国展開やデータレジデンシー要件が出た時点で分離を検討する。
- **DB-per-serviceは専用クラスターのみ**: `ledger-service`専用のAuroraクラスター。2つ目のDB利用サービスが出た時点で、共有クラスター+論理分離への切替を検討する(ADR0004)。
- **Outboxの発行ワーカーが無い**: `outbox_events`への書き込み(トランザクショナルOutbox)は実装したが、EventBridge等へ実際に発行するワーカーは未実装(docs/reliability-checklist.md Area 4)。
- **自動テストは`pkg/authz`のみ**: `ledgercore`(冪等性・ロック順序)はPostgres接続が必要でユニットテスト未整備。他サービスの`go test ./...`もコンパイル確認のみ。
- **GraphQL Playgroundが`admin-bff`の`/`で有効**: 開発時の利便性のため。本番運用前に無効化を検討する(ADR0007)。
- **認可(authorization)はテンプレートがあるだけで、どのサービスも使っていない**: `pkg/authz`(Casbin)は実装済みだが、全サービスは依然「有効なJWTか」しか見ておらず、「誰が何をできるか」の判定は組み込まれていない(ADR0011)。`ledger-service`の`/users/{id}`は本人以外でも取得できる。
- **パーティション自動作成バッチが無い**: `journal_entries`のパーティションは移行実行時点を基準に前後5ヶ月分しか作っていない(docs/reliability-checklist.md Area 3)。

## 初回デプロイの順序(ブートストラップ)

1. `GithubOidcProviderStack`(シングルトン)
2. 各サービスについて: `Ecr-<name>` → `GithubOidcRole-<name>`(出力されたロールARNをGitHubの`<name>-deploy`環境変数`AWS_DEPLOY_ROLE_ARN`に設定) → (DBがあれば)`Database-<name>` → `Service-<name>` → `Pipeline-<name>`
3. `NetworkStack` / `AuthStack` / `AppConfigStack`は共有のため、上記のどこかで一度だけデプロイされていればよい(`cdk deploy --all`で依存関係はCDKが解決する)
