---
review_by: "2027-03-31"
---

# ADR 0057: 作業計画(Plan)を再利用可能なテンプレートとして分離する

## ステータス

提案

## コンテキスト

[docs/prd/schedule-robot-fleet-scenarios.md](../prd/schedule-robot-fleet-scenarios.md)の業務シナリオで、「誰がJobの元になる作業内容(Step列)を作るか」が設計から欠落していることが分かった。
現状の[proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)は、`CreateScheduleRequest`が機種・時間枠しか受け取らず、Stepの内容がどこから来るか決まっていない。また、同じ配送作業を毎日繰り返すような定期利用にも対応できない。

## 決定

- **Plan(作業計画)**を、Scheduleとは別の、テナントに属する再利用可能なエンティティとして新設する。
  - `plan_id`・`tenant_id`・名前・作成者(`created_by_user_sub`)・バージョン・ステップ配列([ADR 0050](0050-job-steps-and-behavior-policies.md)の`Step`)・常駐の振る舞いポリシーを持つ。
  - Planの作成・更新・一覧取得は、新しいpermission(`plan:write`・`plan:read`、[ADR 0011](0011-authorization-permission-based.md)・[ADR 0059](0059-schedule-robot-permission-model.md)で定める)で保護する。
- **ROBOT_CONTROLのScheduleは、Stepを直接持たず`plan_id`を参照する**。`CreateScheduleRequest`は(機種・時間枠に加えて)`plan_id`を必須項目にする。
- **Jobは、配布時点のPlanの内容をスナップショットとしてコピーする**。配布後にPlanを更新しても、既に生成済みのJobの内容は変わらない(PRDの「古いデータは、将来マスタデータが変わっても当時の状況を復元できる」要件と同じ考え方を適用する)。
- MEETINGのScheduleはPlanを参照しない(変更なし、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の既存の決定通り)。

## 理由と代替案

- **Stepを直接`CreateScheduleRequest`に埋め込む案(現状)**: 棄却。毎回の予約でStepをすべて入力する必要があり、定期的な同じ作業の繰り返しに対応できない。また「誰がステップ内容を決めるか」という業務上の責任の所在が宣言的に表現できない。
- **PlanをScheduleのサブリソースにする案(Schedule配下に常に新規作成)**: 棄却。複数のScheduleが同じ作業内容を共有する(定期予約・複数ロボットへの同一配送指示)というシナリオに対応できない。
- **Jobがスナップショットではなく、実行時にPlanを都度参照する案**: 棄却。Plan変更がすでに事前配布済み・実行中のJobに影響してしまい、[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)が定める「クラウドが指示した内容」の一貫性が保てない。

## 影響

- `proto/schedulerobot/v1/schedulerobot.proto`・`schedulerobot.graphql`にPlanのCRUD RPC/Query/Mutationと、`CreateScheduleRequest`への`plan_id`追加を行う(別コミットで反映)。
- Planのテーブル設計・バージョニングの具体的な方式は実装PRで決める。
- [PRD](../prd/schedule-robot-fleet.md)に作業計画に関する要件行を追加する。
