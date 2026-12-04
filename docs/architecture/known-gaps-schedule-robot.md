# スケジュール・ロボット連携の既知のギャップ(提案段階)

[docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)のドメインは、関連ADR(0036〜0047)がすべて「提案」ステータスで未実装。実装前に確定すべき未決事項をここに記録する。
解消したら、この一覧から消す。

- **ロボットのリアルタイム状態の保存先が未確定**: AWS IoT Core Device Shadowを第一候補とするが、3,000台規模での実コストが未検証([ADR 0039](../adr/0039-robot-two-layer-state-management.md))。
- **ロボット映像の配信方式が未確定**: WebRTCを第一候補とするが、具体的なシグナリング方式(Kinesis Video Streams等)は未比較([ADR 0041](../adr/0041-robot-live-video-viewing.md))。
- **将来の拡張候補・異常時のみの短時間映像録画**: 初期リリースはライブ視聴のみで、録画・アーカイブ保存は対象外。必要になった時点で別ADRとして検討する([ADR 0041](../adr/0041-robot-live-video-viewing.md))。
- **将来の拡張候補・ロボット予約のキャパシティ超過時の空き枠サジェスト**: 初期リリースは「予約不可」の通知のみ。直近の空き時間帯を自動提案する機能は対象外([ADR 0038](../adr/0038-robot-pooling-and-failover.md))。
- **将来の拡張候補・外部会議システム(Zoom・Google Meet等)とのAPI連携**: MTG機能自体が個人向け本線変更に伴い対象外になった([docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md#初期スコープの絞り込み))。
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

- **Stepの可逆性属性(`reversible`/`irreversible`)の具体的なスキーマが未確定**: フィールド名・デフォルト値・判定基準は実装PRで決める([ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md))。
- **代替機割り当て前の「物理的停止の確認」操作が未確定**: テナント管理者が現場確認を記録する具体的なUI・権限は未決([ADR 0038](../adr/0038-robot-pooling-and-failover.md)・[ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md))。
- **故障種別ごとの安全な飛行対応が未検証(承認保留)**: 「背面着地」を既定動作とする根拠(利用者の発言)は誤解釈と判明し撤回した。姿勢制御系・電力系・通信系・センサー異常それぞれに対する安全な対応(降下・ホバリング・着陸等)は個別の検証が必要で未決([ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md))。
- **利用者自身の背中・肩への装着・携帯方式が未検討**: 停止・固定された状態での運搬方法として、背面パネルの意匠との両立方法を含めて未検討([docs/prd/schedule-robot-fleet-concept-art.md](../prd/schedule-robot-fleet-concept-art.md))。
- **独立した飛行制御層とLinux側(Routine実行)の具体的な境界・ハードウェア構成が未確定**: 継続信号の送信元・ハードウェアウォッチドッグの監視対象の実装は未決。[ADR 0064案](../adr/0064-drone-flight-control-boundary.md)で論理境界を提案し、[段階的検証計画](../design/drone-flight-safety-validation.md)で評価する。飛行安全承認は保留。
- **飛行状態(離陸中・飛行中・ホバリング中・着陸中・着陸済み)の状態遷移モデルが未定義**: Job/Routineの実行状態とは別に管理する方針のみ決定、[ADR 0060案](../adr/0060-drone-state-authority.md)で状態軸・観測契約を提案中。具体的な飛行安全の遷移条件は未検証([ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md))。
- **[ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)に残る地上走行型前提の記述(前進・後退・旋回・即時停止等)が未改訂**: 飛行制御層との責務分離に合わせた書き替えが必要([ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md))。
- **ハードウェアの実現可能性(機体サイズ・重量・飛行時間・静音性・プロペラ接触防止・室内位置認識・充電方式・搭載コンピューターの消費電力)が未検証**: 数値・具体方式は未決定、実機検証の具体的な合格基準・家庭内利用への移行条件は未確定。[機体・ハードウェア評価案](../design/drone-hardware-evaluation.md)で比較対象を整理した。[受け入れ条件案](../prd/schedule-robot-fleet-acceptance.md)で検証段階を区別する。
- **スマホ-ドローン間のクラウドAPI経由・直接接続の具体設計が未確定(MUST)**: [ADR 0031](../adr/0031-edge-auth-and-internal-service-auth.md)・[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)・[ADR 0046](../adr/0046-robot-device-credential-lifecycle.md)・[ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)・[ADR 0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md)の関連設計を整合させる必要がある。ADR 0042は方針改訂済み。[受け入れ条件案](../prd/schedule-robot-fleet-acceptance.md)に両経路を記載済み。BLE/Wi-Fiの役割分担、共通Command Gateway/Executorの設計、経路をまたいだ重複命令防止、オフライン時の認可・失効方式が未決。技術的な制約・実現可能性は[通信方式の技術調査](../design/drone-phone-comms-survey.md)を参照(実機検証は未実施)。
- **監査ログの改ざん耐性が未確定**: PRDのSC-03は「改ざん不能な形で追跡できる」ことを要求するが、[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)は構造化ログの記録までしか決めていない。追記専用の保存先・ハッシュチェーン等の改ざん検知方法は未決。
- **NTP時刻同期の失敗・巻き戻り時の実機の動作が未確定**: [ADR 0039](../adr/0039-robot-two-layer-state-management.md)はNTP同期のみを決めており、同期失敗時・時刻が巻き戻った場合のJob実行(特に`expires_at`判定)への影響は未検討。
- **Hot→Cold移行で終了済みデータ1件ごとにEventBridge Schedulerを登録する方式の費用対効果が未検証**: [ADR 0036](../adr/0036-event-driven-schedule-and-robot-control.md)・[ADR 0040](../adr/0040-schedule-data-lifecycle.md)の前提。件数が増えた場合にバッチ移行への切り替えが必要かは未検証。
- **PRD・ADR・Protobuf・GraphQL間の整合性を保証する仕組みがない**: PR #19レビューで、GraphQLの`Schedule.job`に対応するProtobuf RPCの欠落、`ownerUserSub`省略時の意味の相違など複数の不整合が見つかり、本コミットで修正した。個別の不整合よりも、こうした食い違いを機械的に検知する仕組み自体がないことが本質的な課題。`check_docs.py`に契約間の対応チェックを追加するかは未検討。
- **Routineのバージョニング・スナップショット方式の具体的な実装が未確定**: 実行単位へのコピー方法(全量コピーか差分か)、Routineのテーブル設計は未決([ADR 0057](../adr/0057-work-plan-template-entity.md)改訂版)。
- **proto/GraphQLスキーマが、改訂済みのADR 0042・0047・0050・0052・0054・0055・0057(個人・家庭向け・飛行型・複数経路対応)にまだ追従していない**: `schedulerobot.proto`・`schedulerobot.graphql`は企業向け旧版(Schedule/Job中心、バックエンドCAS判定、Planエンティティ、クラウド単一経路)のまま。両ファイルの先頭にSTALE DRAFTの注記を追加済み。Routine/Trigger/Condition/Action/行動定義の同期状態/複数経路対応への書き替えが必要。
- **`schedulerobot.proto`にenum値名の衝突がある(未修正)**: `ScheduleStatus`と`JobStatus`の両方に`RUNNING`/`COMPLETED`/`FAILED`/`CANCELED`を定義しており、protoの仕様上(enum値はファイル内でユニークである必要がある)コンパイルできない。スキーマ全体を書き替える際に解消する。`check_docs.py`はテキストベースの解析のみでprotocを実行しないため、CIはこの問題を検知しない。
- **場所マスタ(Location)の将来の階層拡張が未確定**: 複数フロア・複数拠点が必要になった場合の拡張方法は未検証([ADR 0058](../adr/0058-site-floor-location-master-data.md)改訂版)。
- **`robot:maintain`・`robot:replace`permissionに対応するGraphQL操作がまだ未定義**: 保守担当者による`MAINTENANCE`→`AVAILABLE`復帰や、業務管理者による代替機確定([ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md)の物理停止確認を含む)のAPIは、本コミットではスキーマに追加していない([ADR 0059](../adr/0059-schedule-robot-permission-model.md))。
- **テナントごとのロール編集UIの要否が未確定**: [ADR 0011](../adr/0011-authorization-permission-based.md)のPBAC的なCasbinポリシーをそのまま使うか、管理画面での編集を提供するかは未決([ADR 0059](../adr/0059-schedule-robot-permission-model.md))。
- **本線変更(個人・家庭向け、2026-12-04)に伴う未着手事項**: 既存ADR(0036〜0059)のうち「要見直し」と分類したもの([関連ADR](../prd/schedule-robot-fleet-related-adrs.md)の整理表)は、まだADR本文を更新していない。Scheduleのトリガー種別拡張(時間指定以外への対応)が最も影響が大きい。
- **同一家庭内の複数台ロボット間の連携方式が未確定**: 具体的な通信方式([ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)のノード間IPCの延長か、クラウド経由か)は未検討。

- **実行契約・状態管理の反証が未実施**: [ADR 0060案](../adr/0060-drone-state-authority.md)・[ADR 0061案](../adr/0061-drone-execution-contract.md)をレビューし、[模擬実機検証計画](drone-execution-verification.md)を後続PRで実装・実行する。旧ADRの整合化・APIの更新は別作業。実機飛行安全の承認保留は解除しない。

[既知のギャップに戻る](known-gaps.md)
