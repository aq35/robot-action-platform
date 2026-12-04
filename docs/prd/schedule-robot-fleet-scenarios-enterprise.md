# 参考: 企業向けシナリオ(旧版、将来の拡張検討用)

[docs/prd/schedule-robot-fleet-scenarios.md](schedule-robot-fleet-scenarios.md)が個人向けを主軸に書き直されたのに伴い、本線変更前に書いた企業向け(オフィス内配送業務)のシナリオをこちらに分離した。個人向けを拡張して企業でも使えるようにする際の参考として残す。

## 登場人物(仮)

- **テナント管理者**: テナント契約・利用者・ロボット個体・拠点を管理する。
- **業務管理者**: 配送などの作業内容(作業計画)を作成し、異常対応の一次窓口になる。
- **一般利用者**: 作業計画を指定してスケジュールを登録する。
- **現場利用者**: ロボットのタッチパネルUIを操作し、荷物の受け取り・受け渡しを行う。
- **保守担当者**: 故障したロボットの点検・修理・復帰判定を行う。

## 正常系シナリオ

1. **テナント管理者: 利用環境を準備する**。ロボット個体・拠点(Site/Floor/配送先)・利用者・権限を登録する。
2. **業務管理者: 作業計画を作成する**。受け取り場所・配送先・移動順序・確認が必要な作業(Step列)を定義し、再利用可能なテンプレートとして保存する。
3. **一般利用者: スケジュールを登録する**。作業計画テンプレートと実行時間を指定する。システムが空いているロボットを割り当てる。
4. **システム: 実行準備を行う**。テンプレートからJobを生成し、ロボットに事前配布する。実行可能な状態か確認する([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md))。
5. **ロボット: 作業を開始する**。指定時刻に配送を開始し、目的地まで自律移動する。
6. **現場利用者: 作業を進行する**。荷物を受け取り、タッチパネルまたはスマホから次の作業へ進める([ADR 0047](../adr/0047-schedule-job-separation-and-multi-channel-advance.md)の複数経路進行制御)。
7. **システム: 完了を記録する**。実行結果を監査証跡として記録する([ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md))。

## 異常系・復旧系シナリオ

8. **ロボット: 異常が発生する**。移動不能・通信断・バッテリー不足・設備連携の失敗などが発生する。
9. **業務管理者: 異常に対応する**。業務アラート([ADR 0043](../adr/0043-business-alert-and-system-error-separation.md))を受け取り、実機の状態と作業の進捗を確認する。
10. **業務管理者: 業務を復旧する**。現場で元の個体の物理的な停止を確認したうえで([ADR 0056](../adr/0056-cloud-authority-vs-physical-execution-state.md))、残作業を代替機へ再登録する([ADR 0038](../adr/0038-robot-pooling-and-failover.md))。
11. **保守担当者: ロボットを復旧する**。点検・修理・動作確認を行い、予約可能な状態に戻す([ADR 0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md)の`MAINTENANCE`→`AVAILABLE`)。

このシナリオから見つかった不足への対応(作業計画・拠点マスタ・権限モデル)は、個人向けでもそのまま活用している([ADR 0057](../adr/0057-work-plan-template-entity.md)・[ADR 0058](../adr/0058-site-floor-location-master-data.md)・[ADR 0059](../adr/0059-schedule-robot-permission-model.md))。

[個人向けシナリオに戻る](schedule-robot-fleet-scenarios.md)
