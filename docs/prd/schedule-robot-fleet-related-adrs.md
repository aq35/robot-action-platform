# スケジュール・ロボット連携の関連ADR

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)の各要件が参照する、ドメイン共通のADR・スキーマ草案の一覧。各要件行に個別に紐づくADRは、PRD本文の受け入れ条件内のリンクを参照する。

- イベント駆動制御(時間・実機トリガー): [ADR 0036](../adr/0036-event-driven-schedule-and-robot-control.md)
- 業務アラートとシステムエラーの分離: [ADR 0043](../adr/0043-business-alert-and-system-error-separation.md)
- テスト容易性(時間・AWS・実機I/Oの抽象化): [ADR 0044](../adr/0044-testability-clock-and-io-ports.md)
- スキーマ草案(Schedule・Job・Step・BehaviorPolicy): [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)(バックエンド内部契約)・[schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)(スマホ・管理画面向け草案)([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)に基づく草案。関連ADRが「提案」段階のため未確定)
- ロボットエッジ(Rust/ラズパイ)の内部設計: [ADR 0051](../adr/0051-robot-edge-scope-and-repo-placement.md)(置き場所・スコープ境界)、[ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)(Cargo workspace・ノード分割)、[ADR 0053](../adr/0053-robot-edge-shared-types-from-proto.md)(型定義の単一ソース化)、[ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md)(フェイルセーフ)、[ADR 0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md)(オフライン永続化)
- クラウドの正本・実機の物理的実行状態の分離: [ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md)
- 業務シナリオ(仮)から見つかった不足への対応: [ADR 0057](../adr/0057-work-plan-template-entity.md)(作業計画・テンプレート)、[ADR 0058](../adr/0058-site-floor-location-master-data.md)(拠点マスタ)、[ADR 0059](../adr/0059-schedule-robot-permission-model.md)(permissionベースの権限モデル)。業務シナリオ自体は[docs/prd/schedule-robot-fleet-scenarios.md](schedule-robot-fleet-scenarios.md)

[PRDに戻る](schedule-robot-fleet.md)
