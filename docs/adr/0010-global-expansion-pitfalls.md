# ADR 0010: グローバル展開の追加の落とし穴(KYC/AML・GDPR・同意履歴・CDN)

## ステータス

一部置き換え

退会・削除・保持の判断は [ADR 0028](0028-profile-erasure-and-retention.md) を参照。

## コンテキスト

[ADR 0008](0008-global-expansion-readiness.md)(通貨・タイムゾーン・データレジデンシー)、[ADR 0009](0009-scheduling-and-i18n-readiness.md)(スケジュール・多言語)に続き、本人確認(KYC)・マネーロンダリング対策(AML)・GDPR「削除権」と台帳の不変性の両立・国別フィーチャーフラグ・利用規約同意履歴・氏名住所フォーマット・CDN戦略についての実務知見を共有してもらった。

**前提の確認**: 「`core-shared-sdk`」という名称は複数リポジトリ構成を想定しているが、このリポジトリは[ADR 0001](0001-initial-architecture.md)でモノレポを選択しており、共通基盤は`pkg/`が担う。該当する提案は`pkg/`に読み替える。また、KYC/AML審査、同意履歴テーブル、CloudFront/CDN配信は現時点で一切実装されていない。

## 決定事項(将来、該当する機能を作る時点で適用する)

- **KYC/AMLはアダプター構造にする**: ユーザーに`country_code`(ISO 3166-1 alpha-2)と`kyc_status`(未確認/審査中/承認済/凍結)の枠を持たせ、審査ロジック自体は自前で作らず、国コードに応じて外部プロバイダ(Stripe Identity等)を切り替えられる構造にする。
- **GDPR「削除権」と台帳の不変性の両立**: [ADR 0019](0019-user-profile-service-boundary.md)で決めた「台帳はPIIを持たずUUIDのみ」の分離を前提に、ユーザーごとの暗号化キー(KMS等)を管理し、削除要求時は`user-service`側のデータとキーを破棄することで、台帳の金額記録自体は残したまま「誰の取引か復元できない」匿名化を実現する。
- **フィーチャーフラグの判定軸に`country_code`を含める**: [ADR 0004](0004-ledger-service-database.md)で用意した`AppConfigStack`の土台に、実際にフラグを追加する際は`user_id`だけでなく`country_code`/`app_version`も判定コンテキストに含める設計にする。ソースコードに国別分岐をベタ書きしない。
- **利用規約の同意履歴は`is_agreed: boolean`1つにしない**: `user_consents`テーブル(`user_id`, `country_code`, `document_type`, `document_version`, `agreed_at`, `ip_address`)を用意する。
- **氏名・住所は日本専用フォーマットにしない**: `last_name`/`first_name`/フリガナ必須、都道府県固定ではなく、`full_name`(自由入力)+ISO準拠の汎用住所フォーマット(`country_code`, `postal_code`, `region`, `city`, `address_line1/2`)にする。
- **営業日・祝日判定は国コードベースの共通関数にする**: 「日本の土日祝日」をハードコードしない。国コードごとの祝日マスタを引く関数を`pkg/`に用意する。
- **CDN/エッジ戦略**: フロントエンドの静的アセットはCloudFront経由で配信し、1画面の表示に必要なデータは(BFFが)1回のリクエストでまとめて返す(ADR 0007の`admin-bff`の集約方針と同じ考え方)。

## 影響

- 今回のPRでコードの変更はない(ADRのみ)。
- `user-service`の`users`テーブル([ADR 0019](0019-user-profile-service-boundary.md)で`ledger-service`から分離済み)に将来カラムを追加する際は、`country_code`/`preferred_locale`/`kyc_status`の枠を先に確保しておく(ただし実装は要件が出てから)。
- `user_consents`テーブル、KYCアダプター、CloudFront配信、国別祝日マスタは、いずれも対応する機能(規約同意フロー・本人確認・フロントエンド配信・営業日バッチ)を実装するタイミングで着手する。
