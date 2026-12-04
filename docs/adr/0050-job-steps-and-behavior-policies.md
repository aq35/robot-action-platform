---
review_by: "2027-03-31"
---

# ADR 0050: RoutineはActionの配列と、自律的な振る舞いの2層で構成する

## ステータス

提案

## コンテキスト

**2026-12-04、個人・家庭向けへの方針転換に合わせて改訂した。StepをAction、JobをRoutineの実行単位に読み替える。**
[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)はRoutineの実行単位(旧称Job)を「実機が実行するステップ(Action)の配列」と定義したが、Actionの内部構造(移動・設備連携・確認待ちなどの種別)と、「人を検知したら手を振る」のような移動中いつでも発生しうる反射的な振る舞いの扱いを決めていない。
[docs/prd/schedule-robot-fleet-domain-model.md](../prd/schedule-robot-fleet-domain-model.md)は、利用者が作成するRoutineと、ロボット自身の判断で行う**Autonomous Behavior**を別の層として分離した。PR #19レビューで、このAutonomous Behaviorと、本ADRが元々扱っていた「Routineに付属する常駐の振る舞い(BehaviorPolicy)」が混同されていると指摘された。本ADRは両者の適用範囲の違いを明確にし、Routineの実行単位の構造を具体化する。

## 決定

- Routineの実行単位(旧称Job)が持つAction(旧称Step)は、業務上の作業単位(例: 目的地への移動、設備との連携、確認待ち)を表す種別を持つ。クラウドは「目的地」「対象設備のID」のような高レベルな意図だけを渡し、経路生成・障害物回避・モーター制御などの実行方法はロボット実機(Physical AI)に委ねる。
- **初期リリースのAction種別を決定する**(PR #19レビュー案を採用): `NAVIGATE`(指定場所への移動)・`SPEAK`(指定した文章の発話)・`WAIT`(一定時間待機)を初期リリースの対象にする。`SHOW_EXPRESSION`(表情変更)・`WAIT_CONFIRMATION`(利用者による進行確認)は検討中、`INTERACT_FACILITY`(外部設備の操作)・`BRANCH`(条件分岐)は初期リリースの対象外とする。
  - **初期リリースのAction種別はいずれも可逆**であり、[ADR 0056](0056-cloud-authority-vs-physical-execution-state.md)の`irreversible`属性・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の実行直前再接続の仕組みは、初期リリースでは実装不要になる。`INTERACT_FACILITY`のような不可逆なActionを次段階で追加する際に着手する。
- 設備連携(ドアの開閉等、`INTERACT_FACILITY`)は、クラウドがその場所固有の連携方式(ローカルBLE、ローカルWi-Fi、クラウド経由のビル管理API連携など)を指定せず、「対象設備IDに対して特定の操作を行う」という抽象化されたActionとして渡す。連携方式の実装は実機・設備側に委ね、将来方式が変わってもRoutineの構造自体は変えずに済むようにする。
- **BehaviorPolicy(常駐の振る舞い)はRoutineに付属し、そのRoutineの実行中のみ有効**(例: 「朝のおはよう」Routine実行中に人を検知したら手を振る)。Actionの配列(順次実行)とは別に、Routineの実行単位に宣言的に持たせる。
  - BehaviorPolicyの発火判定(トリガーの検知、反応の実行)は、クラウドへの問い合わせを行わず、ロボット実機(Physical AI)がローカルで完結させる。
  - 同一トリガーへの連続発火を抑制する仕組み(冷却時間など)は実機側のローカルな状態として持ち、クラウドと同期する必要はない。
- **Autonomous BehaviorはRoutineに付属せず、Routineの有無に関わらず常時有効**(PR #19レビューで修正)。通常の充電判断・障害物回避・複数Routineの競合判定がこれに当たる。利用者がすべてのRoutineを削除してもAutonomous Behaviorは機能し続ける。BehaviorPolicyとは別の層であり、Routineのデータ構造(実行単位)には含めない。

## 理由と代替案

- **「人を検知したら手を振る」のような反射行動を、都度クラウドへ問い合わせて判定する案**: 棄却。クラウドとの往復遅延により反応が数秒遅れ、不自然な動きになる。
- **設備連携の方式(BLE直結かクラウド経由か)をRoutineの構造に含める案**: 棄却。施設ごとに連携方式が異なり、将来変わる可能性がある。
- **常駐の振る舞いとActionを区別せず、同じ配列の中に混在させる案**: 棄却。Actionは順次実行される作業単位、常駐の振る舞いは実行中を通して有効な常駐ルールという性質の違いがある。
- **ステップ種別を今すぐ大幅に増やす案**: 棄却(本ADRの初版の方針)。PR #19レビューで「型を増やす前に、利用者がどこまで自由に組み合わせられるべきかを決める」という指摘を受けたが、初期リリースのストーリー(登録→行動を作る→試す→保存→自動実行)から逆算すると、NAVIGATE/SPEAK/WAITの3種で成立することが分かったため、この3種を先に決定する。
- **BehaviorPolicyとAutonomous Behaviorを同じ層として扱う案(本ADRの初版の前提)**: 棄却。充電判断・競合判定のようなロボット固有の必須動作を、個々のRoutineの付属物として扱うと、Routineが存在しない間(全削除時等)にこれらの動作が機能しなくなってしまう。

## 影響

- `SHOW_EXPRESSION`・`WAIT_CONFIRMATION`の採用可否、`INTERACT_FACILITY`・`BRANCH`を次段階でどう追加するかは実装PRで検討する。
- BehaviorPolicyの具体的なフィールド名・型は、proto/GraphQLスキーマ定義のタイミングで確定する。
- 設備連携の実際の方式(BLE/ローカルWi-Fi/クラウド経由API)は、施設・設備ごとに異なりうる実装詳細として、個別の設備連携を追加するタイミングで確認する。
- [既知のギャップ](../architecture/known-gaps-schedule-robot.md)に、BehaviorPolicyのスキーマが未確定である旨を記録する。
