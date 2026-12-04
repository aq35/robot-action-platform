---
review_by: "2027-03-31"
---

# ADR 0043: 業務アラートとシステムエラーの記録先を分ける

## ステータス

提案

## コンテキスト

[ADR 0036](0036-event-driven-schedule-and-robot-control.md)でスケジュール・ロボット制御をイベント駆動にすると、処理が非同期・分散する。
「ロボット故障で代替機がない」のように人間(テナント管理者・現場担当者)が対応すべき事象と、「JSONパースエラー」のように開発者が直すべき不具合が、同じテキストログに混在すると、どちらも見落とされやすくなる。

既存の[ADR 0016](0016-request-id-and-structured-logs.md)(リクエストID・構造化ログ)と[ADR 0023](0023-payment-flow-observability.md)(分散トレース・業務フロー観測)は、開発者・SRE向けの可観測性を決めている。
一方、「テナント管理者が業務判断として対応すべき事象」を区別して通知する決定は、既存ADRにはない。

## 決定

- 事象を次の4分類のいずれかに分類する。
  - `BIZ_ACTION_REQUIRED`: 人間の業務対応が必要(例: 代替機なしの故障)。DBの業務アラート/通知テーブルに記録し、テナント管理者向けの画面・通知経路に出す。テキストログだけに出して埋もれさせない。
  - `BIZ_AUTO_RESOLVED`: システムが自動対応済みで、人間の対応は不要(例: 同モデルへの自動差し替え成功)。監査ログ・履歴に記録し、画面には事後報告として表示する。
  - `SYS_RETRYABLE`: 一時的なエラーで自動リトライの対象(例: 外部サービスへの一時的な接続断)。リトライ上限を超えた場合は`SYS_BUG_OR_INFRA`に昇格させる。
  - `SYS_BUG_OR_INFRA`: 開発者が調査・修正すべき不具合。CloudWatch LogsにERRORレベルで出し、開発者向けのアラートに繋げる。
- 分類コードは、[ADR 0016](0016-request-id-and-structured-logs.md)が定める構造化ログのJSONに追加フィールド(`category`、`code`)として載せる。新しいログ基盤は作らない。
- イベントの相関追跡は、新しいID方式を作らず、[ADR 0016](0016-request-id-and-structured-logs.md)の`request_id`と[ADR 0023](0023-payment-flow-observability.md)の`trace_id`(W3C Trace Context)をそのまま使う。`tenant_id`・`schedule_id`・`robot_id`は構造化ログの追加フィールドとして載せる。

## 理由と代替案

- **`correlation_id`/`causation_id`という独自のID方式を新設する案**: 棄却。[ADR 0023](0023-payment-flow-observability.md)が「分散トレース導入後は`trace_id`を内部相関の主軸とする」とすでに決めている。並立するID方式を増やすと、どちらで検索すべきかが開発者ごとに割れる。
- **DLQ(Dead Letter Queue)とリプレイの仕組みを本ADRで新たに決める案**: 棄却。[ADR 0021](0021-cross-service-delivery.md)がOutbox・受信側の重複排除・冪等性キーの方針をすでに決めている。DLQとそこからの再投入は、ADR 0021の方針を非同期コンシューマ(SQS/EventBridge)に適用した際の実装手段であり、実装PRで具体化する。
- **Step Functionsの実行履歴による可視化を本ADRで採用する案**: 採用しない。[ADR 0036](0036-event-driven-schedule-and-robot-control.md)が、複数ステップに渡る待機・タイムアウト制御が実際に必要になった時点での検討に留めており、本ADRはその判断を変えない。可観測性の観点を導入理由に加えるかどうかは、その再検討のタイミングで合わせて判断する。
- **分類を人間が都度判断する案(固定分類コードを作らない)**: 棄却。PRDの「代替不能時は警告ステータスで検知できる」要件を、人による都度判断に委ねると、対応の抜け漏れが起きやすい。

## 影響

- 業務アラート/通知テーブルのスキーマ、テナント管理者への通知経路(画面バッジ・メール・Webhookなど)は実装PRで設計する。
- `SYS_RETRYABLE`から`SYS_BUG_OR_INFRA`への昇格条件(リトライ回数・時間)は実装PRで決める。
- [ADR 0021](0021-cross-service-delivery.md)の冪等性キーの方針を、本ドメインの非同期イベントハンドラ(EventBridge/SQS購読側)にも適用する。
