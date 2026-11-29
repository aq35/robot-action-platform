# ADR 一覧

決定とその理由を、1つの判断につき1ファイルで記録する。
判断を変えるときは既存の ADR を書き換えず、新しい ADR で置き換える。
書き方は [ドキュメントの書き方](../guides/writing-docs.md) を参照する。

## ADR の状態

ADR の「ステータス」には、表の状態名を一つだけ書く。実装状況は `architecture/` に記録する。
ADR 一覧にも同じ状態名を記載し、置き換えがある場合は置き換え先と対象範囲を示す。

| 状態 | 意味 |
| --- | --- |
| 提案 | 判断がレビュー中 |
| 承認 | 判断が有効 |
| 一部置き換え | 後続の ADR が判断の一部を変更した |
| 置き換え済み | 後続の ADR が判断全体を変更した |
| 廃止 | 判断は適用されなくなった |

## ADR にするもの

- ADR にするのは、後から覆すコストが高い決定だけにする（サービスの境界、データの持ち方、認証、デプロイの形など）。
- 細かい設定値の理由は、コードのコメントに書く。決定に由来するなら ADR 番号を添える。
- 検討して今はやらないと決めたものは、見直すきっかけとともに [今はやらないこと](../architecture/deferred.md) に書く。

## 決定一覧

| # | タイトル | 要点 | 状態 | 置き換え先 |
| --- | --- | --- | --- | --- |
| [0001](0001-initial-architecture.md) | 初期アーキテクチャ方針 | モノレポ、GitHub Flow、最初のサービスは ECS Fargate で常時稼働 | 一部置き換え | [0002](0002-cicd-hybrid-pipeline.md)（CI/CD 分担のみ） |
| [0002](0002-cicd-hybrid-pipeline.md) | GitHub Actions(CI)とCodePipeline(CD)のハイブリッド | GitHub ActionsはECR pushまで、CodePipelineはデプロイのみ。OIDC認証。デプロイ戦略(rolling/blueGreen)と手動承認を切替可能に | 承認 | — |
| [0003](0003-per-service-pipeline.md) | パイプラインはサービスごと | 1サービス=1 ECR=1パイプライン。トリガーはGitHub Actionsのpathフィルタ。OIDCロールはGitHub Environmentでサービスごとに分離 | 承認 | — |
| [0004](0004-ledger-service-database.md) | ledger-serviceとDB | ユーザー管理から着手。Aurora PostgreSQL専用クラスター。マイグレーションは同一イメージの`migrate`サブコマンド+`ecs run-task`。AppConfigは土台のみ | 一部置き換え | [0019](0019-user-profile-service-boundary.md)（プロフィール分離）、[0027](0027-compatible-database-releases.md)（移行） |
| [0005](0005-db-client-and-connection-pooling.md) | DBクライアントとプール設定 | GORMではなくpgx/pgxpoolを直接使用。RDS Proxyは今の接続パターン(ECS常駐+クライアント側プール)では不要。pgxpoolの接続数・寿命を明示的に固定 | 承認 | — |
| [0006](0006-ledger-core-internal-only-boundary.md) | 台帳のコア操作は内部専用 | 公開プロフィール API と内部台帳 API を区別。gRPC と記帳処理は実装済み。内部の呼び出し経路は未構成 | 一部置き換え | [0022](0022-ledger-caller-identity.md)（サービス認証と操作別認可） |
| [0007](0007-admin-bff-graphql.md) | admin-bffはGraphQL | gqlgenを採用。Cognitoトークンをそのまま転送して`ledger-service`を呼ぶ(新しいサービス間認証は作らない) | 置き換え済み | [0014](0014-cloudfront-https-and-internal-alb.md)（内部経路）、[0019](0019-user-profile-service-boundary.md)（プロフィールの参照先）、[0022](0022-ledger-caller-identity.md)（台帳 gRPC の認証のみ）、[0029](0029-admin-bff-connect-rpc.md)（GraphQL採用の判断そのもの） |
| [0008](0008-global-expansion-readiness.md) | 複数国展開への備え(通貨・時刻・データレジデンシー) | 金額はint64最小単位+通貨コード(対応済み)、UTC/TIMESTAMPTZ(対応済み)。口座のユーザー×通貨単位化、business_date、台帳からのPII分離、CDKのリージョン複製は将来対応 | 一部置き換え | [0019](0019-user-profile-service-boundary.md)（プロフィールの分離） |
| [0009](0009-scheduling-and-i18n-readiness.md) | スケジュール・多言語通知への備え | IANAタイムゾーン+UTC保存+EventBridge Scheduler、冪等性キー。翻訳責務は通知ワーカーに集約。いずれも未着手 | 承認 | — |
| [0010](0010-global-expansion-pitfalls.md) | KYC/AML・GDPR・同意履歴・CDN | KYCはアダプター構造、GDPR削除権は暗号シュレッディングで台帳の不変性と両立、フィーチャーフラグに`country_code`、同意履歴テーブル、氏名住所の国際化、CDN配信。いずれも未着手 | 一部置き換え | [0028](0028-profile-erasure-and-retention.md)（退会・削除・保持） |
| [0011](0011-authorization-permission-based.md) | 認可はpermissionベースで外部化 | コードにロール名を書かない。`pkg/authz`にCasbin(RBACエンジンをPBAC的に使う)を実装済み。user-service の `/users/{id}` で使用（0015） | 承認 | — |
| [0012](0012-aurora-connection-lifetime.md) | Aurora の接続寿命と一時停止 | 接続更新と自動停止を分けて扱う。障害時の再接続と停止・復帰を検証する | 承認 | — |
| [0013](0013-workload-placement.md) | 現行サービスの実行基盤 | ECS Fargate を維持し、新規処理はワークロードに合わせて選ぶ | 承認 | — |
| [0014](0014-cloudfront-https-and-internal-alb.md) | CloudFront の HTTPS と内部 ALB | 外からは CloudFront の HTTPS だけで入る。ALB は内部専用、サービス間は内部 ALB を使う | 承認 | — |
| [0015](0015-profile-read-authorization.md) | プロフィール参照の認可 | 他人のプロフィールは `users:read_any` が要る。読めないものは 404 | 承認 | — |
| [0016](0016-request-id-and-structured-logs.md) | リクエスト ID と構造化ログ | `X-Request-Id` をサービス間で受け渡し、slog の JSON に必ず含める | 承認 | — |
| [0017](0017-ledger-database-deletion-protection.md) | 台帳 DB の削除保護 | 既定で削除保護とスナップショット。使い捨ての環境だけ明示して外す | 承認 | — |
| [0018](0018-go-workspace-and-module-builds.md) | go.work とモジュール単体のビルド | go.work はコミットし、CI で `GOWORK=off` のビルドも確かめる | 承認 | — |
| [0019](0019-user-profile-service-boundary.md) | プロフィールのサービスと DB を台帳から分離 | プロフィールは user-service が保持する | 承認 | — |
| [0020](0020-ledger-journal-authority.md) | 確定仕訳を残高検証の正本にする | 追記専用の権限と残高照合を定める | 承認 | — |
| [0021](0021-cross-service-delivery.md) | サービス間連携の再処理 | 同期応答とコミット後の非同期連携を区別する | 承認 | — |
| [0022](0022-ledger-caller-identity.md) | 台帳のサービス認証と認可 | 呼び出し元と操作を台帳側で検証する | 承認 | — |
| [0023](0023-payment-flow-observability.md) | 決済から記帳までの可観測性 | 業務の完了を測り、ログとトレースを関連付ける | 承認 | — |
| [0024](0024-cell-adoption-trigger.md) | セル分割の導入条件 | 障害分離やデータ保管の要件が出てから設計する | 承認 | — |
| [0025](0025-opaque-identifiers.md) | サービス間の不透明な識別子 | 既存 UUID を維持し、業務ごとの識別子を分ける | 承認 | — |
| [0026](0026-ledger-recovery-readiness.md) | 本番記帳前の復旧検証 | 復旧目標を定め、復元・照合・再処理を試す | 承認 | — |
| [0027](0027-compatible-database-releases.md) | DB 移行とデプロイ | 同じ成果物で移行し、旧新の互換性を維持する | 承認 | — |
| [0028](0028-profile-erasure-and-retention.md) | 退会・削除と保持 | 保持対象を分け、復元時に削除を再適用する | 承認 | — |
| [0029](0029-admin-bff-connect-rpc.md) | admin-bffの契約をConnect-RPCに統一 | GraphQL(gqlgen)をやめ、`.proto`1本にする | 承認 | — |

ADR を追加したら、この表に1行足す。
