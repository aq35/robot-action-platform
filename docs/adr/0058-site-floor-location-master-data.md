---
review_by: "2027-03-31"
---

# ADR 0058: 自宅の場所(Location)マスタデータを新設する

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて簡略化した。企業向け旧版のSite/Floor/Locationの3階層はGit履歴から確認できる。**
[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の業務シナリオで、「誰が場所(部屋)を登録するか」が設計から欠落していることが分かった。
企業向け旧版は、オフィスの拠点・フロア・配送先を表すSite/Floor/Locationの3階層を新設していたが、個人・家庭向けの初期リリースのストーリーは「リビングと寝室を登録する」程度の単純な場所一覧で十分であり、3階層は過剰である。

## 決定

- テナント(家庭)に属する場所マスタを、**Location(場所、例: リビング・寝室・玄関・充電場所)の単一階層**で新設する。Site・Floorという中間階層は作らない。
  - `location_id`は不透明なID([ADR 0025](0025-opaque-identifiers.md))とし、テナント境界([ADR 0037](0037-multi-tenant-boundary.md))の対象にする。
  - Locationは種別(配送先/設備)を持つ。設備種別は次段階(`INTERACT_FACILITY`、[ADR 0050](0050-job-steps-and-behavior-policies.md))まで実質的に使われない。
- 登録・更新は、新しいpermission(`location:manage`、[ADR 0059](0059-schedule-robot-permission-model.md)で定める)で保護する。[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)のシナリオでは、利用者本人がこれを担う想定。
- Routineの各Action(旧称Step)は、`destination_id`・`facility_id`としてこのLocationマスタの`location_id`を参照する。クラウドは、参照先のLocationがテナント境界内に存在することを検証する。
- **将来、複数フロア・複数拠点(企業向け拡張、または広い家)が必要になった場合は、Locationに`floor_id`等の追加属性を持たせる形で拡張する**。3階層をあらかじめ作らず、必要になった時点で拡張する。

## 理由と代替案

- **Site/Floor/Locationの3階層を維持する案(本ADRの初版の決定)**: 棄却。個人・家庭向けの初期リリースでは、フロアごとの権限分離・建物単位の階層検索という需要が想定しにくい。PR #19レビューの「企業向けの3階層が残っている」という指摘にも従う。
- **場所マスタを持たず、`destination_id`・`facility_id`を利用者が自由入力する案**: 棄却(旧版からの継続判断)。テナント境界を越えた値の指定を防げず(IDOR)、場所情報(名称・位置)をRoutine・実行単位ごとに個別に持つと、名称変更時の整合性が取れない。

## 影響

- `proto/schedulerobot/v1/schedulerobot.proto`・`schedulerobot.graphql`にLocationのCRUD RPC/Query/Mutationを追加する(別コミットで反映)。Site/Floorは追加しない。
- テーブル設計の具体的なカラム・インデックスは実装PRで決める。
- [PRD](../prd/schedule-robot-fleet.md)に場所マスタに関する要件行を追加する。
- 設備(Location)の実際の連携方式(BLE/クラウド経由API等)は[ADR 0050](0050-job-steps-and-behavior-policies.md)が既に実機・設備側の実装詳細として対象外にしている。本ADRはLocationの登録・参照方法のみを決める。
