---
covers:
  - infra/lib/app.ts
  - infra/lib/services/fargate-service-stack.ts
  - proto/**
---

# turbo-octo-funicular 全体アーキテクチャ

【現行】リポジトリのコードと CDK が定義する構成をまとめる。
判断の理由は、[ADR 一覧](../adr/README.md) から各 ADR をたどる。
目的と提供範囲は [サービス群の共通要件](../prd/global-service-platform.md) を参照する。
市場を広げるときの構成は [世界展開の設計案](../design/global-expansion.md) を参照する。

| 知りたいこと | 文書 |
| --- | --- |
| CI/CD の流れと初回デプロイの順序 | [CI/CD とデプロイ](cicd.md) |
| 未実装のことと技術的負債 | [既知のギャップ](known-gaps.md) |
| スケジュール・ロボット連携(提案段階)の未決事項 | [スケジュール・ロボット連携の既知のギャップ](known-gaps-schedule-robot.md) |
| 検討したうえで今はやらないこと | [今はやらないこと](deferred.md) |
| 無停止・冪等性の対応状況 | [信頼性チェックリスト](reliability-checklist.md) |
| 文書の主張を確かめるテスト | [文書を確かめるテスト](fitness-functions.md) |
| 台帳の gRPC の RPC とメッセージ | [台帳の gRPC API](ledger-api.md)（proto から生成） |
| admin-bff の RPC とメッセージ | [admin の gRPC API](admin-api.md)（proto から生成） |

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
        ECR4[user-service]
    end
    GHA -->|OIDC, GitHub Environmentで権限分離| ECRs

    ECRs -->|イメージpushイベント| EB[EventBridge]

    subgraph CP[CodePipeline - サービスごとに1本]
        direction LR
        Src[Source: ECR] --> Build[Build] --> Appr[Approve<br/>手動承認] --> Mig["Migrate<br/>(DBを持つサービスのみ)"] --> Dep[Deploy]
    end
    EB --> CP

    User[利用者] -->|HTTPS| CF["CloudFront<br/>サービスごとに1つ (ADR0014)"]
    CF -->|VPC オリジン| ALB

    subgraph VPC[VPC - ap-northeast-1]
        ALB["内部 ALB<br/>サービスごとに1つ"] --> ECS
        subgraph ECS[ECS Fargate]
            S1["sample-service<br/>/health /me"]
            S2["ledger-service<br/>/health<br/>:9090 gRPC（呼び出し経路未構成）"]
            S3["admin-bff<br/>Connect-RPC /admin.v1.AdminService (ADR0029)"]
            S4["user-service<br/>/users/* (ADR0019)"]
        end
        DB[(Aurora PostgreSQL<br/>Serverless v2)]
        S2 --- DB
        S4 --- UDB[(プロフィール専用 Aurora PostgreSQL)]
    end
    Dep --> ECS

    S1 -.->|JWT検証| Cognito[Amazon Cognito User Pool]
    S4 -.->|JWT検証| Cognito
    S3 -.->|JWT検証| Cognito
    S3 -->|内部 ALB 経由でトークンを転送| S4

    AppConfig[AWS AppConfig<br/>土台のみ、フラグ未定義]
```

## リポジトリ構成

```
proto/                  サービス間のgRPC契約(.proto)
pkg/                     共有Goライブラリ: authmw(JWT検証), authz(認可), httpserver, observability(リクエストID・ログ), ledgerpb(protoから生成)
services/
  sample-service/        最初のサンプルAPI
  ledger-service/        台帳コア + Aurora PostgreSQL
  user-service/          プロフィール API + 専用 Aurora PostgreSQL
  admin-bff/              管理画面用BFF(Connect-RPC)
infra/                   AWS CDK(TypeScript)。lib/app.ts の SERVICES でサービスを追加
docs/                    文書。全体の地図は docs/README.md
.github/workflows/       service-release.yml(本体) + サービスごとの薄い呼び出し元
```
## サービス一覧

| サービス | 役割 | 外部からの入口 | DB |
|---|---|---|---|
| `sample-service` | 学習用サンプルAPI(`/health`, `/me`) | CloudFront の HTTPS（Cognito 認証） | なし |
| `ledger-service` | 台帳コア([複式簿記の基本](../guides/ledger-double-entry-basics.md)) | HTTP はヘルスチェックのみ。gRPC は内部専用（未配線） | 専用 Aurora PostgreSQL |
| `user-service` | プロフィール管理と参照時の認可 | CloudFront の HTTPS（Cognito 認証） | 専用 Aurora PostgreSQL |
| `admin-bff` | 管理画面用BFF(Connect-RPC)。Cognitoトークンを素通しして、内部 ALB 経由で `user-service` のプロフィールを集約 | CloudFront の HTTPS（Cognito 認証） | なし |
| 業務サービス【案】 | 注文と決済連携を同一サービス内のモジュールに置き、確定した取引を台帳へ渡す。[世界展開の設計](../design/global-expansion.md#初期検証で増やさないもの) | 未構成 | 未決 |
| 利用権管理【案】 | 初期検証の対象外。独立サービス化は必要な業務が増えたときに判断する | 未構成 | 未決 |
