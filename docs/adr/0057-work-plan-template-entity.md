---
review_by: "2027-03-31"
---

# ADR 0057: Plan(作業計画)はRoutineに統合し、独立したエンティティにしない

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて全面改訂した。企業向け旧版が決めた独立のPlanエンティティは廃止する。**
旧版の本ADRは、企業向けの業務シナリオで「誰がJobの元になる作業内容(Step列)を作るか」が設計から欠落していたことを受け、Scheduleとは別の再利用可能なPlan(作業計画)エンティティを新設していた。
個人・家庭向けへの転換で、[docs/prd/schedule-robot-fleet-domain-model.md](../prd/schedule-robot-fleet-domain-model.md)がRoutine(利用者が作成する一連の行動)を中心概念として定義した。RoutineはTrigger・Condition・Actionの組み合わせを持ち、旧版のPlanが持っていたAction列(旧称Step列)をそのまま含んでいる。PlanとRoutineを両方残すと、同じ責務(「何をさせるか」)を持つエンティティが2つ存在してしまう。

## 決定

- **Planという独立したエンティティは作らない。RoutineがAction列・常駐の振る舞いを直接持つ**。旧版のPlanの責務は、Routineに統合する。
- Routineの作成・更新・一覧取得は、[ADR 0059](0059-schedule-robot-permission-model.md)が定めるpermissionベースの権限で保護する(旧版の`plan:write`・`plan:read`は`routine:write`・`routine:read`等に読み替える、具体的な命名は実装PRで決める)。
- **同じAction列を複数のRoutineで共有する(旧版のテンプレート再利用)需要は、初期スコープでは想定しない**。個人・家庭向けでは、1つのRoutineは1つの完結した行動である。複数のTrigger(例: 平日は7時、休日は9時)で同じ行動を使い分けたい場合は、Routineを複製して別々のTriggerを設定する運用を想定する。将来、同じAction列を複数のRoutineで共有したい需要が実際に出た時点で、テンプレート機能として再検討する。
- **スナップショットのタイミングを明確にする(PR #19レビューで判明した曖昧さの解消)**: 「スナップショット」は2つの異なる時点を指しうるため、区別する。
  - **Routineの配布(クラウド→実機の同期)時点**: 実機は、クラウドから配布されたRoutine定義をローカルにキャッシュする([ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md))。これは「行動定義の同期状態」(保存済み/反映待ち/反映済み/反映失敗、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md))が指す同期である。
  - **実行単位(旧称Job)の生成時点**: Triggerが成立するたびに、実機はその時点でローカルにキャッシュしているRoutine定義から実行単位を生成する(クラウドへの再問い合わせは行わない)。配布後にクラウド側でRoutineが更新されても、実機への再配布が完了するまでは、実機は古いキャッシュのまま実行単位を生成し続ける。これにより、更新の反映タイミングは「行動定義の同期状態」で利用者に示される通りになる。

## 理由と代替案

- **Planを独立したエンティティとして維持する案(本ADRの初版の決定)**: 棄却。RoutineとPlanが同じ責務(Action列の保持)を持ち、どちらが正本か分かりにくくなる。PR #19レビューの「未承認の設計を温存するために新しい設計を複雑にする必要はない」という指摘にも従う。
- **Routineをテンプレートとインスタンスに分ける案(テンプレートRoutine+そこから生成する実行用Routine)**: 棄却。初期スコープでは1つのRoutineが1つの完結した行動で十分であり、テンプレート/インスタンスの2階層を導入する複雑さに見合う需要がまだない。

## 影響

- `proto/schedulerobot/v1/schedulerobot.proto`・`schedulerobot.graphql`の`Plan`関連のメッセージ・RPC・`Schedule.plan_id`は、本ADRの改訂に合わせて`Routine`に統合する書き替えが必要(別作業とする)。
- [PRD](../prd/schedule-robot-fleet.md)・[ドメインモデル案](../prd/schedule-robot-fleet-domain-model.md)は既にRoutine中心の記述になっている。
- Routineのテーブル設計・バージョニングの具体的な方式は実装PRで決める。
