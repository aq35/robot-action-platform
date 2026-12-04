---
review_by: "2027-03-31"
---

# ADR 0058: 拠点(Site/Floor/Location)マスタデータを新設する

## ステータス

提案

## コンテキスト

[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の業務シナリオで、「誰が拠点・フロア・配送先を登録するか」が設計から欠落していることが分かった。
現状、[ADR 0050](0050-job-steps-and-behavior-policies.md)の`Step`は`destination_id`・`facility_id`を「不透明な識別子」として持つが、これらの値がどこで登録され、どう参照されるかを決めていない。

## 決定

- テナントに属する拠点マスタを、**Site(拠点)→Floor(フロア)→Location(具体的な場所、配送先・設備の設置場所)**の3階層で新設する。
  - `site_id`・`floor_id`・`location_id`はいずれも不透明なID([ADR 0025](0025-opaque-identifiers.md))とし、テナント境界([ADR 0037](0037-multi-tenant-boundary.md))の対象にする。
  - Locationは種別(配送先/設備)を持ち、設備種別の場合は[ADR 0050](0050-job-steps-and-behavior-policies.md)の`facility_action_code`が想定する操作(開閉等)の対象になる。
- 登録・更新は、新しいpermission(`site:manage`、[ADR 0059](0059-schedule-robot-permission-model.md)で定める)で保護する。[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)のシナリオでは、テナント管理者がこれを担う想定。
- [ADR 0057](0057-work-plan-template-entity.md)改訂版の通り、Routineの各Action(旧称Step)は、`destination_id`・`facility_id`としてこのLocationマスタの`location_id`を参照する。クラウドは、参照先のLocationがテナント境界内に存在することを検証する。

## 理由と代替案

- **拠点マスタを持たず、`destination_id`・`facility_id`を利用者が自由入力する案(現状)**: 棄却。テナント境界を越えた値の指定を防げず(IDOR)、拠点情報(名称・位置)をRoutine・実行単位ごとに個別に持つと、名称変更時の整合性が取れない。
- **Site/Floor/Locationを1つのフラットなテーブルにまとめる案**: 棄却。フロアごとの権限分離(将来、フロア単位でのアクセス制限が必要になった場合)や、建物内の階層的な検索(あるフロアの全Location)を想定すると、階層構造を持たせる方が拡張性が高い。

## 影響

- `proto/schedulerobot/v1/schedulerobot.proto`・`schedulerobot.graphql`にSite/Floor/LocationのCRUD RPC/Query/Mutationを追加する(別コミットで反映)。
- テーブル設計の具体的なカラム・インデックスは実装PRで決める。
- [PRD](../prd/schedule-robot-fleet.md)に拠点マスタに関する要件行を追加する。
- 設備(Location)の実際の連携方式(BLE/クラウド経由API等)は[ADR 0050](0050-job-steps-and-behavior-policies.md)が既に実機・設備側の実装詳細として対象外にしている。本ADRはLocationの登録・参照方法のみを決める。
