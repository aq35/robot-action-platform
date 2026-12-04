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
    )
    .unwrap();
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
        )
        .unwrap();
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
        )
        .unwrap();
        assert_eq!(
            engine.jobs_count(),
            1,
            "再起動後、永続化から以前のJobと消費済みOccurrenceが復元される"
        );
        // 再起動直後は、模擬飛行制御(実機)側が新しい世代のため、過去のJobをそのまま
        // Running(通常進行)として扱ってはならない(P1-3)。
        let job_id = match engine.slot().clone() {
            execution_engine::Slot::Occupied { job_id } => job_id,
            execution_engine::Slot::Idle => panic!("復元されたJobが実行枠を占有しているはず"),
        };
        assert_eq!(
            engine.job(&job_id).unwrap().status,
            execution_engine::JobStatus::RecoveryRequired,
            "再起動直後のRunning Jobは、物理状態を再確認するまでRecoveryRequiredとして扱う"
        );
        engine.tick().unwrap();
        assert_eq!(
            engine.jobs_count(),
            1,
            "再起動後に同じ発火機会で2件目のJobを生成してはならない"
        );
        assert_eq!(
            engine.flight_control().poll_call_count,
            0,
            "RecoveryRequiredのJobを、新しい模擬飛行制御のhandleでそのままポーリングしてはならない"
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
    )
    .unwrap();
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

    // 時刻の正本が復旧した時点(60)では、発火予定(0)は既に過去になっている。
    // 「気づかなかった間に過ぎた予定」を後から追いかけて発火させてはならない(TR-03)。
    engine.clock().advance_to(60);
    engine.tick().unwrap();
    assert_eq!(
        engine.jobs_count(),
        0,
        "時刻不明の間に過ぎてしまった発火予定を、復旧後に追いかけて発火させてはならない(TR-03)"
    );
    let skipped = engine.skipped_occurrences();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].routine_id, "r1");
    assert_eq!(skipped[0].scheduled_for, 0);
    assert_eq!(
        skipped[0].reason,
        execution_engine::SkippedReason::Missed,
        "見送った理由が記録される"
    );
}

#[test]
fn on_time_firing_still_works_after_recovering_from_unknown_clock() {
    // TR-03の「過去を追いかけない」規則が、正常な定刻発火そのものを壊していないことを確認する。
    let clock = VirtualClock::new(0);
    let mut engine = ExecutionEngine::new(
        clock,
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(100)),
    )
    .unwrap();
    // 発火予定(60)は、時刻が不明だった期間よりも後に来る。
    engine
        .apply_routine_version(routine_with_schedule(60))
        .unwrap();

    engine.clock().set(ClockReading::Unknown);
    engine.tick().unwrap();
    assert_eq!(engine.jobs_count(), 0);

    // 時刻が復旧し、ちょうど発火予定の瞬間に一致する。
    engine.clock().advance_to(60);
    engine.tick().unwrap();
    assert_eq!(
        engine.jobs_count(),
        1,
        "発火予定とちょうど一致する場合は正常に発火する"
    );
    assert!(engine.skipped_occurrences().is_empty());
}
