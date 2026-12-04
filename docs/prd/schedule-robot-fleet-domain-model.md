---
type: prd
status: draft
owner: プロジェクト保守担当
created: "2026-12-04"
review_by: "2027-02-28"
---

# ドメインモデル案(個人・家庭向け)

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)から分離した(本文書の目安行数を超えたため)。

PR #19の再レビューで「Scheduleを中心に据える設計から脱却すべき」という指摘を受けた。時間指定・状況検知・手動実行はいずれも対等な「きっかけ」であり、特定の1種類(時間指定=Schedule)だけを特別扱いする理由がない。
Scheduleは、Triggerの中の「時間指定」という一種類として位置づけ直す。中心的な入れ物はRoutine(利用者が設定する一連の行動)にする。名称は設計案であり、実装時の命名はまだ決めていない。

## 中心となる概念

| 概念 | 責務 | 対応する既存ADR |
| --- | --- | --- |
| Routine | **利用者が作成する**一連の行動。Trigger・Condition・Actionの組み合わせを保持する | [ADR 0057](../adr/0057-work-plan-template-entity.md)のPlanに近いが、PlanはAction列のみを持ち、Trigger・Conditionを持たない。構成の見直しが必要 |
| Trigger | 行動を開始するきっかけ。時間指定(Scheduleはこの一種)・状況検知(帰宅・人検知等)・手動実行のいずれか | [ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)のScheduleは時間指定の一種としてのみ使う。状況検知・手動実行は新しい概念 |
| Condition | 行動を実行してよい条件。意味が曖昧になりやすいため、下表の4種に分けて検討する | **既存ADRに対応するものがない。新しい概念** |
| Action | ロボットにさせること。移動・発話・表情・動作・待機・条件判定・充電・通知・連携などの種別を想定するが、具体的な種別一覧はまだ決めていない | [ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)のStep(`NAVIGATE`/`INTERACT_FACILITY`/`WAIT_CONFIRMATION`)は表現力が不足している。種別を広げる前に、利用者がどこまで自由に組み合わせられるべきかを決める |
| **Autonomous Behavior** | **ロボット固有の、Routineの有無に関わらず常時有効な判断**(通常の充電判断・障害物回避・複数Routineの競合判定)。利用者がすべてのRoutineを削除してもこの層は機能し続ける | 新しい概念。[ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)旧版のBehaviorPolicyとは適用範囲が異なる(BehaviorPolicyはRoutineに付属し、そのRoutine実行中のみ有効) |
| **BehaviorPolicy(常駐の振る舞い)** | **特定のRoutineに付属する**反射行動(例: そのRoutine実行中に人を検知したら手を振る)。そのRoutineの実行中のみ有効 | [ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)。Autonomous Behaviorとは適用範囲が異なる点を区別する(PR #19レビューで修正) |
| **Safety Control** | **利用者のRoutineでは無効化できない**安全制約(緊急停止・異常検知・動作制限)。Routine・Autonomous Behavior・BehaviorPolicyより優先し、通常の実行制御(中断可否の判定)を経由せず即座に発動する**独立した仕組み**(通常の優先順位リストの一項目として扱わない、PR #19レビューで修正)。バッテリー残量が危険域でも、移動自体が危険な場合は充電場所への移動を試みず、独立した飛行安全制御が対応を判断する | [ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md)のデッドマンスイッチ・ハードウェアウォッチドッグがこれに相当。飛行型への適用は同ADRの検証対象とする |
| Job | 個々の実行単位。進行判定(競合判定含む)は実機のAutonomous Behaviorが担う | [ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)の「バックエンドが常時一元判定する」前提とは異なる。Job自体(実行単位という形)は再利用できるが、進行判定ロジックの移動先を見直す必要がある |
| Robot | 実行主体 | [ADR 0038](../adr/0038-robot-pooling-and-failover.md)のまま使えるが、企業向けの「モデル/個体プール化」の前提は見直しが必要 |
| ExecutionHistory | 実行結果の記録 | 既存の監査・履歴の仕組み([ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)等)を再利用する想定 |
| Capability(能力) | ロボットの機種が実行できるAction種別の一覧。利用者が実行不能なActionを含む行動を作成できないようにする | **既存ADRに対応するものがない。新しい概念**。初期は機種1種類のみのため、汎用的な能力管理基盤までは作らない。将来機種が増えた場合の拡張点として概念だけ記録する |

### 各概念の有効期間(決定、PR #19レビューで追加)

| 概念 | 有効期間 |
| --- | --- |
| Safety Control | ロボットの動作中は常時 |
| Autonomous Behavior | Routineの有無に関わらず常時有効 |
| BehaviorPolicy | 付属するRoutineの実行中のみ |
| Routine | 保存された定義として保持する |
| Job | トリガー成立から実行終了まで |
| Action | 個々の動作の実行中のみ |

## Conditionの種類(未決、意味を分けて検討する)

| 種類 | 振る舞い |
| --- | --- |
| 実行条件 | 条件を満たさなければ実行しない |
| 待機条件 | 条件を満たすまで待つ(「寝ていれば静かに待つ」はこれ) |
| 分岐条件 | 条件に応じて別の行動をする |
| 継続条件 | 条件を満たさなくなったら中断する |

状況検知([業務シナリオ](schedule-robot-fleet-scenarios.md)参照、初期スコープでは次段階)と、実行中の条件判定(Condition)は別の概念として区別する。例えば「睡眠状態の検知」をTriggerとして使うかConditionとして使うかで、初期スコープに含めるかどうかが変わるため、明確化が必要。

## 行動定義の同期状態(クラウド↔実機、新しい概念)

クラウドで行動を保存しても、実機への反映は非同期になりうる(通信断等)。利用者が変更内容と実際の動作の不一致に気づけるよう、少なくとも次の状態を区別する。

- 保存済み(クラウドのみ)
- ロボットへの反映待ち
- ロボットへの反映済み
- 反映失敗

削除・無効化も同様に扱う。既存のバージョン管理・ACKの考え方([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)のJob配布ACK)を再利用できるが、企業向けの「Job単位の配布」ではなく「Routine定義そのものの同期」に適用し直す必要がある。

## お試し実行(保存前の試し実行)

[業務シナリオ](schedule-robot-fleet-scenarios.md)の「行動を作成する体験」で追加した、保存前にその場で実行して確認する機能。専用の実行基盤を新設せず、既存のJobに「お試し実行」という実行目的を持たせる程度で対応できる可能性がある。ただし、お試し実行中も[Safety Control](#中心となる概念)と同じ安全制御を適用する。保存済みの行動が実行中の場合にお試し実行を開始できるか、アプリを閉じた場合・通信が切れた場合にどこまで継続するかは未決。

## クラウドと実機の責務分離(決定、[ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)に反映済み)

企業向けの旧設計は、オンライン中のステップ進行判定を常にバックエンドで確定させる「クラウドがロボットを動かす」構成だった。個人向けでは、通信断のたびに機能が制限されると生活用途として使いにくいため、方向性を変える。

| 機能 | 主な実行場所の方針 |
| --- | --- |
| 行動の作成・保存 | クラウド(複数デバイス間の同期元) |
| 行動定義のキャッシュ | 実機 |
| 時間指定トリガーの判定 | 実機(ローカル時計、NTP同期はADR 0039のまま) |
| 人・障害物の検知 | 実機 |
| 表情・発話の実行 | 実機 |
| 行動の競合判定 | 実機 |
| 遠隔操作の受付・認可 | クラウドと実機 |
| 直接接続の受付・認可 | 実機(ADR 0042) |
| 安全対応 | 実機の独立した飛行安全制御(ADR 0054) |
| 実行履歴の集約 | クラウド |

これは「クラウドが行動を設定し、実機が自律的に実行する」構成であり、企業向け旧版が前提にしていた「クラウドが常に判定を一元化する」構成の反対にあたる。**[ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)の改訂に反映済み**。

Routine/Trigger/Condition/Action/Capability/Autonomous Behavior/Safety Controlの概念は、[ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)・[ADR 0057](../adr/0057-work-plan-template-entity.md)に反映済み。proto/GraphQLスキーマはまだ企業向け旧版のままで、未着手([既知のギャップ](../architecture/known-gaps-schedule-robot.md))。

具体的な状態軸・実行単位の設計案は[ADR 0060](../adr/0060-drone-state-authority.md)・[ADR 0061](../adr/0061-drone-execution-contract.md)を参照する。両ADRはレビュー中であり、API契約を確定しない。

[PRDに戻る](schedule-robot-fleet.md)
