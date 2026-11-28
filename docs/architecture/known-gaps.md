---
covers:
  - pkg/authz/**
  - services/admin-bff/**
  - services/ledger-service/internal/grpcserver/**
  - services/ledger-service/internal/migrations/**
---

# 既知のギャップと技術的負債

【現行】未実装のことと、意図的に残している負債をここだけに記録する。
「公開を止める条件」の各行の詳細は、下の節に書く。
対応したら、この一覧から消し、[信頼性チェックリスト](reliability-checklist.md) の判定も更新する。

## 公開を止める条件

| ギャップ | 止めるもの | 解消の確認方法 |
| --- | --- | --- |
| [CloudFront からの Authorization の転送が未検証](#境界と認証) | 実際の Cognito アカウントでのログイン | 最初のデプロイで、CloudFront の URL から `/users/me` を呼び、認証が通ることを確認する |
| [WAF とアクセスログがない](#境界と認証) | 一般ユーザーへの公開 | WAF の要否とログの保存期間を決め、cdk-nag の CFR2・CFR3 を基準から消す |
| [Admin の操作別認可が未実装](#境界と認証) | Admin から本番の取引・個人データを参照する機能の公開 | [Admin 初期版の完了条件](../design/admin-console.md#提供する機能) を確認する |
| [台帳 gRPC の呼び出し元制限が未実装](#境界と認証) | 業務サービスからの本番記帳の開始 | [世界展開の台帳接続の完了条件](../design/global-expansion.md#2-台帳の内部-grpc) を確認する |
| [GraphQL Playground が有効](#境界と認証) | 一般ユーザー向けサインアップの開放 | [ギャップのテスト](fitness-functions.md#既知のギャップ) が「解消した」と失敗することを確認し、テストを反転して残す |
| [移行とデプロイの成果物が揃っていない](../adr/0027-compatible-database-releases.md) | 本番データを対象にするスキーマ変更 | 同一ダイジェストと新旧互換性を確認する |
| [退会後の保持・削除と復元が未検証](../adr/0028-profile-erasure-and-retention.md) | 実データを扱う限定公開 | 削除・保持と復元後の再適用を確かめる |
| [本番記帳の復旧が未検証](../adr/0026-ledger-recovery-readiness.md) | 実資金を扱う限定公開 | [段階別 Go / No-Go](../prd/global-service-platform.md#公開の-go--no-go) に証拠を残す |

## 承認済み・未実装の方針

| 承認した範囲 | 未実装または未検証 |
| --- | --- |
| [0012](../adr/0012-aurora-connection-lifetime.md) | DB の停止・復帰とライター切り替えを実測していない |
| [0014〜0018](../adr/README.md) | CloudFront 経由の認証は実環境で未検証。運用者の操作別認可と gRPC 経路の相関も未完了。削除保護の設定は復元の検証を代替しない |
| [0020](../adr/0020-ledger-journal-authority.md) | DB ロール分離、資格情報の交換・失効、仕訳の復元照合、先行パーティション管理 |
| [0021](../adr/0021-cross-service-delivery.md) | 受信側の重複排除、前提待ち、保持・再処理。外部返金指示は初期対象外 |
| [0022](../adr/0022-ledger-caller-identity.md) | 台帳のサービス認証と操作・対象別認可、資格情報の緊急失効 |
| [0023](../adr/0023-payment-flow-observability.md) | 分散トレース、業務指標と通知、公開経路の障害演習 |
| [0024〜0025](../adr/README.md) | セル分割は条件成立まで対象外。月額課金で使う識別子の名前空間は業務フロー実装時に検証する |
| [0026](../adr/0026-ledger-recovery-readiness.md) | RPO・RTO の合意、復元、照合、受付停止の演習 |
| [0027](../adr/0027-compatible-database-releases.md) | 同一ダイジェストを使う構成は実装済み。AWS 上の競合、旧新共存と切り戻しは未検証 |
| [0028](../adr/0028-profile-erasure-and-retention.md) | 保持・削除の記録、復元後の再適用、退会後の照会権限 |

| ADR | 残っている範囲 | 着手するきっかけ |
| --- | --- | --- |
| [0008](../adr/0008-global-expansion-readiness.md) | 【決定】業務日とリージョン複製 | 市場別の締め時刻や追加リージョンが必要になったとき |
| [0009](../adr/0009-scheduling-and-i18n-readiness.md) | 【決定】スケジュール実行、多言語通知 | 定期実行や通知機能を作るとき |
| [0010](../adr/0010-global-expansion-pitfalls.md) | 【決定】同意履歴、本人確認、CDN、祝日マスタ | 規約同意・本人確認・静的配信・営業日バッチの各機能を作るとき |

## 境界と認証

- **CloudFront からの Authorization の転送が未検証**: 外からは CloudFront の HTTPS だけで入る（[ADR 0014](../adr/0014-cloudfront-https-and-internal-alb.md)）。`Authorization` をキャッシュキーに含めて転送させているが、実際に転送されることはデプロイしないと確かめられない。
- **独自ドメインがなく、TLS の最低バージョンを指定できない**: 既定の `*.cloudfront.net` 証明書は古い TLS も受ける（cdk-nag の CFR4）。
- **WAF とアクセスログがない**: CloudFront に WAF もアクセスログもない（cdk-nag の CFR2・CFR3）。
- **VPC の中は HTTP（平文）**: CloudFront から内部 ALB、admin-bff から user-service の通信は、VPC 内を暗号化せずに流れる。
- **台帳 gRPC の呼び出し元を制限していない**: `ledger-service` の `:9090` は公開 ALB に接続していないが、許可した内部サービスだけに絞る CDK 設定もない。業務サービスができた時点でネットワーク境界を実装する（[ADR 0006](../adr/0006-ledger-core-internal-only-boundary.md)）。
- **プロフィールの代理認証と台帳のサービス認証**。`admin-bff → user-service` は Cognito トークンを転送する。[ADR 0019](../adr/0019-user-profile-service-boundary.md)
  台帳の gRPC にはサービス認証が未実装。[ADR 0022](../adr/0022-ledger-caller-identity.md)
- **認可を使っているのは `/users/{id}` だけ**: ほかのエンドポイントは「有効な JWT か」しか見ていない。`/users/{id}` は本人か `users:read_any` を持つ人だけが読める（[ADR 0015](../adr/0015-profile-read-authorization.md)）。
- **GraphQL Playground が `admin-bff` の `/` で有効**: 本番運用前に無効化を検討する（[ADR 0007](../adr/0007-admin-bff-graphql.md)）。

## データと台帳

- **台帳の所有者 ID とプロフィールの整合性**: 台帳はプロフィール DB を参照しない。口座を作る業務サービスを接続する前に、所有者の確認と退会時の扱いを決める。[ADR 0019](../adr/0019-user-profile-service-boundary.md)。退会・削除と保持区分の決定自体は[ADR 0028](../adr/0028-profile-erasure-and-retention.md)を参照(本行は「所有者IDの整合性確認」という実装前チェックが残っている旨の記録)。
- **`business_date` 列がない**: `journal_entries` は `created_at` だけで、タイムゾーンを考慮した業務日付を持たない（[ADR 0008](../adr/0008-global-expansion-readiness.md)）。
- **パーティションの自動作成がない**: `journal_entries` のパーティションは、移行実行時点の前後5か月分だけ。窓が切れる前に手動でマイグレーションを追加する。
- **DB-per-service は専用クラスターのみ**: 台帳とプロフィールは専用クラスターを持つ。費用と運用負担は [ADR 0019](../adr/0019-user-profile-service-boundary.md) の見直し条件で扱う。

## 冪等性と非同期処理

- **冪等性キーの保持期間が未設計**: `idempotency_keys` にキーを永続化しているが、保持期間・期限後に同じキーが再送された場合の扱い・安全な削除方法を決めていない。
- **同時の再送は「待機」になり、待ち時間の上限は未検証**
  - 同じ冪等性キーで同時に呼ばれると、後発の依頼は先の処理の確定を待って同じ結果を返す。[受け入れテスト](fitness-functions.md#要件の受け入れ条件) で100件同時に確かめた。
  - そのため `ErrIdempotencyInProgress`（`codes.Aborted`）は事実上返らない。
  - 先の処理が本番接続の `lock_timeout`（値は [db.go](../../services/ledger-service/internal/db/db.go) で設定）を超えると、後発の依頼はロック待ちのエラーになると見込む。これは未検証。
- **再試行予算が層ごとに設計されていない**: `admin-bff` の `/query`、user-service への HTTP 呼び出し、台帳 gRPC はそれぞれタイムアウトを持つ(値は各サービスの `main` を参照)が、各層がどれだけの余裕(リトライに使える残り時間)を下流に残すかは設計していない。
- **Outbox の発行ワーカー・コンシューマーがない**: `outbox_events` への書き込みは記帳と同じトランザクションで行うが、EventBridge などへ発行するワーカー、受信側の重複排除、可視性タイムアウトの延長、DLQ はいずれも存在しない。書き込まれたイベントは誰にも読まれない。

## データベース運用

- **マイグレーションの破壊的変更を検知するCIがない**: Expand & Contract の方針は[ADR 0004](../adr/0004-ledger-service-database.md)にあるが、危険なDDL(カラム削除・型変更など)をCIで自動ブロックする仕組み(squawk等)はまだ導入していない。

## リリース

- **フィーチャーフラグと自動ロールバックが未設定**: `AppConfigStack`の土台はあるが、実際のフラグはまだ定義していない([ADR 0004](../adr/0004-ledger-service-database.md))。CodeDeploy blueGreenのデプロイ戦略はあるが、CloudWatchアラームに連動した自動ロールバックは設定していない。

## 運用

- **呼び出しの時間の内訳が見えない**: リクエスト ID で、サービスをまたいだログを突き合わせられる（[ADR 0016](../adr/0016-request-id-and-structured-logs.md)）。ただし分散トレーシングはないので、1件の操作のどこで時間がかかったかは分からない。

## 災害復旧

- **バックアップの保持期間・PITR手順が未文書化**: 単一リージョン(`ap-northeast-1`)。Auroraの自動バックアップはデフォルトで有効で、スタックを消しても削除保護と最後のスナップショットでDBは残る([ADR 0017](../adr/0017-ledger-database-deletion-protection.md))が、保持期間とPITR(ポイントインタイムリカバリ)の復元手順は文書化していない。復旧目標(RPO/RTO)の合意・演習は[ADR 0026](../adr/0026-ledger-recovery-readiness.md)を参照。

## テスト

- **ロック順序（デッドロック防止）のテストがない**: 冪等性と記帳の一貫性は Postgres を使う [受け入れテスト](fitness-functions.md#要件の受け入れ条件) で確かめているが、逆向きの振替を同時に行う場合のロック順序は未検証。`sample-service` にはテストがない。

[全体アーキテクチャに戻る](README.md)
