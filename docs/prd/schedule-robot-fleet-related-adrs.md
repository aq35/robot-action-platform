# スケジュール・ロボット連携の関連ADR

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)の各要件が参照する、ドメイン共通のADR・スキーマ草案の一覧。各要件行に個別に紐づくADRは、PRD本文の受け入れ条件内のリンクを参照する。

- イベント駆動制御(時間・実機トリガー): [ADR 0036](../adr/0036-event-driven-schedule-and-robot-control.md)
- 業務アラートとシステムエラーの分離: [ADR 0043](../adr/0043-business-alert-and-system-error-separation.md)
- テスト容易性(時間・AWS・実機I/Oの抽象化): [ADR 0044](../adr/0044-testability-clock-and-io-ports.md)
- スキーマ草案(Schedule・Job・Step・BehaviorPolicy): [proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)(バックエンド内部契約)・[schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)(スマホ・管理画面向け草案)([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)に基づく草案。関連ADRが「提案」段階のため未確定)
- ロボットエッジ(Rust/ラズパイ)の内部設計: [ADR 0051](../adr/0051-robot-edge-scope-and-repo-placement.md)(置き場所・スコープ境界)、[ADR 0052](../adr/0052-robot-edge-cargo-workspace-and-nodes.md)(Cargo workspace・ノード分割)、[ADR 0053](../adr/0053-robot-edge-shared-types-from-proto.md)(型定義の単一ソース化)、[ADR 0054](../adr/0054-robot-edge-failsafe-and-deadman-switch.md)(フェイルセーフ)、[ADR 0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md)(オフライン永続化)
- クラウドの正本・実機の物理的実行状態の分離: [ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md)
- 業務シナリオ(仮)から見つかった不足への対応: [ADR 0057](../adr/0057-work-plan-template-entity.md)(作業計画・テンプレート)、[ADR 0058](../adr/0058-site-floor-location-master-data.md)(拠点マスタ)、[ADR 0059](../adr/0059-schedule-robot-permission-model.md)(permissionベースの権限モデル)。業務シナリオ自体は[docs/prd/schedule-robot-fleet-scenarios.md](schedule-robot-fleet-scenarios.md)

## 既存ADR(0036〜0059)への影響整理(2026-12-04、本線変更時点)

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)を企業向けフリート管理から個人・家庭向けに書き替えたことを受けた整理。**ADR本文はまだ更新していない**。分類だけを先に記録する。

| ADR | 分類 | 補足 |
| --- | --- | --- |
| [0036](../adr/0036-event-driven-schedule-and-robot-control.md) イベント駆動制御 | 要見直し | トリガーが「時間」以外(状況検知・手動実行)になる場合の扱いを追加する必要がある |
| [0037](../adr/0037-multi-tenant-boundary.md) マルチテナント境界 | 直接再利用 | 境界の単位を「企業の組織」から「家庭」に読み替える。仕組み自体は変更不要 |
| [0038](../adr/0038-robot-pooling-and-failover.md) ロボットのプール化とフェイルオーバー | 要見直し | 「モデル/個体プール化」は企業の複数台運用前提。家庭の少数台所有に合わせて簡略化する |
| [0039](../adr/0039-robot-two-layer-state-management.md) 2層状態管理 | 直接再利用 | — |
| [0040](../adr/0040-schedule-data-lifecycle.md) データライフサイクル | 要見直し | 個人規模ではHot/Cold分離が時期尚早な可能性がある |
| [0041](../adr/0041-robot-live-video-viewing.md) ライブ視聴 | 直接再利用 | — |
| [0042](../adr/0042-robot-remote-command-authorization-gateway.md) 遠隔命令認可ゲートウェイ | 直接再利用 | — |
| [0043](../adr/0043-business-alert-and-system-error-separation.md) 業務アラート分離 | 直接再利用 | 「テナント管理者への業務アラート」は「家庭の利用者への通知」に読み替える |
| [0044](../adr/0044-testability-clock-and-io-ports.md) テスト容易性 | 直接再利用 | — |
| [0045](../adr/0045-schedule-robot-tenant-offboarding-and-retention.md) テナント退会・保持 | 要見直し | 「テナント解約」を個人の利用終了・退会として読み替える |
| [0046](../adr/0046-robot-device-credential-lifecycle.md) デバイス資格情報 | 直接再利用 | — |
| [0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md) Schedule/Job分離 | 要見直し | トリガー種別の拡張(本PRDの「中心となる概念」参照) |
| [0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md) OTA/メンテナンス | 要見直し | 企業の複数台ローリング更新は不要。個人向けに簡略化する |
| [0049](../adr/0049-robot-face-asset-prefetch-and-state-sync.md) 顔アセット・状態同期 | 直接再利用 | — |
| [0050](../adr/0050-job-steps-and-behavior-policies.md) Step/BehaviorPolicy | 直接再利用 | — |
| [0051](../adr/0051-robot-edge-scope-and-repo-placement.md)〜[0055](../adr/0055-robot-edge-offline-persistence-and-reconcile.md) ロボットエッジ(Rust) | 直接再利用 | ドメインの違いに依存しない |
| [0056](../adr/0056-cloud-authority-vs-physical-execution-state.md) クラウド正本・物理実行状態の分離 | 直接再利用 | — |
| [0057](../adr/0057-work-plan-template-entity.md) 作業計画(Plan) | 直接再利用 | 「行動」の「何をさせるか」部分にほぼ対応する |
| [0058](../adr/0058-site-floor-location-master-data.md) 拠点マスタ | 要見直し | 企業の拠点階層(Site/Floor)を家庭の部屋(リビング/寝室/玄関)に簡略化する |
| [0059](../adr/0059-schedule-robot-permission-model.md) 権限モデル | 直接再利用 | 例示ロールを「本人/家族/ゲスト」に差し替える。仕組み(permissionベース)は変更不要 |

MTGに関する要件(旧版)は、Schedule.schedule_type(MEETING)として[proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)に残っているが、[PRD](schedule-robot-fleet.md)の初期スコープ外に移した。削除するか企業向け拡張として残すかは未決。

[PRDに戻る](schedule-robot-fleet.md)
