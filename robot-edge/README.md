# robot-edge: ドローン行動実行エンジンの模擬実機検証基盤

[検証計画](../docs/architecture/drone-execution-verification.md)のStage Sを対象にした、
行動実行エンジンの模擬実機検証基盤。実機・AWS・BLE/Wi-Fiの実装は持たない。

関連ADR(いずれも提案段階): [ADR 0042](../docs/adr/0042-robot-remote-command-authorization-gateway.md)・
[ADR 0044](../docs/adr/0044-testability-clock-and-io-ports.md)・
[ADR 0051](../docs/adr/0051-robot-edge-scope-and-repo-placement.md)・
[ADR 0052](../docs/adr/0052-robot-edge-cargo-workspace-and-nodes.md)・
[ADR 0054](../docs/adr/0054-robot-edge-failsafe-and-deadman-switch.md)・
[ADR 0055](../docs/adr/0055-robot-edge-offline-persistence-and-reconcile.md)・
[ADR 0060](../docs/adr/0060-drone-state-authority.md)・
[ADR 0061](../docs/adr/0061-drone-execution-contract.md)・
[ADR 0062](../docs/adr/0062-drone-communication-contract.md)。

## 構成

[ADR 0052](../docs/adr/0052-robot-edge-cargo-workspace-and-nodes.md)はノードごとに別プロセス・別クレートに
分ける構成を提案しているが、この検証基盤はそれを前提にしない(タスクの指示により、責務ごとに
独立したプロセスやクレートを作る必要はない)。現時点では単一クレート`crates/execution-engine`のみ。

- `src/domain.rs`: [ADR 0061](../docs/adr/0061-drone-execution-contract.md)の概念(Routine/Command/
  Occurrence/Job/Action試行/ExecutionHistory)をRustの型として表す。
- `src/clock.rs`: [ADR 0044](../docs/adr/0044-testability-clock-and-io-ports.md)のClockポート
  (仮想時計を含む)。
- `src/ports.rs`: 独立した飛行制御層への`FlightControlPort`(要求受付と観測結果の分離、中断要求)。
- `src/persistence.rs`: 永続化ポート。`MemoryStore`(プロセス内のみ)と`FileStore`
  (実際のファイル永続化。再起動耐性の検証に使う)。
- `src/engine.rs`: 実行エンジン本体。tick駆動でAction試行の進行とOccurrence発火を行う。
- `src/gateway.rs`: 共通命令受付。認可・重複排除・内容衝突の判定を持つ(経路は区別しない)。
- `tests/`: V01/V02/V03/V04/V06/V13のシナリオテスト + 補助テスト(`support_capabilities_*`)。
  模擬クラウド・模擬スマホはテストコード内の2回の`submit`呼び出しとして表す(経路そのものは検証範囲外)。
  模擬飛行制御(`tests/support/mod.rs`の`SimFlightControl`)だけがテスト専用であり、
  裁定ロジックは`execution-engine`クレート本体のものをそのまま使う。

## ローカルでの実行手順

```sh
cd robot-edge
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 検証対象と対象外

### 対象(今回実装した6シナリオ)

| ID | シナリオ | テストファイル |
| --- | --- | --- |
| V01 | 複数経路からの同一命令 | `tests/v01_duplicate_command_two_paths.rs` |
| V02 | 命令IDの衝突と認可境界 | `tests/v02_command_id_collision_and_authorization.rs` |
| V03 | 時刻の巻き戻りと発火の重複 | `tests/v03_time_rollback_and_restart.rs` |
| V04 | 古いRoutine定義の再到着 | `tests/v04_stale_routine_reapplication.rs` |
| V06 | 行動の競合 | `tests/v06_action_conflict.rs` |
| V13 | お試し実行 | `tests/v13_trial_run.rs` |

`tests/support_capabilities_action_outcome.rs`は6シナリオの対象外だが、模擬飛行制御の
「結果不明・失敗を注入できる」機能が実際に使われ、EX-02(結果不明時の無条件再送禁止)を
確認する補助テストとして追加した。

### 対象外(今回行わないこと、タスクの指示通り)

BLE・Wi-Fiの実装、AWSリソースの構築・デプロイ、実機の飛行制御、実機への命令送信、本番APIの実装、
Protobuf・GraphQLの確定、飛行安全性の保証、未承認のアーキテクチャ変更。
V05・V07〜V12・V14(許可失効、安全介入、I/O障害注入、履歴同期の重複・順序逆転、保守・充電の相互排他、
保存失敗の注入、期限切れ命令)は未実装。

## 実際のテスト結果

`cargo test`で20件すべて成功(2026-12-05実行)。`cargo fmt --check`・
`cargo clippy --all-targets -- -D warnings`はいずれも警告なし。

各不変条件について、該当するガード条件を一時的に無効化した上でテストを実行し、
対応するテストが実際に失敗することを個別に確認した(確認後、元のコードに戻した。差分としては残していない)。
対象: EX-01(重複排除)、内容衝突判定、認可の失効確認、SY-01(旧版の非適用)、
中断確認(未確認時に開始しない)、同順位競合の拒否、TR-02(時刻不明時のブロック)。
TR-02の最初の確認では、テストのシナリオ設定(`scheduled_for`の値)が弱く、
バグを入れても偶然テストが通ってしまう問題を発見し、シナリオを修正した
(`tests/v03_time_rollback_and_restart.rs`の`unknown_clock_blocks_new_automatic_execution`)。

## 既知の限界・設計上の疑問点

ADRは提案段階であり、以下はこの実装のための選択であって、ADRが確定した仕様ではない。
独自の解釈で仕様を確定させず、ここに記録する。

1. **お試し実行の優先度**: [ADR 0061](../docs/adr/0061-drone-execution-contract.md) EX-07は
   お試し実行が通常と同じ認可・競合・安全条件に従うとするが、優先度の階層(自動・手動・必須動作)の
   どこに位置するかは明記していない。本実装はお試し実行をManual(手動)と同じ優先度として扱った。
2. **同一命令IDを異なる認可主体が独立に使う場合の扱い**: 重複排除キーに認可主体を含めるため、
   本実装ではこれを「衝突」ではなく単純に別のキーとして扱う(`tests/v02_...rs`の
   `same_command_id_used_independently_by_a_different_principal_is_not_a_collision`で確認)。
   ADR 0061・ADR 0062のCM-02はこの場合を明示的に扱っていない。
3. **行動の競合の階層**: 本実装はAutomatic(自動)・Manual(手動)の2階層のみを実装した。
   [検証計画](../docs/architecture/drone-execution-verification.md)のV06が挙げる
   「ロボット自身の必須動作」(例: 充電判断)との競合は、必須動作そのものを模擬していないため
   今回は対象外。
4. **同順位の後続要求の扱い**: ADR 0061は「同順位の後続要求は拒否またはスキップする案」と
   両案を併記している。本実装は中断を試みず即時拒否する方を選んだ。スキップ(後で再試行する)との
   違いは実装していない。
5. **永続化の粒度**: EX-02は「意図記録→外部要求→結果確認」の順序を要求するが、本実装は
   `submit`/`tick`の呼び出し単位でのみ永続化する(呼び出し1回を1つの保存単位として扱う)。
   呼び出し内部(意図記録後、外部要求前)でのクラッシュ注入は検証していない。
   より細かい粒度の検証はV08(本ラウンド対象外)で行うべきもの。
6. **FileStoreの耐久性**: 一時ファイルへの書き込み後にrenameする(書き込み途中のファイルを
   正本として読まない)が、`fsync`は行っていない。OSのページキャッシュ障害やディスク電源断までは
   模擬していない。
7. **所有権世代**: `OwnershipGeneration`の値を保持する構造は用意したが、世代をまたぐ移転・
   移転時のID衝突(EX-05が言及する範囲)は検証していない。単一世代のシナリオのみ。
8. **自動実行(Occurrence)の優先度を固定の`Priority::Automatic`としている**: 時間Triggerの発火が
   ロボットの必須動作や安全介入とどう優先度付けされるかは、必須動作そのものを実装していないため
   未検証。

## この基盤が証明しないこと

合格条件は実行エンジンの契約(本クレートのロジック)を対象にする。模擬飛行制御の応答は
あくまで注入されたシナリオであり、実機が安全に着陸できることの証拠にはならない
([検証計画](../docs/architecture/drone-execution-verification.md)の原則通り)。
