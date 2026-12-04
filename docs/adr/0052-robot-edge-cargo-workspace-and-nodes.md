---
review_by: "2027-03-31"
---

# ADR 0052: Cargo workspace構成とノード分割

## ステータス

提案

## コンテキスト

[ADR 0051](0051-robot-edge-scope-and-repo-placement.md)は`robot-edge/`にRustのCargo workspaceを置く方針を決めた。要件は、巨大な1プログラムではなく「小さなツール(ノード)群」に分割し、ビルド時間の短縮と障害耐性(あるノードの不具合が他ノードを巻き込まない)を両立させることにある。

**2026-12-04追記**: プロダクトが飛行型ドローンに、接続経路がクラウド/直接接続の両対応に、それぞれ転換したことに伴い、以下のノード構成の記述を更新する。地上走行型前提の「前進・後退・旋回」、単一のMQTT接続前提の記述は本ADRの旧版に残っていたもので、ここで改める。

## 決定

- `robot-edge/`をCargo workspaceのルートとし、以下に分割する。
  - `crates/robot-core`: 共有の型定義(具体的な内容は[ADR 0053](0053-robot-edge-shared-types-from-proto.md))と、ロジックを持たない共通ユーティリティ(エラー型・ログ初期化)のみを置く。
  - `nodes/flight-intent`(旧称`motor-control`): Routineの実行・移動の意図(「どこへ行きたいか」等)を管理する。Linux上の通常のアプリケーションプロセス。実際の姿勢制御・飛行状態・フェイルセーフは、このプロセスより低いレイヤーの独立した飛行制御層([ADR 0054](0054-robot-edge-failsafe-and-deadman-switch.md))が担い、本ノードはそこに意図を伝えるだけに留める。
  - `nodes/safety-monitor`: 他ノードのheartbeatを監視し、異常時に独立した飛行制御層へ直接「安全対応」を指示する([ADR 0054](0054-robot-edge-failsafe-and-deadman-switch.md))。
  - `nodes/comm-adapter`(旧称`cloud-sync`、2026-12-04改称): クラウド経由(MQTT)・直接接続(Wi-Fi/BLE)の両方を、それぞれ独立した通信アダプターとして扱う。どちらから届いた命令も、共通のCommand Gateway/Executor([ADR 0042](0042-robot-remote-command-authorization-gateway.md)改訂版)に合流させ、経路ごとにロジックを複製しない。Routine定義の受信・同期状態の管理、実行履歴の送信も担う([ADR 0055](0055-robot-edge-offline-persistence-and-reconcile.md))。
  - `nodes/scheduler`: ローカルに保持したRoutineの実行管理。Actionの進行・BehaviorPolicyの発火判定の起点となり、`flight-intent`に具体的な移動の意図を伝える。
- 各ノードは別々のOSプロセス(別バイナリ)として動かす。1プロセスの内部モジュールに分けるのではなく、プロセス境界で分離する(要件②の「障害耐性」を満たすため、クラッシュの影響範囲をプロセス単位に限定する)。
- ノード間通信(IPC)は、初期段階ではUnixドメインソケット上で`robot-core`の共有型をやり取りする方式を採用する。外部pub/subミドルウェア(Zenoh等)は、将来の複数台ロボット間の直接連携が実際に必要になった時点で導入を検討する([既知のギャップ](../architecture/known-gaps-schedule-robot.md)に将来候補として記録)。
- 各ノードのプロセス監視・自動再起動はsystemdに委ねる。`safety-monitor`は他ノードの再起動を待っている間、独立した飛行制御層へ安全対応の指示を維持する。

## 理由と代替案

- **1つの大きなバイナリに全ノードの機能をモジュールとしてまとめる案**: 棄却。要件②(小さなツール群への分割)に反する。`cloud-sync`のバグが`motor-control`や`safety-monitor`までクラッシュさせるリスクを避けたい。
- **最初からZenoh等の外部pub/subミドルウェアを導入する案**: 今回は採用しない。単一機体・初期規模(1テナント3台)ではUnixソケットで十分で、新しい依存を増やすコストに見合わない。複数台の直接連携が実際に必要になった時点で、intra-robot/inter-robotを同じ技術で統一できるZenohの採用を再検討する。
- **ノードをスレッド分離のみ(同一プロセス)にする案**: 棄却。プロセス境界がないと、1つのノードのパニック(クラッシュ)が全体を落とし、`safety-monitor`自身も含めて停止判断ができなくなる可能性がある。

## 影響

- 具体的なIPCのメッセージフォーマット・ソケットパス・systemd unit定義は実装PRで決める。
- 各ノードのビルド成果物(クロスコンパイル対象、例: `aarch64-unknown-linux-gnu`)の具体的なターゲット設定は実装PRで決める。
- `nodes/comm-adapter`のBLE/Wi-Fiの具体的な役割分担・プロトコルは[ADR 0042](0042-robot-remote-command-authorization-gateway.md)改訂版が未検証のまま残した通り、実装PRで検証する。
- `nodes/flight-intent`と独立した飛行制御層の具体的なインターフェース(ハードウェア構成含む)は実装PRで決める。
- [既知のギャップ](../architecture/known-gaps-schedule-robot.md)に、将来のロボット間通信(Zenoh等)が未検討の拡張候補である旨を記録する。
