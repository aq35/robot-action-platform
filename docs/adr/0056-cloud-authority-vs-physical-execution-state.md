---
review_by: "2027-03-31"
---

# ADR 0056: クラウドの正本・実機の物理的実行・確認済み状態を区別する

## ステータス

提案

## コンテキスト

PR #19の設計レビューで、[ADR 0038](0038-robot-pooling-and-failover.md)・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0054](0054-robot-edge-failsafe-and-deadman-switch.md)・[ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)に共通する欠落が指摘された。これらのADRは個別には合理的だが、組み合わせると次の3つを暗黙に同一視してしまっている。

1. **クラウドが指示した内容(要求状態)**: どのロボットに何を割り当てたか、計画の内容。クラウドの予約台帳が常に正本([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の「責務の整理」)。
2. **実機が物理的に行ったこと(実行状態)**: ロボットの実際の位置・動作・設備操作の結果。これはロボット自身しか確定的に知り得ず、クラウドが通信断の間に「知らない」ことと「起きていない」ことは同義ではない。
3. **クラウドが確認済みの状態(確認状態)**: ExecutionHistoryの同期などを経て、クラウドが実行状態を実際に捕捉できた範囲。

具体的な矛盾の例:
- [ADR 0038](0038-robot-pooling-and-failover.md)は`RUNNING`中の切断検知を即座に`FAILED`(要求状態の一種、業務上の失敗判定)にするが、これは実機が物理的に停止したことを意味しない。この状態で代替機を予約すると、元の個体がまだ物理的に動いている可能性がある。
- 実行済みの不可逆な物理操作(例: 設備操作)を、クラウド側の都合で「なかったこと」にしてしまう可能性がある。**2026-12-04の個人・家庭向けへの方針転換後は、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)の改訂によりステップ進行判定自体がクラウド側CASから実機のAutonomous Behaviorへ移ったため、この矛盾の発生源(クラウド側の無条件上書き)は既に解消している。本ADRの3分類という考え方自体は、実機が正本であることを明示する根拠として個人向けでも引き続き有効。**

## 決定

- Schedule・Job・Stepのいずれについても、上記3つの状態を区別して扱う。
  - **要求状態の正本はクラウド**。これは[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の既存の決定を変えない。
  - **実行状態の正本は実機**。クラウドが「確認できていない」ことを「実行されていない」と解釈してはならない。
  - **確認状態はクラウドと実機の両方が持つ、両者の交差点**。ACK・ReconcileStepsが成立した範囲だけが「確認済み」になる。
- **各Action(旧称Step)に、実行結果の可逆性を示す属性(`reversible`/`irreversible`)を持たせる**(具体的なフィールド名・デフォルト値は実装PRで決める)。
  - `irreversible`なAction(例: 設備操作、受け渡し確認など、やり直しが業務上の実害を生む操作)は、ステップ進行判定自体が実機側にあるため([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)改訂版)、クラウドが実行済みの事実を上書きする状況自体が発生しない。実機が「既に実行済み」と記録した内容は、クラウドへの報告(ExecutionHistory)として一方向に伝わる。
  - 初期リリースで提供するAction種別に`irreversible`なものを含めない場合、この属性自体の実装は不要になる(具体的なAction種別一覧は[ADR 0050](0050-job-steps-and-behavior-policies.md)で検討する)。
- **`FAILED`は要求状態・業務状態であり、物理的な停止の証明ではないことを明記する**。[ADR 0038](0038-robot-pooling-and-failover.md)の代替機割り当ては、`FAILED`遷移だけでは実行しない。テナント管理者が現場で元の個体の物理的な停止を確認した旨を記録する操作(具体的なUI・APIは実装PRで決める)を経てから、代替機の新規スケジュール登録を許可する。
- 本ADRはPRD・既存ADRの構成を変えない。[ADR 0038](0038-robot-pooling-and-failover.md)・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0054](0054-robot-edge-failsafe-and-deadman-switch.md)・[ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)に対し、この3分類を前提にした修正を加える(別途それぞれのADRを更新する)。

## 理由と代替案

- **クラウドを常に無条件の正本とする案(現状の暗黙の前提)**: 棄却。物理的に起きたことはDBのようにロールバックできない。クラウドが「確認できていない」ことと「実機が実行していない」ことを同一視すると、二重実行や、既に行われた物理操作の隠蔽が起こりうる。
- **実機を常に正本とする案**: 棄却。予約・割り当てのようなクラウドが管理すべき業務ルール(二重予約禁止、テナント境界など)まで実機の判断に委ねると、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)が決めた「クラウドが正本」の利点が失われる。
- **すべてのStepを一律`irreversible`扱いにする案**: 棄却。単純な移動(NAVIGATE)まで人間の確認を要求すると運用が成立しない。Step種別ごとの可逆性で切り分ける。

## 影響

- [ADR 0038](0038-robot-pooling-and-failover.md)・[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0054](0054-robot-edge-failsafe-and-deadman-switch.md)・[ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md)を本ADRに合わせて更新する(別コミットで反映)。
- `Step`の可逆性属性の具体的なスキーマは実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- 代替機割り当て前の「物理的停止の確認」操作の具体的なUI・権限は実装PRで決める。
