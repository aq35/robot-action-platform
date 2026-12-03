---
review_by: "2027-03-31"
---

# ADR 0054: フェイルセーフ・デッドマンスイッチの発火条件

## ステータス

提案

## コンテキスト

要件は「通信途絶や異常検知時に、自動でタイヤを緊急停止させる(デッドマンズスイッチ)」こと。一方、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)は既に「クラウドとの一時的な通信断の間も、現場動作(配布済みJobに基づく動作)は継続する」と決めている。この2つの決定は矛盾しない棲み分けが必要で、「クラウドへの接続がない」ことと「ローカルの異常」を区別しなければならない。

## 決定

- [ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)の`nodes/safety-monitor`が、デッドマンスイッチの実行主体になる。`motor-control`以外の全ノード(`cloud-sync`・`scheduler`)から一定間隔のheartbeatを受信し、いずれかが一定時間(具体的な秒数は実装PRで決める)途絶えた場合、`motor-control`に対して直接「緊急停止」コマンドを送る。
- この経路はクラウドへの到達性に依存しない。ローカルのheartbeat監視だけで判定し、インターネットが切断されていても機能する(要件「自律動作・オフライン耐性」を満たす)。
- `motor-control`は、`safety-monitor`を経由しない直接の「即時停止」APIを常に受け付ける(緊急停止ボタン等の物理入力や、クラウドからの[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)の`emergencyStop`命令を受けた`scheduler`からの呼び出しなど、複数の経路から到達できる)。
- **発火条件を明確に区別する**: `safety-monitor`が緊急停止を発火させるのは「ローカルノードの応答なし(クラッシュ・デッドロック等)」であり、「クラウドとの通信断」単体では発火させない。クラウドとの一時的な通信断は[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)が決めた「ローカル優先+事後同期」の対象として扱い、現場動作を継続する。
- 緊急停止状態からの復帰は自動で行わない。ローカルの物理ボタン、またはクラウドからの明示的な解除命令(権限チェックは[ADR 0042](0042-robot-remote-command-authorization-gateway.md)の既存のゲートウェイを通す)を要する。

## 理由と代替案

- **クラウドとの通信が切れたら常に緊急停止する案**: 棄却。[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)が既に「オフライン時も配布済みJobに基づく現場動作を継続する」と決めている。この案を採用すると既存の決定と矛盾する。
- **緊急停止の解除を一定時間後に自動で行う案**: 棄却。安全上、人間の確認なしに自動再始動させるのは許容しない。
- **`safety-monitor`を`scheduler`・`cloud-sync`と同一プロセスにする案**: 棄却。[ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)が決めた「プロセス境界での障害分離」が崩れ、他ノードのクラッシュと一緒に安全装置も機能しなくなるリスクがある。

## 影響

- heartbeatの具体的な間隔・タイムアウト秒数、異常とみなす条件(応答なしの他に、異常なセンサー値等を含めるか)は実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- 緊急停止の解除命令の具体的な認可要件は、[ADR 0042](0042-robot-remote-command-authorization-gateway.md)の既存の認可経路をそのまま使う。新しい認可ロジックは作らない。
