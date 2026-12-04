---
review_by: "2027-03-31"
---

# ADR 0047: Routineの進行判定は実機が担い、Scheduleは時間指定Triggerの一種として扱う

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて全面改訂した。企業向け旧版の内容はGit履歴から確認できる。**
[docs/prd/schedule-robot-fleet-domain-model.md](../prd/schedule-robot-fleet-domain-model.md)で、Schedule(時間枠の予約)を中心に据える設計から、Routine(利用者が作成する一連の行動)を中心に据える設計へ転換した。
旧版は「クラウドが常にステップ進行を一元判定する」企業向け前提だったが、個人・家庭向けでは通信断のたびに機能が制限されると生活用途として使いにくい。[同PRDのクラウドと実機の責務分離](../prd/schedule-robot-fleet-domain-model.md#クラウドと実機の責務分離決定adr-0047に反映済み)の方針に従い、進行判定の主体を実機に移す。

## 決定

- **Routine**は、Trigger・Condition・Actionの組み合わせを持つ、利用者が作成する一連の行動である。**Schedule(時間枠)は、Triggerの中の「時間指定」という一種類**として扱い、特別扱いしない(手動実行・状況検知も対等なTrigger)。
- **クラウドの責務**: Routineの作成・保存・配布、遠隔操作(手動実行命令)の受付・認可、実行履歴(ExecutionHistory)の集約。
- **実機の責務**: Triggerの判定(時間指定はローカル時計+NTP同期、[ADR 0039](0039-robot-two-layer-state-management.md)のまま)、Conditionの判定、Actionの実行、複数Routineが競合した場合の判定。競合時の優先順位は[docs/prd/schedule-robot-fleet-conflict-and-failure.md](../prd/schedule-robot-fleet-conflict-and-failure.md)が決定済み(Safety Control > ロボットの必須動作 > 手動操作 > 自動実行)。初期リリースは同時実行Routineを1つに制限する。
- **行動定義の同期状態**: Routineはクラウドで`保存済み`→実機への配布中は`反映待ち`→配布成功で`反映済み`、配布に失敗すれば`反映失敗`という状態を持つ。削除・無効化も同様に扱う。配布には`routine_id`・`routine_version`を付与し、実機は受信後に受領応答(旧版の`JOB_ACCEPTED`と同じ仕組み)を返す。具体的なスキーマは実装PRで決める。
- **複数経路からの手動実行**は維持する。スマホアプリ(クラウド経由)とロボット本体のタッチパネルUIの両方から実行できる。どちらの経路でも操作者を識別する情報を含める(PIN/QR等、具体的な方式は実装PRで決める)。「ロボットに物理的に触れられること」自体を権限とはみなさない([ADR 0042](0042-robot-remote-command-authorization-gateway.md)の既存方針を維持)。
- **2026-12-04追記(スマホの直接接続MUST化を受けて)**: スマホからの手動実行命令は、クラウドAPI経由・機体への直接接続([ADR 0042](0042-robot-remote-command-authorization-gateway.md)改訂版)の両方から届きうる。同じ操作が両経路から再送された場合に備え、命令には経路に依存しない共通の命令IDを付与し、実機側(共通Command Gateway)で二重実行を防ぐ。経路の切替・遅延・順序逆転時の扱いは実装PRで決める。
- **進行判定は実機のAutonomous Behaviorが行う**。クラウドは実機からの実行結果の報告を受けて履行履歴に記録するのみで、ステップ単位のCompare-And-Swap判定をクラウド側で行わない(旧版の方針から転換)。
- **不可逆なActionの扱い**は[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)の可逆性属性を維持する。オフラインの状態で不可逆なActionを長時間後に実行することを避けるため、実行直前にクラウドへの再接続を試み、再接続できない場合はそのActionを実行せず待機する([docs/prd/schedule-robot-fleet-domain-model.md](../prd/schedule-robot-fleet-domain-model.md)の「Conditionの種類」の待機条件に相当)。
  - **クラウドに接続できることは、実行許可の証明にならない(PR #19レビューで判明)**。通信断の間に利用者がそのRoutineを無効化・削除していた場合、単に接続できるだけでは古い許可のまま実行してしまう。接続できた場合は、実行直前に現在のRoutineのバージョン・無効化状態を確認し、変更されていれば実行しない。
  - **初期リリースでは不可逆なActionを提供しない**(下記[ADR 0050](0050-job-steps-and-behavior-policies.md)が決める初期Action種別の通り)。そのため、この仕組み自体の実装は初期リリースでは不要であり、次段階で不可逆なActionを追加する際に着手する。

## 理由と代替案

- **クラウドが常にステップ進行を一元判定する案(本ADRの初版の前提)**: 棄却。個人・家庭向けでは、通信断のたびに生活動作が制限されるのは利用体験として許容できない。実機が自律的に行動を継続できることを優先する。
- **物理的にロボットに触れられることを、進行操作の権限とみなす案**: 棄却(旧版からの継続判断)。監査証跡に実行者を含める要件を満たせない。スマホ経路と同じ強度の操作者識別を求める。
- **ステップ進行の整合性をCASで一元管理し続ける案**: 棄却。クラウドが正本でなくなった以上、CASという仕組み自体の前提(1つの正本に対する排他制御)が成立しない。実機が自身のRoutineの進行を直接管理する。

## 影響

- [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)・[schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)は、本ADRの旧版(Schedule/Job中心、バックエンドCAS判定)を前提に書かれており、個人向けのRoutine/Trigger/Condition/Action/行動定義の同期状態に合わせた書き替えが必要。**本ADRはスキーマの書き替えをまだ行っていない**(別作業とする)。
- タッチパネルUIの操作者識別方式(PIN/QR/その他)は実装PRで比較する。
- 行動定義の同期状態の具体的なスキーマ、配布の受領応答のタイムアウト秒数は実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- [ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)は、本ADRの転換(実機主体の進行判定)に合わせて改訂する。
