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

## 承認済み・未実装の方針

| ADR | 残っている範囲 | 着手するきっかけ |
| --- | --- | --- |
| [0008](../adr/0008-global-expansion-readiness.md) | 【決定】業務日、個人情報の分離、リージョン複製 | 市場別の締め時刻、データの保管場所、追加リージョンがそれぞれ必要になったとき |
| [0009](../adr/0009-scheduling-and-i18n-readiness.md) | 【決定】スケジュール実行、多言語通知 | 定期実行や通知機能を作るとき |
| [0010](../adr/0010-global-expansion-pitfalls.md) | 【決定】同意履歴、本人確認、CDN、祝日マスタ | 規約同意・本人確認・静的配信・営業日バッチの各機能を作るとき |

## 境界と認証

- **CloudFront からの Authorization の転送が未検証**: 外からは CloudFront の HTTPS だけで入る（[ADR 0014](../adr/0014-cloudfront-https-and-internal-alb.md)）。`Authorization` をキャッシュキーに含めて転送させているが、実際に転送されることはデプロイしないと確かめられない。
- **独自ドメインがなく、TLS の最低バージョンを指定できない**: 既定の `*.cloudfront.net` 証明書は古い TLS も受ける（cdk-nag の CFR4）。
- **WAF とアクセスログがない**: CloudFront に WAF もアクセスログもない（cdk-nag の CFR2・CFR3）。
- **VPC の中は HTTP（平文）**: CloudFront から内部 ALB、admin-bff から ledger-service の通信は、VPC 内を暗号化せずに流れる。
- **台帳 gRPC の呼び出し元を制限していない**: `ledger-service` の `:9090` は公開 ALB に接続していないが、許可した内部サービスだけに絞る CDK 設定もない。業務サービスができた時点でネットワーク境界を実装する（[ADR 0006](../adr/0006-ledger-core-internal-only-boundary.md)）。
- **サービス間認証はエンドユーザーのトークン転送のみ**: `admin-bff → ledger-service` は呼び出し元ユーザーの Cognito トークンを転送する。ユーザーがいないバックグラウンド処理のための仕組みはない（[ADR 0007](../adr/0007-admin-bff-graphql.md)）。
- **認可を使っているのは `/users/{id}` だけ**: ほかのエンドポイントは「有効な JWT か」しか見ていない。`/users/{id}` は本人か `users:read_any` を持つ人だけが読める（[ADR 0015](../adr/0015-profile-read-authorization.md)）。
- **GraphQL Playground が `admin-bff` の `/` で有効**: 本番運用前に無効化を検討する（[ADR 0007](../adr/0007-admin-bff-graphql.md)）。

## データと台帳

- **`users` テーブルで PII と台帳データが同居**: 多国展開やデータレジデンシーの要件が出た時点で分離を検討する（[ADR 0008](../adr/0008-global-expansion-readiness.md)）。
- **`business_date` 列がない**: `journal_entries` は `created_at` だけで、タイムゾーンを考慮した業務日付を持たない（[ADR 0008](../adr/0008-global-expansion-readiness.md)）。
- **パーティションの自動作成がない**: `journal_entries` のパーティションは、移行実行時点の前後5か月分だけ。窓が切れる前に手動でマイグレーションを追加する。
- **DB-per-service は専用クラスターのみ**: 2つ目の DB 利用サービスが出た時点で、共有クラスターと論理分離への切り替えを検討する（[ADR 0004](../adr/0004-ledger-service-database.md)）。

## 冪等性と非同期処理

- **同時の再送は「待機」になり、待ち時間の上限は未検証**
  - 同じ冪等性キーで同時に呼ばれると、後発の依頼は先の処理の確定を待って同じ結果を返す。[受け入れテスト](fitness-functions.md#要件の受け入れ条件) で100件同時に確かめた。
  - そのため `ErrIdempotencyInProgress`（`codes.Aborted`）は事実上返らない。
  - 先の処理が本番接続の `lock_timeout`（値は [db.go](../../services/ledger-service/internal/db/db.go) で設定）を超えると、後発の依頼はロック待ちのエラーになると見込む。これは未検証。
- **Outbox の発行ワーカーがない**: `outbox_events` への書き込みは記帳と同じトランザクションで行うが、EventBridge などへ発行するワーカーがない。書き込まれたイベントは誰にも読まれない。

## 運用

- **呼び出しの時間の内訳が見えない**: リクエスト ID で、サービスをまたいだログを突き合わせられる（[ADR 0016](../adr/0016-request-id-and-structured-logs.md)）。ただし分散トレーシングはないので、1件の操作のどこで時間がかかったかは分からない。

## テスト

- **ロック順序（デッドロック防止）のテストがない**: 冪等性と記帳の一貫性は Postgres を使う [受け入れテスト](fitness-functions.md#要件の受け入れ条件) で確かめているが、逆向きの振替を同時に行う場合のロック順序は未検証。`sample-service` にはテストがない。

[全体アーキテクチャに戻る](README.md)
