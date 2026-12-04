//! V03: 時刻逆行、再起動、版更新、時刻不明。
//! 対応要件: DR-09。対応不変条件: TR-01/02/03。
//! 合格条件: 同じ発火機会のJobは高々1件。過去の発火を追いかけない。
//!
//! 再起動の検証は[検証計画](../../../../docs/architecture/drone-execution-verification.md)の方針に従い、
//! `MemoryStore`ではなく`FileStore`(実際の永続化実装)を使う。

mod support;

use execution_engine::{
    ClockReading, ExecutionEngine, FileStore, MemoryStore, RoutineDefinition, VirtualClock,
};
use std::path::PathBuf;
use support::{one_shot_action, Script, SimFlightControl};

fn routine_with_schedule(scheduled_for: u64) -> RoutineDefinition {
    RoutineDefinition {
        routine_id: "r1".into(),
        version: 1,
        actions: vec![one_shot_action()],
        disabled: false,
        scheduled_for: Some(scheduled_for),
    }
}

#[test]
fn clock_rollback_then_replaying_the_same_instant_does_not_double_fire() {
    let clock = VirtualClock::new(0);
    let mut engine = ExecutionEngine::new(
        clock,
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(100)),
    );
    engine
        .apply_routine_version(routine_with_schedule(100))
        .unwrap();

    // 発火予定(tick=100)に到達し、1回目の発火が起こる。
    engine.clock().advance_to(100);
    engine.tick().unwrap();
    assert_eq!(engine.jobs_count(), 1, "最初の到達で1件のJobが生成される");

    // 時刻が逆行する(RTC異常や再同期の結果を想定)。この時点ではまだ発火予定に達していない。
    engine.clock().advance_to(90);
    engine.tick().unwrap();
    assert_eq!(engine.jobs_count(), 1, "逆行後、未到達の間は何も起きない");

    // 再び同じ発火予定の瞬間に到達する(逆行→再到達)。Occurrenceは既に消費済みのため再発火しない。
    engine.clock().advance_to(100);
    engine.tick().unwrap();
    assert_eq!(
        engine.jobs_count(),
        1,
        "同じ発火機会を時刻逆行によって2度発火させてはならない"
    );
}

#[test]
fn restart_with_real_persistence_does_not_double_fire() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v03-test-tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("restart-dedup.json");
    let _ = std::fs::remove_file(&path);

    {
        let clock = VirtualClock::new(100);
        let mut engine = ExecutionEngine::new(
            clock,
            FileStore::new(&path),
            SimFlightControl::new(Script::SucceedAfter(100)),
        );
        engine
            .apply_routine_version(routine_with_schedule(100))
            .unwrap();
        engine.tick().unwrap();
        assert_eq!(engine.jobs_count(), 1);
    } // engineをdropする(プロセス再起動を模す)。

    {
        // 新しいプロセスを模した、新しいFileStoreハンドルからの再構築。
        let clock = VirtualClock::new(100);
        let mut engine = ExecutionEngine::new(
            clock,
            FileStore::new(&path),
            SimFlightControl::new(Script::SucceedAfter(100)),
        );
        assert_eq!(
            engine.jobs_count(),
            1,
            "再起動後、永続化から以前のJobと消費済みOccurrenceが復元される"
        );
        engine.tick().unwrap();
        assert_eq!(
            engine.jobs_count(),
            1,
            "再起動後に同じ発火機会で2件目のJobを生成してはならない"
        );
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn unknown_clock_blocks_new_automatic_execution() {
    let clock = VirtualClock::new(0);
    let mut engine = ExecutionEngine::new(
        clock,
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(100)),
    );
    // scheduled_forを0にする: 「不明な時刻をtick=0などの具体的な値として代用する」という
    // 誤った実装であっても発火してしまう(0 >= 0は常に真)ように、意図的に区別力のある値を選ぶ。
    engine
        .apply_routine_version(routine_with_schedule(0))
        .unwrap();

    // 発火予定を過ぎているが、時刻そのものが不明(TR-02)。新規自動実行をブロックする。
    engine.clock().set(ClockReading::Unknown);
    engine.tick().unwrap();
    assert_eq!(
        engine.jobs_count(),
        0,
        "時刻不明の間は新規の自動実行を開始してはならない(不明を0等の具体値に代用してはならない)"
    );

    // 時刻の正本が復旧すれば、通常どおり発火する。
    engine.clock().advance_to(60);
    engine.tick().unwrap();
    assert_eq!(engine.jobs_count(), 1, "時刻復旧後は正常に発火する");
}
