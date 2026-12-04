---
review_by: "2027-03-31"
---

# ADR 0053: エッジ側の型定義は`schedulerobot.proto`を単一の正本にする

## ステータス

提案

## コンテキスト

クラウド側(Go)は[proto/schedulerobot/v1/schedulerobot.proto](../../proto/schedulerobot/v1/schedulerobot.proto)から`protoc-gen-go`で型を生成している。エッジ側(Rust)が`Job`・`Step`・`BehaviorPolicy`等の型を独自に手書きすると、両者の定義が食い違うリスクがあり、「ツール間のデータやり取りをRustの型システムで統一し、実行時エラーを防ぐ」という要件にも反する。
一方で「データ管理のコアロジックをロボット内とクラウドの両方で同じコードを使い回す」という字義通りの要件は、クラウド側がGo・エッジ側がRustである以上成立しない。本ADRは、コードの共有ではなく契約(スキーマ)の共有によってこれを実務的に満たす。

## 決定

- `proto/schedulerobot/v1/schedulerobot.proto`を、クラウド・エッジ双方の型定義の単一の正本とする。
- [ADR 0052](0052-robot-edge-cargo-workspace-and-nodes.md)の`crates/robot-core`は、`prost`(+`prost-build`)でこの`.proto`からRustの型を生成し、それをre-exportするだけに留める。`robot-core`内で`Job`・`Step`・`BehaviorPolicy`等を独自に定義しない。
- GraphQL契約([schedulerobot.graphql](../../proto/schedulerobot/v1/schedulerobot.graphql))は、クラウドとスマホアプリ・管理画面間の契約であり、エッジはこれを参照しない(ADR 0047の通り、タッチパネルはMQTT経由でバックエンドに届く)。エッジが参照するのは`.proto`のみ。
- MQTTペイロードのシリアライズ形式(Protobufバイナリ or JSON)は未決。[ADR 0039](0039-robot-two-layer-state-management.md)が前提とするAWS IoT Core Device Shadowの`reported`/`desired`はJSON形式が前提になるため、Shadow経由のやり取りと、Job配布・ACK・AdvanceStepのような直接のMQTTトピックでのやり取りとで、形式が異なる可能性がある。具体的な書き分けは実装PRで決める。

## 理由と代替案

- **RustとGoでそれぞれ独立に型を手書きする案**: 棄却。要件(型システムでの統一)に反し、片方だけ型を変更して他方を直し忘れる、という不整合バグの温床になる。
- **「同じコード」を字義通り満たすため、クラウド側にもRustコンポーネントを新設する案**: 今回は採用しない。既存のクラウド側(Go、ADR 0003以下の既存アーキテクチャ)を変更するコストに対して、スキーマ共有で得られる型安全性の利点で十分に要件を満たせると判断する。将来、クラウド側に新しいRust実装が必要になった場合は別ADRで判断する。
- **Protobuf以外のIDL(Cap'n Proto等)に乗り換える案**: 棄却。既存のproto資産([ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](0050-job-steps-and-behavior-policies.md))をそのまま再利用できる方が低コストで、移行の理由がない。

## 影響

- `robot-edge/crates/robot-core/build.rs`での`prost-build`設定は実装PRで追加する。
- MQTTペイロードのシリアライズ形式の書き分けは未決。[既知のギャップ](../architecture/known-gaps-schedule-robot.md)に記録する。
- クラウド側(`proto/schedulerobot/v1/schedulerobot.proto`)自体の変更は、[ADR 0047](0047-schedule-job-separation-and-multi-channel-advance.md)・[ADR 0050](0050-job-steps-and-behavior-policies.md)が定める既存の決定に従う。本ADRはエッジ側からの参照方法のみを決める。
