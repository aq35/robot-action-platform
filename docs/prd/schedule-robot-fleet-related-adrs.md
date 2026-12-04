# スケジュール・ロボット連携の関連ADR

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)の各要件が参照する、ドメイン共通のADR・スキーマ草案の一覧。各要件行に個別に紐づくADRは、PRD本文の受け入れ条件内のリンクを参照する。

- イベント駆動制御(時間・実機トリガー): [ADR 0036](../adr/0036-event-driven-schedule-and-robot-control.md)
- 業務アラートとシステムエラーの分離: [ADR 0043](../adr/0043-business-alert-and-system-error-separation.md)
- テスト容易性(時間・AWS・実機I/Oの抽象化): [ADR 0044](../adr/0044-testability-clock-and-io-ports.md)
- スキーマ草案(企業向け旧版のまま、未改訂): [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)(バックエンド内部契約)・[schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)(スマホ・管理画面向け草案)。[ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)・[ADR 0057](../adr/0057-work-plan-template-entity.md)は個人向けのRoutine/Trigger/Condition/Action中心に改訂済みだが、このスキーマはまだ追従していない([既知のギャップ](../architecture/known-gaps-schedule-robot.md))
- ロボットエッジ(Rust/ラズパイ)の内部設計: [ADR 0051](../adr/0051-robot-edge-scope-and-repo-placement.md)(置き場所・スコープ境界)、[ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)(Cargo workspace・ノード分割)、[ADR 0053](../adr/0053-robot-edge-shared-types-from-proto.md)(型定義の単一ソース化)、[ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md)(フェイルセーフ)、[ADR 0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md)(オフライン永続化)
- クラウドの正本・実機の物理的実行状態の分離: [ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md)
- 業務シナリオ(仮)から見つかった不足への対応: [ADR 0057](../adr/0057-work-plan-template-entity.md)(作業計画・テンプレート)、[ADR 0058](../adr/0058-site-floor-location-master-data.md)(拠点マスタ)、[ADR 0059](../adr/0059-schedule-robot-permission-model.md)(permissionベースの権限モデル)。業務シナリオ自体は[docs/prd/schedule-robot-fleet-scenarios.md](schedule-robot-fleet-scenarios.md)

## 既存ADR(0036〜0059)への影響整理(2026-12-04更新)

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)を企業向けフリート管理から個人・家庭向けに書き替えたことを受けた整理。
**ADR 0047・0050・0055・0056(一部)・0057・0058・0059は改訂済み**(本線変更に合わせて改訂、Git履歴に企業向け旧版が残る)。それ以外は分類のみで、ADR本文はまだ更新していない。

| ADR | 分類 | 補足 |
| --- | --- | --- |
| [0036](../adr/0036-event-driven-schedule-and-robot-control.md) イベント駆動制御 | 要見直し | トリガーが「時間」以外(状況検知・手動実行)になる場合の扱いを追加する必要がある |
| [0037](../adr/0037-multi-tenant-boundary.md) マルチテナント境界 | 直接再利用 | 境界の単位を「企業の組織」から「家庭」に読み替える。仕組み自体は変更不要 |
| [0038](../adr/0038-robot-pooling-and-failover.md) ロボットのプール化とフェイルオーバー(RobotPool) | **初期スコープ外** | 企業の複数台運用前提の仕組み。個人向け初期リリースでは1台所有が前提のため不要。複数台所有時の扱いは次段階で再検討 |
| [0039](../adr/0039-robot-two-layer-state-management.md) 2層状態管理 | 直接再利用 | — |
| [0040](../adr/0040-schedule-data-lifecycle.md) データライフサイクル | 要見直し | 個人規模ではHot/Cold分離が時期尚早な可能性がある |
| [0041](../adr/0041-robot-live-video-viewing.md) ライブ視聴 | 直接再利用 | [PRDの初期スコープ](schedule-robot-fleet.md#初期スコープの絞り込み)では「要検討」区分 |
| [0042](../adr/0042-robot-remote-command-authorization-gateway.md) 遠隔命令認可ゲートウェイ | 直接再利用 | — |
| [0043](../adr/0043-business-alert-and-system-error-separation.md) 業務アラート分離 | 直接再利用 | 「テナント管理者への業務アラート」は「家庭の利用者への通知」に読み替える |
| [0044](../adr/0044-testability-clock-and-io-ports.md) テスト容易性 | 直接再利用 | — |
| [0045](../adr/0045-schedule-robot-tenant-offboarding-and-retention.md) テナント退会・保持 | 要見直し | 「テナント解約」ではなく、個人の所有権移転(売却・譲渡)を主眼に書き直す([業務シナリオ](schedule-robot-fleet-scenarios.md)の「ロボット自身のライフサイクル」) |
| [0046](../adr/0046-robot-device-credential-lifecycle.md) デバイス資格情報 | 直接再利用 | — |
| [0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md) Routineの進行判定・Scheduleの再定義 | **改訂済み** | Scheduleは「Trigger(時間指定)の一種」として再定義。ステップ進行判定(CAS)はクラウドの一元判定から実機のAutonomous Behaviorへ移した |
| [0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md) OTA/メンテナンス | 要見直し | 企業の複数台ローリング更新は不要。個人向けに簡略化する |
| [0049](../adr/0049-robot-face-asset-prefetch-and-state-sync.md) 顔アセット・状態同期 | 直接再利用 | — |
| [0050](../adr/0050-job-steps-and-behavior-policies.md) Action・常駐の振る舞い | **改訂済み** | Step→Action、BehaviorPolicy→常駐の振る舞いに読み替え。通常の充電判断・競合判定もAutonomous Behaviorの一種として含めた。Action種別一覧はまだ確定しない方針を維持 |
| [0051](../adr/0051-robot-edge-scope-and-repo-placement.md)〜[0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md) ロボットエッジ(Rust) | 直接再利用 | ドメインの違いに依存しない |
| [0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md) エッジ側のローカル永続化と実行履歴の同期 | **改訂済み** | クラウド側CAS判定を前提とした事後同期(ReconcileSteps)を廃止し、Routineの進行状態はローカルが正本、ExecutionHistoryの同期のみクラウドへ送る方式に変更 |
| [0056](../adr/0056-cloud-authority-vs-physical-execution-state.md) クラウド正本・物理実行状態の分離 | **一部改訂済み** | 「実行状態の正本は実機」という原則を維持しつつ、CAS/ReconcileSteps前提の記述を実機主体の記述に修正した。企業の代替機割り当て(ADR 0038)を前提にした記述は0038改訂時に合わせて見直す |
| [0057](../adr/0057-work-plan-template-entity.md) Plan→Routineへの統合 | **改訂済み** | 独立したPlanエンティティを廃止し、RoutineがAction列を直接持つ構成にした。テンプレート再利用は初期スコープで想定しない |
| [0058](../adr/0058-site-floor-location-master-data.md) 拠点マスタ→場所マスタ | **改訂済み** | 企業の拠点階層(Site/Floor)を廃止し、家庭の場所(Location)単一階層に簡略化した |
| [0059](../adr/0059-schedule-robot-permission-model.md) 権限モデル | **改訂済み** | 例示ロールを「本人/家族/ゲスト」に、permission例を家庭向け(`routine:*`・`location:manage`・`robot:view_status`等)に差し替えた。家庭内のプライバシー要件が固まったら追加のpermissionを検討する |

**Meeting(MTG)**: [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)の`ScheduleType.MEETING`として残っているが、初期のAPI契約から除外することを推奨する(個人向け本線とは無関係なため)。企業向け拡張を検討する際に[既知のギャップ](../architecture/known-gaps-schedule-robot.md)から再検討する。実際のproto変更はまだ行っていない。

[PRDに戻る](schedule-robot-fleet.md)
