---
type: prd
status: draft
owner: プロジェクト保守担当
created: "2026-12-04"
review_by: "2027-02-28"
---

# ロボットの所有権ライフサイクルと家庭内のプライバシー

[docs/prd/schedule-robot-fleet-scenarios.md](schedule-robot-fleet-scenarios.md)から分離した(本文書の目安行数を超えたため)。

## ロボット自身のライフサイクル(所有期間全体)

これまでは故障からの復旧までしか考えていなかった。個人向けでは、所有期間全体で次のような変化が起きる。企業の「テナント退会」([ADR 0045](../adr/0045-schedule-robot-tenant-offboarding-and-retention.md))とは別の問題として扱う必要がある。

- Wi-Fiルーターの交換、引っ越し(環境・拠点情報の再登録)
- スマホの機種変更(アプリの再連携)
- 家族の追加・削除(権限の見直し)
- ロボットを修理に出す(一時的な利用停止、[ADR 0048](../adr/0048-robot-ota-maintenance-and-zero-downtime-cloud.md)の`MAINTENANCE`に近いが所有者の意図による停止)
- **ロボットを売却・譲渡する**: 証明書の失効([ADR 0046](../adr/0046-robot-device-credential-lifecycle.md))だけでなく、以前の所有者のデータ・アクセス権限・作成した行動が新しい所有者に残らないことが必要。企業のテナント退会は「組織が丸ごと終了する」前提だが、個人の譲渡は「個体だけが別の所有者に移る」ため、同じ仕組みを使えない。
- 工場出荷状態へ戻す

## 家庭内のプライバシー(独立した要件として扱う)

[ADR 0041](../adr/0041-robot-live-video-viewing.md)(映像視聴)・[ADR 0042](../adr/0042-robot-remote-command-authorization-gateway.md)(遠隔命令認可)・[ADR 0046](../adr/0046-robot-device-credential-lifecycle.md)(デバイス資格情報)は、企業向けの技術的な仕組みとしてはそのまま再利用できる。しかし、個人・家庭向けでは**要件自体**が異なる可能性があり、技術的な再利用可否とは別に検討する。

- 家族であれば誰でもカメラ映像を閲覧できるのか
- ゲストがいる間、カメラ・マイクの扱いはどうするのか
- カメラ・マイクを物理的に無効化できるのか
- 在宅情報(帰宅検知等)を家族内のどこまで共有するのか

いずれも未決。本PRDが参照する[ADR 0059](../adr/0059-schedule-robot-permission-model.md)のpermissionベースの権限モデルで表現できるかは、要件が決まってから確認する。

[業務シナリオに戻る](schedule-robot-fleet-scenarios.md)
