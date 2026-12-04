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

## レビュー対応(2026-12-05)

初回PRへのレビュー([PR #28](https://github.com/aq35/turbo-octo-funicular/pull/28)のP1-1〜P1-7、P2-8)に対応した。
主な修正:

- **P1-1/EX-06**: `spawn_job`が外部要求(`begin_action`)の前に、Job・実行枠の占有という「意図」を
  必ず保存するようにした。保存に失敗したら外部へ一切要求せず、状態を呼び出し前へ戻す
  (`tests/persistence_integrity.rs`の`persist_failure_before_any_physical_request_blocks_the_start_and_rolls_back`で確認)。
- **P1-2/TR-03**: 発火規則を`scheduled_for == now`の厳密一致に変更した。時計不明等で見送った
  過去の発火予定は、時刻が復旧しても追いかけて発火させない(`SkippedReason::Missed`として記録する)。
  複数Routineが同一tickで競合する場合の試験上の裁定順をroutine_idで固定した(再現性のため)。
- **P1-3/EX-03/04**: 再起動直後、永続化から復元したRunning状態のJobを`JobStatus::RecoveryRequired`
  にする。模擬飛行制御(実機)側が新しい世代になっているため、過去のhandleをそのままポーリングして
  前進させない。
- **P1-4**: `PersistencePort::load`を`Result`にし、「保存先が存在しない」と「存在するが破損している」を
  区別した。破損を新規受付可能な空状態へ化けさせない。
- **P1-5**: (a) 確定済みの拒否(RoutineNotFound/Disabled等)も命令の重複排除記録へ保存するようにし、
  状況が変わった後の再送で結果が変わらないようにした。(b) `priority`を`SubmitCommand`から削除し、
  外部からの要求は常にManualとして扱う(優先度を信頼境界内で導出する)。(c) 重複排除キーを
  文字列結合から構造体のフィールド一致判定に変えた(`"a"+"b|1|c"`と`"a|1|b"+"c"`が同じ文字列に
  なる衝突を解消)。
- **P1-6**: 空の行動列を、外部要求の前に明示的に拒否するようにした(`RejectReason::EmptyActionList`)。
  以前は`actions[0]`を無条件参照しておりpanicしていた。
- **P1-7**: 中断結果`Unknown`は「中断していない」と確定視せず、既存Jobを`RecoveryRequired`にする。
  `RecoveryRequired`の間は新規の競合動作も開始しない。
- **P2-8の一部**: SY-02(進行中のJobは開始時点のactionsで完結する)の確認テストを追加した。
  見送ったOccurrenceの理由(`SkippedOccurrence`/`SkippedReason`)を記録するようにした。

各修正について、該当するガード条件を一時的に無効化して対応テストが実際に失敗することを個別に確認した
(「実際のテスト結果」節参照)。

未対応として残したもの(P2、後続PRでよいもの):

- V13の「模擬飛行制御が要求そのものを拒否する」ケース(`begin_action`は常にhandleを返す。
  下記「既知の限界・設計上の疑問点」参照)。
- V06の「ロボット自身の必須動作」との競合(必須動作そのものを模擬していない)。

## 検証対象と対象外

### 対象(今回実装した6シナリオ)

| ID | シナリオ | 判定 | テストファイル |
| --- | --- | --- | --- |
| V01 | 複数経路からの同一命令 | 合格 | `tests/v01_duplicate_command_two_paths.rs` |
| V02 | 命令IDの衝突と認可境界 | 合格 | `tests/v02_command_id_collision_and_authorization.rs` |
| V03 | 時刻の巻き戻りと発火の重複 | 合格 | `tests/v03_time_rollback_and_restart.rs` |
| V04 | 古いRoutine定義の再到着 | 合格(SY-02含む) | `tests/v04_stale_routine_reapplication.rs` |
| V06 | 行動の競合 | 部分合格(自動・手動のみ。必須動作との競合は対象外) | `tests/v06_action_conflict.rs` |
| V13 | お試し実行 | 部分合格(受付拒否の表現が未対応。下記参照) | `tests/v13_trial_run.rs` |

`tests/support_capabilities_action_outcome.rs`・`tests/persistence_integrity.rs`は6シナリオの対象外だが、
EX-02(結果不明時の無条件再送禁止)・EX-06(保存失敗時の新規動作禁止)・P1-4(破損データの検出)を
確認する補助テストとして追加した。

### 対象外(今回行わないこと、タスクの指示通り)

BLE・Wi-Fiの実装、AWSリソースの構築・デプロイ、実機の飛行制御、実機への命令送信、本番APIの実装、
Protobuf・GraphQLの確定、飛行安全性の保証、未承認のアーキテクチャ変更。
V05・V07〜V12・V14(許可失効、安全介入、I/O障害注入、履歴同期の重複・順序逆転、保守・充電の相互排他、
保存失敗の注入、期限切れ命令)は未実装。

## 実際のテスト結果

`cargo test`で31件すべて成功(2026-12-05実行、レビュー対応後)。`cargo fmt --check`・
`cargo clippy --all-targets -- -D warnings`はいずれも警告なし。

各不変条件について、該当するガード条件を一時的に無効化した上でテストを実行し、
対応するテストが実際に失敗することを個別に確認した(確認後、元のコードに戻した。差分としては残していない)。
対象: EX-01(重複排除)、内容衝突判定、認可の失効確認、SY-01(旧版の非適用)、
中断確認(未確認時に開始しない)、同順位競合の拒否、TR-02(時刻不明時のブロック)、
P1-1/EX-06(意図の保存前に外部要求してしまう場合)、P1-2/TR-03(過去の発火を追いかけてしまう場合)、
P1-3(再起動直後にRecoveryRequiredへ倒さない場合)、P1-5(確定済み拒否をキャッシュしない場合)、
P1-6(空の行動列を拒否しない場合、実際にpanicすることを確認した)。
TR-02/TR-03の最初の確認では、テストのシナリオ設定(`scheduled_for`の値)が弱く、
バグを入れても偶然テストが通ってしまう問題を2回発見し、その都度シナリオを修正した
(`tests/v03_time_rollback_and_restart.rs`)。

## 既知の限界・設計上の疑問点

ADRは提案段階であり、以下はこの実装のための選択であって、ADRが確定した仕様ではない。
独自の解釈で仕様を確定させず、ここに記録する。

1. **同一命令IDを異なる認可主体が独立に使う場合の扱い**: 重複排除キーはprincipal・
   ownership_generation・command_idの組の一致で判定するため、本実装ではこれを「衝突」ではなく
   単純に別のキーとして扱う(`tests/v02_...rs`の
   `same_command_id_used_independently_by_a_different_principal_is_not_a_collision`で確認)。
   ADR 0061・ADR 0062のCM-02はこの場合を明示的に扱っていない。
2. **行動の競合の階層**: 本実装はAutomatic(自動)・Manual(手動)の2階層のみを実装した。
   [検証計画](../docs/architecture/drone-execution-verification.md)のV06が挙げる
   「ロボット自身の必須動作」(例: 充電判断)との競合は、必須動作そのものを模擬していないため
   今回は対象外。
3. **同順位の後続要求の扱い**:
   [docs/prd/schedule-robot-fleet-conflict-and-failure.md](../docs/prd/schedule-robot-fleet-conflict-and-failure.md)
   は「複数のRoutineが同時に実行主張した場合は優先順位で1つを選び、他はスキップする」と既に決定済み。
   本実装では、外部からの`submit`に対しては呼び出し元へ明示的な`Rejected{reason: Busy}`を返す
   (何が起きたか伝える必要があるため)。自動実行(Occurrence)側は同じ理由を`SkippedOccurrence`として
   記録する。中断を試みず即時拒否する点はPRDと矛盾しない(PRDの「スキップ」は再試行しないことを
   指しており、本実装も再試行しない)。
4. **お試し実行の優先度**: [docs/prd/schedule-robot-fleet-conflict-and-failure.md](
   ../docs/prd/schedule-robot-fleet-conflict-and-failure.md)が優先順位2「利用者の手動操作(呼び寄せ・
   お試し実行)」として既に決定済み。本実装もManual(手動)と同じ優先度として扱っており、
   ADR 0061単独の未記載を新たな疑問としない。
5. **お試し実行への「受付拒否」の表現**: `FlightControlPort::begin_action`は常に`ActionHandle`を
   返す形で、要求そのものの受付拒否(例: 安全制御による拒否)を表現できない。`Script::Fail`は
   実行結果としての失敗であり、受付拒否とは異なる。V13はこの点を未検証のまま部分合格とした。
   ポートの戻り値を`Result`化するか、別の拒否チャネルを設けるかはADR 0054の安全検証と合わせて決める。
6. **永続化の粒度**: EX-02は「意図記録→外部要求→結果確認」の順序を要求する。本実装は
   `submit`/`tick`の呼び出しの中で、外部要求の前に1回、外部要求の後にベストエフォートで1回保存する
   (`persist_failure_before_any_physical_request_blocks_the_start_and_rolls_back`で、外部要求前の
   保存失敗が新規動作をブロックすることを確認した)。ただし、外部要求「後」の保存失敗はベストエフォート
   であり、その間のプロセスクラッシュそのものを注入する試験は行っていない(より細かい粒度の注入は
   V08、本ラウンド対象外)。
7. **FileStoreの耐久性**: 一時ファイルへの書き込み後にrenameする(書き込み途中のファイルを
   正本として読まない)が、`fsync`は行っていない。OSのページキャッシュ障害やディスク電源断までは
   模擬していない。
8. **所有権世代**: `OwnershipGeneration`の値を保持する構造は用意したが、世代をまたぐ移転・
   移転時のID衝突(EX-05が言及する範囲)は検証していない。単一世代のシナリオのみ。
9. **自動実行(Occurrence)の発火規則は暫定**: `scheduled_for == now`の厳密一致でのみ発火する
   (P1-2対応)。実時間環境でのtick粒度・許容遅延・タイムゾーン/DSTへの対応は未決
   ([検証計画](../docs/architecture/drone-execution-verification.md)が明記する範囲)。
10. **複数Routineが同一tickで競合する場合の裁定順**: 試験の再現性のためroutine_idで固定したが、
    製品としてどの順序で裁定するかは未決。
11. **再起動後に同じ命令IDが再送された場合の挙動**: P1-3の修正により、再起動直後のJobは
    `RecoveryRequired`になる。この状態の間に元のcommand_idが再送されても、元のJobの
    `CommandRecord`自体はクラッシュ時点で保存できていない可能性があり、再送は新たに
    `RecoveryRequired`拒否として記録される(元の「Started」という事実とは異なる応答になる)。
    安全側(二重実行なし)は保たれるが、送信者から見た結果の一貫性までは保証しない。

## この基盤が証明しないこと

合格条件は実行エンジンの契約(本クレートのロジック)を対象にする。模擬飛行制御の応答は
あくまで注入されたシナリオであり、実機が安全に着陸できることの証拠にはならない
([検証計画](../docs/architecture/drone-execution-verification.md)の原則通り)。
