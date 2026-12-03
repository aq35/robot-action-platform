---
type: prd
status: draft
owner: プロジェクト保守担当
created: "2026-12-04"
review_by: "2027-02-28"
---

# スケジュール・ロボット連携の業務シナリオ(仮)

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)は機能要件を列挙しているが、誰が何の目的でシステムを使い、作成したデータが後続の業務でどう使われるかという一連の流れを書いていなかった。
本文書は、PR #19のレビューで指摘された通り、**オフィス内配送業務を仮のシナリオ**として業務ストーリーを定義し、既存の要件・ADRに不足がないかを再評価するための起点にする。

ここに書く登場人物・業務は、設計を検討するための仮のものであり、実在する利用者の課題に基づくものではない([ADR 0030](../adr/0030-shift-to-production-basis.md)の前提をそのまま引き継ぐ)。

## 登場人物(仮)

- **テナント管理者**: テナント契約・利用者・ロボット個体・拠点を管理する。
- **業務管理者**: 配送などの作業内容(作業計画)を作成し、異常対応の一次窓口になる。
- **一般利用者**: MTGを登録する、または作業計画を指定してスケジュールを登録する。
- **現場利用者**: ロボットのタッチパネルUIを操作し、荷物の受け取り・受け渡しを行う。
- **保守担当者**: 故障したロボットの点検・修理・復帰判定を行う。

## 正常系シナリオ(ROBOT_CONTROL)

1. **テナント管理者: 利用環境を準備する**。ロボット個体・拠点(Site/Floor/配送先)・利用者・権限を登録する。
2. **業務管理者: 作業計画を作成する**。受け取り場所・配送先・移動順序・確認が必要な作業(Step列)を定義し、再利用可能なテンプレートとして保存する。
3. **一般利用者: スケジュールを登録する**。作業計画テンプレートと実行時間を指定する。システムが空いているロボットを割り当てる。
4. **システム: 実行準備を行う**。テンプレートからJobを生成し、ロボットに事前配布する。実行可能な状態か確認する([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
5. **ロボット: 作業を開始する**。指定時刻に配送を開始し、目的地まで自律移動する。
6. **現場利用者: 作業を進行する**。荷物を受け取り、タッチパネルまたはスマホから次の作業へ進める([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)の複数経路進行制御)。
7. **システム: 完了を記録する**。実行結果を監査証跡として記録する([ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md))。

## 異常系・復旧系シナリオ(ROBOT_CONTROL)

8. **ロボット: 異常が発生する**。移動不能・通信断・バッテリー不足・設備連携の失敗などが発生する。
9. **業務管理者: 異常に対応する**。業務アラート([ADR 0043](../adr/0043-business-alert-and-system-error-separation.md))を受け取り、実機の状態と作業の進捗を確認する。
10. **業務管理者: 業務を復旧する**。現場で元の個体の物理的な停止を確認したうえで([ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md))、残作業を代替機へ再登録する([ADR 0038](../adr/0038-robot-pooling-and-failover.md))。
11. **保守担当者: ロボットを復旧する**。点検・修理・動作確認を行い、予約可能な状態に戻す([ADR 0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md)の`MAINTENANCE`→`AVAILABLE`)。

## MTGシナリオ(簡略)

MTGは作業計画・現場利用者・保守担当者に相当する概念を持たない。一般利用者が直接、時間枠と参加者を指定して登録し、通常は人間同士の調整で完結する。本シナリオの不足分析は主にROBOT_CONTROL側に対するものであり、MTG側は[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)の既存要件で大きな欠落はないと考える。

## このシナリオから見える不足

既存の要件・ADR・API契約と照合した結果。既存ADRを正当化するためではなく、シナリオを起点に見つけた欠落として記録する。

| 業務上の疑問 | 設計すべき概念 | 現状 |
| --- | --- | --- |
| 誰が作業計画(Jobの元になるStep列)を作るのか | 作業計画・テンプレート | **ない**。[proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)の`CreateScheduleRequest`はロボットの機種・時間枠しか受け取らず、Stepの内容がどこから来るか未定義 |
| 同じ作業計画を繰り返し使えるか(定期予約) | 計画の再利用・定期予約 | **ない** |
| 誰が拠点・フロア・配送先を登録するのか | Site・Floor・Location | **ない**。`destination_id`・`facility_id`は「不透明な識別子」とだけ決めており、登録者・登録方法が未定義([ADR 0050](../adr/0050-job-steps-and-behavior-policies.md)) |
| 誰が荷物を受け取る・確認するのか | 作業担当者・確認権限 | 部分的にある。タッチパネルの操作者識別([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))はあるが、「誰が受け取り権限を持つか」という業務ロールの定義はない |
| 誰が異常対応・復旧判定を行うのか | 業務管理者・保守担当者のロール | **ない**。現状の権限モデルは「テナント管理者」「一般利用者」の2種のみ([ADR 0037](../adr/0037-multi-tenant-boundary.md)) |
| 誰が故障からの復帰を許可するのか | 保守権限 | ADR 0048は`MAINTENANCE`→`AVAILABLE`の遷移は決めたが、誰の権限で行うかは未定義 |

## 結論と対応

本シナリオで見つかった不足への対応を以下の通り決定した。

- **作業計画・テンプレート**: Scheduleとは別の再利用可能なエンティティ(Plan)として新設した([ADR 0057](../adr/0057-work-plan-template-entity.md))。ROBOT_CONTROLのScheduleは`plan_id`を参照し、Jobは配布時点のPlanのスナップショットを持つ。
- **拠点・配送先・設備の登録**: Site/Floor/Locationの3階層マスタを新設した([ADR 0058](../adr/0058-site-floor-location-master-data.md))。Planの各Stepはこのマスタの`location_id`を参照する。
- **業務ロール**: 固定のロール名(enum)は作らず、[ADR 0011](../adr/0011-authorization-permission-based.md)の既存の permission ベースの認可をそのまま再利用する([ADR 0059](../adr/0059-schedule-robot-permission-model.md))。本文書の5つの役割は、permissionの組み合わせ例として扱う。

[docs/prd/schedule-robot-fleet.md](schedule-robot-fleet.md)・proto/GraphQLスキーマには反映済み。具体的なテーブル設計・ポリシー設定は実装PRで決める。
