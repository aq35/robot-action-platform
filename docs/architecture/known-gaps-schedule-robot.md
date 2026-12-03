# スケジュール・ロボット連携の既知のギャップ(提案段階)

[docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)のドメインは、関連ADR(0036〜0047)がすべて「提案」ステータスで未実装。実装前に確定すべき未決事項をここに記録する。
解消したら、この一覧から消す。

- **ロボットのリアルタイム状態の保存先が未確定**: AWS IoT Core Device Shadowを第一候補とするが、3,000台規模での実コストが未検証([ADR 0039](../adr/0039-robot-two-layer-state-management.md))。
- **ロボット映像の配信方式が未確定**: WebRTCを第一候補とするが、具体的なシグナリング方式(Kinesis Video Streams等)は未比較([ADR 0041](../adr/0041-robot-live-video-viewing.md))。
- **将来の拡張候補・異常時のみの短時間映像録画**: 初期リリースはライブ視聴のみで、録画・アーカイブ保存は対象外。必要になった時点で別ADRとして検討する([ADR 0041](../adr/0041-robot-live-video-viewing.md))。
- **将来の拡張候補・ロボット予約のキャパシティ超過時の空き枠サジェスト**: 初期リリースは「予約不可」の通知のみ。直近の空き時間帯を自動提案する機能は対象外([ADR 0038](../adr/0038-robot-pooling-and-failover.md))。
- **将来の拡張候補・外部会議システム(Zoom・Google Meet等)とのAPI連携**: 初期リリースはユーザーが発行済みのURL文字列を保持・共有するのみ([docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md#初期スコープ外))。
- **タッチパネルUIの操作者識別方式が未確定**: PIN・QRコードなど具体的な方式は未比較([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
- **一時的な通信瞬断と確定的な故障・切断(LWT)を区別する閾値が未確定**: 両者の判定基準の境目は未決([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
- **Jobの事前配布タイミング・ACKタイムアウト秒数が未確定**: 開始何分前に事前配布するか、ACK待ちの具体的な秒数は未決([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
- **Jobのステップ種別一覧・振る舞いポリシーのスキーマが草案段階**: [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)に草案を置いたが、関連ADR(0047・0050)が「提案」ステータスのままのため未確定([ADR 0050](../adr/0050-job-steps-and-behavior-policies.md))。
- **OTA配信のレート・しきい値、実機の自動ロールバック方式が未確定**: AWS IoT Jobsのロールアウト・abort設定の具体値、実機側のA/Bパーティション等の実装方式は未決([ADR 0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md))。
- **顔状態の同期を含めたIoT Coreコスト見積もりが未確定**: [ADR 0039](../adr/0039-robot-two-layer-state-management.md)のコスト未検証に、顔状態(表情・視線)の更新頻度が追加される([ADR 0049](../adr/0049-robot-face-asset-prefetch-and-state-sync.md))。
- **スマホ・管理画面向けGraphQLスキーマをどのサービス/BFFがホストするかが未確定**: [schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)の草案は置いたが、既存の`admin-bff`を拡張するか新規BFFを作るかは、本ドメインのサービス配置自体が未決のため決まっていない([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
- **将来の拡張候補・ロボット間の直接通信(Zenoh等)**: 現状はノード間(intra-robot)のUnixソケットIPCのみを決めており、複数台ロボット間の直接連携は未検討。実際に複数台導入の実需が出た時点で別ADRとして検討する([ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md))。
- **エッジ側のheartbeat間隔・緊急停止のタイムアウト秒数が未確定**: デッドマンスイッチの具体的な発火条件(何秒応答がなければ停止するか)は未決([ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md))。
- **エッジ側のローカル永続化(SQLite)の具体的なスキーマ・容量管理が未確定**: テーブル設計・ファイルサイズ上限・ローテーション方式は未決([ADR 0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md))。
- **MQTTペイロードのシリアライズ形式(Protobufバイナリ or JSON)が未確定**: IoT Core Device Shadow経由(JSON前提)と、Job配布・ACK等の直接トピックとで形式の書き分けが必要になりそうだが未決([ADR 0053](../adr/0053-robot-edge-shared-types-from-proto.md))。

[既知のギャップに戻る](known-gaps.md)
