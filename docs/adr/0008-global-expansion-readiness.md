# ADR 0008: 複数国展開を見据えた設計指針(将来のための予約)

## ステータス

承認(方針のみ。トリガーが来るまで大規模な実装・移行はしない)

## コンテキスト

複数国展開(グローバル対応)を見据えた台帳システムの実務知見を共有してもらった。核心は「通貨・金額の精度」「タイムゾーン/日次締め」「データレジデンシー」「決済・税制の切り出し」の4点を、後から直しにくい初期設計の段階で仕込んでおくこと。

前提の確認(重要):

- このリポジトリのIaCは **CDK(TypeScript)であり、Terraformではない**。「リージョン単位で複製できるモジュール」という原則は`infra/`(CDK)に読み替える。
- **現状の`ledger-service`の`users`テーブルは、すでに個人情報(email, display_name)を保持している**([ADR 0004](0004-ledger-service-database.md))。ペーストが推奨する「台帳は個人情報を一切持たない(UUIDのみ)」という原則とは、現状は一致していない。

今の開発は日本単一・単一リージョン(`ap-northeast-1`)を前提にしており、複数国展開の具体的な要件はまだない。そのため、ここでは**原則を記録するだけ**にとどめ、実際の移行・実装は要件が発生してから行う。

## 決定事項

### すでに満たしている項目

- **金額は整数の最小単位+通貨コード**: `proto/ledger/v1/ledger.proto`の`PostJournalEntryRequest`はすでに`amount_minor_units: int64`(浮動小数点ではない)+`currency: string`(ISO 4217想定)で設計している([ADR 0006](0006-ledger-core-internal-only-boundary.md))。
- **タイムスタンプはUTC(TIMESTAMPTZ)**: `ledger-service`の`users`/`accounts`/`journal_entries`テーブルはいずれも`TIMESTAMPTZ`で持っている。
- **勘定口座はユーザー×通貨単位**: `accounts`テーブルは`(owner_user_id, currency)`のUNIQUE制約を持つ(詳細は上の表)。

### 今は未対応で、トリガーが来たら対応する項目

| 項目 | 今の状態 | 対応するトリガー |
|---|---|---|
| 勘定口座を「ユーザー×通貨」単位にする | ✓ 対応済み。`accounts`テーブルは`(owner_user_id, currency)`のUNIQUE制約を持つ([ADR 0006](0006-ledger-core-internal-only-boundary.md)) | — |
| `journal_entries`に`business_date`(業務日付)列を持たせる | 未対応。`created_at`(UTC)のみで、タイムゾーンを考慮した業務日付列はまだない | 国・テナントごとのタイムゾーン要件が実際に出た時点で追加する |
| **台帳(`ledger-service`)から個人情報を分離する** | 未対応。仕訳機能(`accounts`/`journal_entries`)を実装したが([ADR 0006](0006-ledger-core-internal-only-boundary.md))、`users`(PII)と同じDB・同じサービスに置いたままにした(意図的な判断) | 複数国でのデータレジデンシー要件が実際に発生した時点で、「個人情報を持つ`account-service`」と「UUIDのみで動く台帳コア」への分離を再検討する |
| インフラ(CDK)をリージョン単位で複製可能にする | `infra/bin/infra.ts`は`ap-northeast-1`想定で変数化していない | 2カ国目のリージョンが実際に必要になった時点で、`env`(account/region)をサービス単位ではなく「セル」単位でパラメータ化する設計に見直す |
| 決済アダプター・税計算の切り出し | 決済・税計算のロジック自体が未実装 | `transaction-service`やペイメント連携を実装するタイミングで、台帳本体にはハードコードしない方針を適用する |

## 影響

- 「口座=ユーザー×通貨」はADR 0006の実装で対応済み。`business_date`列・PII分離・CDKのリージョン複製・決済/税計算の切り出しは引き続き未対応。
- `ledger-service`のPII同居は既知の技術的負債として記録し、分離するかどうかは実際の要件(多国展開・データレジデンシー規制)が出た時点で再判断する。
