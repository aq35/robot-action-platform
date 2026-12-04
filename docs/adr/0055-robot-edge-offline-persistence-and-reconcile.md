---
review_by: "2027-03-31"
---

# ADR 0055: エッジ側のローカル永続化と実行履歴の同期

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて全面改訂した。クラウド側CAS判定を前提とした旧版の同期方式は廃止する。**
[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の旧版は、クラウドが事前配布したJobを実機が受信・ACKし、一時的な通信断の間だけローカルで進行を記録して復帰後に`ReconcileSteps`でクラウド側のCAS判定と事後同期する、という契約だった。
個人・家庭向けへの転換により、ステップ進行の判定自体が実機のAutonomous Behaviorに移った([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)改訂版)。クラウド側に「正本のCAS状態」が存在しなくなったため、本ADRの同期方式も前提から見直す。
本ADRは、[ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)の`nodes/scheduler`・`nodes/cloud-sync`がローカル永続化・クラウド同期をどう実装するかを決める。要件「自律動作・オフライン耐性」は、通信断だけでなく電源断(再起動)後の復元も含むと考える。

## 決定

- `nodes/scheduler`は、`cloud-sync`が受信したRoutine定義(Action配列・常駐の振る舞い・`routine_version`等、[ADR 0053](0053-robot-edge-shared-types-from-proto.md)の型)をSQLiteファイルに保存する。再起動・電源断後も、直前のRoutine定義・実行進行状態を復元できる。
- **Routineの進行状態はローカルが正本**である([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)改訂版、[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)の「実行状態の正本は実機」の原則通り)。クラウドへCAS判定を求める、クラウドの応答でローカルを上書きする、という旧版の仕組みは廃止する。
- `cloud-sync`は、実機が完了・失敗したActionの実行結果を**ExecutionHistory**としてローカルに追記し、再接続時にまとめてクラウドへ送信する。送信には一意な冪等性キー(例: ロボットID・Routineの`routine_id`・ローカル連番の組)を付与し、クラウド側は同じキーの記録を2回確定させない(送信結果が不明な場合の再送も、このキーで安全に繰り返せる)。
- Routine定義のクラウドからの配布も同じSQLiteに保存し、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の「行動定義の同期状態」(保存済み/反映待ち/反映済み/反映失敗)のうち、実機側が持つ状態(反映済みかどうか)はローカルの受領応答で確定させる。
- [ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)が定める不可逆なActionは、実行直前にクラウドへの再接続を試みる([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)改訂版の方針)。再接続できない場合はそのActionを実行せず、ローカルに「待機中」として記録する。

## 理由と代替案

- **クラウド側CAS判定への事後同期を維持する案(本ADRの初版の前提)**: 棄却。[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の改訂でクラウド側に正本のCAS状態が存在しなくなったため、同期する対象自体がなくなった。
- **インメモリのみで永続化しない案**: 棄却(旧版からの継続判断)。要件の「自律動作・オフライン耐性」には電源断後の再開が含まれる。揮発性メモリだけでは、再起動時に進行状態を復元できない。
- **独自のバイナリ永続化形式を自作する案**: 棄却(旧版からの継続判断)。SQLiteの方が実装・デバッグコストが低く、1台が同時に持つRoutine数は小さいため性能上も十分。
- **実行結果をイベントごとに即時送信する案**: 棄却。通信断が前提の設計のため、即時送信を要求すると要件(オフライン耐性)に反する。バッチでの送信+冪等性キーで十分と判断する。

## 影響

- SQLiteの具体的なスキーマ(テーブル・カラム)・ファイルパス・サイズ上限/ローテーションは実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- ExecutionHistoryの送信タイミング・バッチサイズは実装PRで決める。
- proto/GraphQLスキーマの`ReconcileSteps`・CAS関連のメッセージは、本ADRの改訂に合わせて書き替えが必要(別作業とする)。
