---
review_by: "2027-03-31"
---

# ADR 0048: ロボットフリートのOTAメンテナンスとクラウド無停止運用方針

## ステータス

提案

## コンテキスト

[docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md)のロボットは、ソフトウェア・Physical AIモデルの遠隔更新(OTA)と、バッテリー交換・清掃などの物理点検の両方を定期的に必要とする。
1テナント3台という構成では、複数台を同時にメンテナンスに入れるとテナントの業務が全停止しうる。
クラウド側(GraphQL API・DB)の計画メンテナンスについても、ロボット実機の自律動作を止めずに行う方法が決まっていない。

## 決定

### ロボット実機のメンテナンス(MT-01)

- OTA更新・物理点検のいずれも、対象個体を[ADR 0038](0038-robot-pooling-and-failover.md)の予約台帳ステータス`MAINTENANCE`へ遷移させる。新しいステータスは追加しない。
- `MAINTENANCE`への遷移時、その個体に紐づく未来の`SCHEDULED`予約があれば、[ADR 0038](0038-robot-pooling-and-failover.md)の差し替え機構で同一モデルの別個体へ差し替える。
- 同一テナント内では、OTA対象の個体を同時に1台までとする(ローリングメンテナンス)。あるテナントの3台のうち2台以上を同時に`MAINTENANCE`にしない。
- 点検完了後、個体を`AVAILABLE`に戻すと予約プールへ自動的に組み込まれる。

### OTA配信の段階的ロールアウト(MT-02)

- 3,000台規模へのOTA配信は、AWS IoT Jobsのロールアウト設定(一定レートまたは指数的レートでの配信)を使い、一斉配信しない。具体的なレート・しきい値は実装PRで決める。
- IoT Jobsのabort設定(一定数の実行完了後、失敗率が閾値を超えたら配信を自動停止する機能、[AWS公式ドキュメント](https://docs.aws.amazon.com/iot/latest/developerguide/jobs-configurations-details.html)で確認済み)を使い、異常検知時に配信を止める。
- ロボット実機が新バージョンの起動に失敗した場合の自動ロールバック(A/Bパーティション構成等)は、実機のファームウェア設計に依存する前提条件とする。本ADRは実機側の実装方式そのものは決めず、「失敗時に旧バージョンへ自動復旧し、クラウドへ`OTA_FAILED`相当の状態を報告すること」を実機側の要件として記録する。

### クラウド側の無停止運用とメンテナンスモード(MT-03)

- 通常のリリース(機能追加・バグ修正)は、既存の[ADR 0002](0002-cicd-hybrid-pipeline.md)のCodePipelineデプロイ戦略と[ADR 0027](0027-compatible-database-releases.md)の互換マイグレーションにより、無停止で行う。本ADRはこの既存方針を変更しない。
- 大規模データ移行など、一時的な書き込み制限が必要な場合に備え、SSM Parameter Storeに真偽値のメンテナンスフラグ(`MAINTENANCE_MODE`)を1つ持つ。GraphQLの書き込み系Mutationは、このフラグが真のとき`ERR_SYSTEM_MAINTENANCE`を返して処理を拒否する。参照系(Query)は止めない。
  - **緊急停止は例外とする(PR #19レビューで判明した矛盾への対応)**: [schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql)の緊急停止は`cancelSchedule(emergencyStop: true)`という書き込み系Mutationそのものであり、「書き込み系Mutationを一律拒否」をそのまま適用すると緊急停止も拒否されてしまう。`emergencyStop: true`を指定した呼び出しは、`MAINTENANCE_MODE`の対象から明示的に除外する(新規予約の登録・変更のみを制限の対象にする)。
- メンテナンスモード中も、配布済みのロボットの自律稼働([ADR 0036](0036-event-driven-schedule-and-robot-control.md)のイベント駆動処理)・緊急停止操作は継続する。クラウドの書き込み制限は、新規の予約登録・変更のみを対象にする。
- 本ADRは、[ADR 0035](0035-feature-flag-standard.md)が「動的な切り替えが実際に必要になった時点で検討する」としていたAppConfig等の動的フラグ管理の、最初の具体的な対象・手順になる。今回はAppConfigではなく、より単純なSSM Parameter Storeを使う。デプロイを伴わない切り替えが1個のブール値で足りるため、AppConfigの段階的デプロイ機能までは必要ない。

## 理由と代替案

- **OTA対象を一斉配信する案**: 棄却。1テナント3台構成で複数台が同時にメンテナンスに入ると業務が全停止する。カナリア配信と1テナント1台までのローリング更新で、影響範囲を限定する。
- **メンテナンスフラグをAppConfigで管理する案**: 今回は採用しない。[ADR 0004](0004-ledger-service-database.md)の「AppConfigは土台のみ」の方針と、単純なブール値の切り替えにAppConfigの段階的デプロイ機能は過剰である点から、SSM Parameter Storeを選ぶ。AppConfigの段階的デプロイが必要になる場面(例: フラグ自体を一部のテナントから試験的に有効化したい)が出た時点で再検討する。
- **メンテナンスモード中にロボットの自律稼働も止める案**: 棄却。PRDのRB-04(クラウド通信の瞬断に現場動作が影響されない)と同様、クラウド側の都合でロボットの現場作業を止めると安全上のリスクが大きい。書き込み制限は新規予約のみに限定する。

## 影響

- OTA配信のレート・しきい値、実機のロールバック実装方式は実装PRで決める。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- `MAINTENANCE_MODE`フラグの実装(SSM Parameter Storeの参照箇所、キャッシュ方式)は実装PRで設計する。
- ローリングメンテナンスの「同時に1台まで」というルールは、1テナント3台という前提([docs/prd/schedule-robot-fleet.md](../prd/schedule-robot-fleet.md#未検証未確定の前提)、未検証)に基づく。台数が変われば比率を見直す。
