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
| [0001](0001-initial-architecture.md) | 初期アーキテクチャ方針 | モノレポ、GitHub Flow、最初のサービスは ECS Fargate で常時稼働 | 一部置き換え | [0002](0002-cicd-hybrid-pipeline.md)（CI/CD 分担のみ）、[0031](0031-edge-auth-and-internal-service-auth.md)（認証方針のみ） |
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
| [0014](0014-cloudfront-https-and-internal-alb.md) | CloudFront の HTTPS と内部 ALB | 外からは CloudFront の HTTPS だけで入る。ALB は内部専用、サービス間は内部 ALB を使う | 一部置き換え | [0031](0031-edge-auth-and-internal-service-auth.md)（`Authorization` ヘッダーの扱いのみ） |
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
| [0029](0029-admin-bff-connect-rpc.md) | admin-bffの契約をConnect-RPCに統一 | GraphQL(gqlgen)をやめ、`.proto`1本にする | 置き換え済み | [0032](0032-admin-bff-graphql-for-production.md)（GraphQL再採用の判断そのもの） |
| [0030](0030-shift-to-production-basis.md) | 開発方針の前提を実務基準に切り替える | 学習目的ではなく、プロダクション運用・チーム開発に耐える設計を基準にする | 提案 | — |
| [0031](0031-edge-auth-and-internal-service-auth.md) | 外部認証をエッジに寄せる | CloudFront+Lambda@Edgeで外部認証を完結。サービス間はサービス自身の認証(IAM/mTLS、未決)で担保 | 提案 | — |
| [0032](0032-admin-bff-graphql-for-production.md) | admin-bffの契約をGraphQLに戻す | 実務基準での前向きな判断として再採用。ADR 0029の再考条件はまだ事実としては満たされていない | 提案 | — |
| [0033](0033-graphql-auth-directive-adapter.md) | GraphQLの`@auth`ディレクティブ | `pkg/authz`を呼ぶ薄いアダプターとして実装。ADR 0032の承認が前提 | 提案 | — |
| [0034](0034-module-boundaries-and-dependency-direction.md) | モジュール境界と依存方向の一方向ルール | コンテキストが2つ以上に増えたときに適用。重厚なDIコンテナは使わない | 提案 | — |
| [0035](0035-feature-flag-standard.md) | Feature Flagの標準形 | 環境変数ベースの単純な分岐。具体的な利用例はまだない | 提案 | — |
| [0036](0036-event-driven-schedule-and-robot-control.md) | スケジュール・ロボット制御のイベント駆動化 | DBポーリングをやめ、EventBridge SchedulerとIoT Core Rulesでトリガーする | 提案 | — |
| [0037](0037-multi-tenant-boundary.md) | マルチテナント境界の実装方式 | `tenant_id`列+アプリ層フィルタ。既存3サービスの遡及適用は対象外 | 提案 | — |
| [0038](0038-robot-pooling-and-failover.md) | ロボットのモデル/個体プール化と故障時差し替え | モデル指定予約と個体割り当て、故障時の同一モデル差し替え検知 | 提案 | — |
| [0039](0039-robot-two-layer-state-management.md) | ロボット状態の2層管理 | リアルタイム層(IoT Core Device Shadow、コスト未検証)と予約台帳ステータスの分離 | 提案 | — |
| [0040](0040-schedule-data-lifecycle.md) | スケジュールデータのHot/Cold/Archiveライフサイクル | 24時間でHot→Cold、一定期間後にArchive(S3)へ。スナップショット同梱 | 提案 | — |
| [0041](0041-robot-live-video-viewing.md) | ロボット映像のリアルタイム視聴 | WebRTC第一候補、視聴者がいない間は配信停止。方式は実装PRで比較 | 提案 | — |
| [0042](0042-robot-remote-command-authorization-gateway.md) | ロボットへの命令は複数経路(クラウド/直接接続)に対応する(全面改訂) | 直接接続の禁止を撤回。共通Command Gateway/Executorと独立した飛行安全制御をどの経路からも迂回させない | 提案 | — |
| [0043](0043-business-alert-and-system-error-separation.md) | 業務アラートとシステムエラーの記録先分離 | 4分類(BIZ/SYS)でDB通知とログを分ける。IDはADR 0016/0023を再利用(新設しない) | 提案 | — |
| [0044](0044-testability-clock-and-io-ports.md) | テスト容易性: Clock/AWS/実機I/Oのポート分離 | 時間とAWS呼び出しをポート越しに抽象化し、評価の大半をローカルgo testで完結させる | 提案 | — |
| [0045](0045-schedule-robot-tenant-offboarding-and-retention.md) | テナント退会時のスケジュール・ロボット台帳の削除・保持方針 | 即時の通信遮断、猶予期間後の個人情報削除、監査データは匿名化して法定保存期間保持 | 提案 | — |
| [0046](0046-robot-device-credential-lifecycle.md) | ロボット実機のデバイス資格情報ライフサイクル | 個体ごとのX.509証明書、フリートプロビジョニング、自動ローテーション、即時失効 | 提案 | — |
| [0047](0047-schedule-job-separation-and-multi-channel-advance.md) | Routineの進行判定は実機が担い、Scheduleは時間指定Triggerの一種として扱う(個人向けに改訂) | Scheduleを時間指定Triggerの一種に再定義。ステップ進行判定をクラウドの一元CASから実機のAutonomous Behaviorへ移した | 提案 | — |
| [0048](0048-robot-ota-maintenance-and-zero-downtime-cloud.md) | ロボットフリートのOTAメンテナンスとクラウド無停止運用 | 1テナント1台までのローリング更新、IoT Jobsのカナリア配信、SSM Parameter StoreのメンテナンスモードフラグがADR0035の最初の適用例 | 提案 | — |
| [0049](0049-robot-face-asset-prefetch-and-state-sync.md) | ロボットの顔アセット事前配布と軽量な状態同期 | 顔は映像でなく状態コードのみ同期。アセットはS3+CloudFrontで事前配布。レンダリング方式は本リポジトリの対象外 | 提案 | — |
| [0050](0050-job-steps-and-behavior-policies.md) | RoutineはActionの配列と、自律的な振る舞いの2層で構成する(個人向けに改訂) | Step→Action、BehaviorPolicy→常駐の振る舞いに読み替え。充電判断・競合判定もAutonomous Behaviorに含めた | 提案 | — |
| [0051](0051-robot-edge-scope-and-repo-placement.md) | ロボットエッジ(Rust/ラズパイ)をこのリポジトリで扱う方針 | 新規`robot-edge/`(Cargo workspace)を追加。ADR0003の1サービス=1パイプラインの対象外とし、配布はADR0048のOTAを再利用 | 提案 | — |
| [0052](0052-robot-edge-cargo-workspace-and-nodes.md) | Cargo workspace構成とノード分割(飛行型・複数経路対応に更新) | 共通型クレート+役割ごとのバイナリ(flight-intent/safety-monitor/comm-adapter/scheduler)。ノード間IPCはまずUnixソケット、Zenoh等は将来候補 | 提案 | — |
| [0053](0053-robot-edge-shared-types-from-proto.md) | エッジ側の型定義は`schedulerobot.proto`を単一の正本にする | Rust側は`prost`で同じprotoから生成し、独自に型を再定義しない。GraphQLはエッジが参照しない | 提案 | — |
| [0054](0054-robot-edge-failsafe-and-deadman-switch.md) | 飛行安全フェイルセーフは独立した飛行制御層が担う(全面改訂、承認保留) | モーター停止を既定動作にしない。「背面着地」は誤解釈のため撤回、故障種別ごとの安全対応は未検証のまま | 提案 | — |
| [0055](0055-robot-edge-offline-persistence-and-reconcile.md) | エッジ側のローカル永続化と実行履歴の同期(個人向け・複数経路対応に改訂) | クラウド側CAS判定への事後同期を廃止。Routineの進行状態はローカルが正本、ExecutionHistoryのみクラウドへ同期。直接接続経由の操作も同じ仕組みに乗せる | 提案 | — |
| [0056](0056-cloud-authority-vs-physical-execution-state.md) | クラウドの正本・実機の物理的実行・確認済み状態を区別する | PR#19レビューで判明した矛盾への対応。不可逆なStepはCAS不一致でも無条件上書きせず人間の確認を求める。FAILEDは物理停止の証明ではない | 提案 | — |
| [0057](0057-work-plan-template-entity.md) | Plan(作業計画)はRoutineに統合し、独立したエンティティにしない(個人向けに改訂) | 独立のPlanエンティティを廃止し、RoutineがAction列を直接持つ。テンプレート再利用は初期スコープで想定しない | 提案 | — |
| [0058](0058-site-floor-location-master-data.md) | 拠点(Site/Floor/Location)マスタデータを新設する | destination_id/facility_idの登録元を定義。3階層でテナント境界内に限定 | 提案 | — |
| [0059](0059-schedule-robot-permission-model.md) | 本ドメインの権限はpermissionベースとし、ロール名を固定しない | ADR 0011の既存の仕組みを再利用。業務シナリオの5役割はpermissionの組み合わせ例として扱う | 提案 | — |
| [0060](0060-drone-state-authority.md) | 機体状態の独立軸と観測の正本 | 飛行・行動・安全許可・通信等を区別し、状態の鮮度と実行許可を分離 | 提案 | — |
| [0061](0061-drone-execution-contract.md) | 実機主体の命令受付と実行単位 | 命令・発火機会・Job・Action試行の重複排除と復旧契約 | 提案 | — |
| [0062](0062-drone-communication-contract.md) | 通信経路と命令の意味の分離 | 経路切替・結果照会・共通認可・重複排除の契約。方式選定は検証後 | 提案 | — |
| [0063](0063-drone-ownership-and-local-authorization.md) | 機体識別・所有権・端末資格情報・操作許可の分離 | 有限のオフライン許可、失効、所有権世代、譲渡・初期化の契約 | 提案 | — |
| [0064](0064-drone-flight-control-boundary.md) | 行動実行と飛行制御の障害境界 | 独立した安全判定・共通原因故障・段階的検証。飛行安全承認は保留 | 提案 | — |

ADR を追加したら、この表に1行足す。
