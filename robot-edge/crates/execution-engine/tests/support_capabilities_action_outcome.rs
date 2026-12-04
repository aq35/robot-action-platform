//! 優先6シナリオ(V01/V02/V03/V04/V06/V13)には含まれない補助テスト。
//! [検証計画](../../../../docs/architecture/drone-execution-verification.md)の構成原則(4)
//! 「模擬飛行制御は...結果不明を注入できること」を実際に使い、
//! EX-02「結果不明の場合は自動で再送しない」をJobの状態で確認する。

mod support;

use execution_engine::{
    ActionAttemptStatus, ExecutionEngine, JobStatus, MemoryStore, Priority, RequestKind,
    RoutineDefinition, Slot, SubmitCommand, VirtualClock,
};
use support::{navigate, Script, SimFlightControl};

#[test]
fn unknown_action_outcome_is_never_auto_retried() {
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::Unknown),
    );
    engine.authorize_principal("owner-1", 1);
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "r1".into(),
            version: 1,
            actions: vec![navigate("kitchen")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();

    let outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    let job_id = match outcome {
        execution_engine::CommandOutcome::Started { job_id } => job_id,
        other => panic!("受理されるはず: {other:?}"),
    };

    for _ in 0..5 {
        engine.tick().unwrap();
    }

    assert_eq!(
        engine.job(&job_id).unwrap().attempt_status,
        ActionAttemptStatus::OutcomeUnknown,
        "結果不明のまま確定し、SucceededやFailedに化けてはならない"
    );
    assert_eq!(
        engine.job(&job_id).unwrap().status,
        JobStatus::Running,
        "結果不明の間、Jobは完了も失敗もしない"
    );
    assert_eq!(
        engine.flight_control().begin_calls.len(),
        1,
        "結果不明を理由に外部へのbegin_actionを自動で再送してはならない"
    );
    assert_eq!(
        engine.slot(),
        &Slot::Occupied { job_id },
        "結果不明のまま実行枠を保持し続ける(安全側に halting する。盲目的な再試行はしない)"
    );
}

#[test]
fn failed_action_fails_the_job_and_frees_the_slot() {
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::Fail),
    );
    engine.authorize_principal("owner-1", 1);
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "r1".into(),
            version: 1,
            actions: vec![navigate("kitchen")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();

    let outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    let job_id = match outcome {
        execution_engine::CommandOutcome::Started { job_id } => job_id,
        other => panic!("受理されるはず: {other:?}"),
    };

    engine.tick().unwrap();

    assert_eq!(engine.job(&job_id).unwrap().status, JobStatus::Failed);
    assert_eq!(engine.slot(), &Slot::Idle, "失敗後、実行枠は解放される");
}

#[test]
fn multi_action_routine_advances_through_each_action_in_order() {
    // 6つの優先シナリオはいずれも単一行動のRoutineのみを使うため、複数行動の進行を別途確認する。
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(1)),
    );
    engine.authorize_principal("owner-1", 1);
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "r1".into(),
            version: 1,
            actions: vec![navigate("kitchen"), navigate("bedroom")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();

    let outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    let job_id = match outcome {
        execution_engine::CommandOutcome::Started { job_id } => job_id,
        other => panic!("受理されるはず: {other:?}"),
    };

    assert_eq!(
        engine.flight_control().begin_calls,
        vec![navigate("kitchen")]
    );
    assert_eq!(engine.job(&job_id).unwrap().current_action_index, 0);

    engine.tick().unwrap(); // 1番目の行動が成功し、2番目へ進む。
    assert_eq!(
        engine.flight_control().begin_calls,
        vec![navigate("kitchen"), navigate("bedroom")],
        "2番目の行動は1番目が成功した後にのみ要求される"
    );
    assert_eq!(engine.job(&job_id).unwrap().current_action_index, 1);
    assert_eq!(engine.job(&job_id).unwrap().status, JobStatus::Running);
    assert_eq!(
        engine.slot(),
        &Slot::Occupied {
            job_id: job_id.clone()
        }
    );

    engine.tick().unwrap(); // 2番目の行動が成功し、Jobが完了する。
    assert_eq!(engine.job(&job_id).unwrap().status, JobStatus::Completed);
    assert_eq!(engine.slot(), &Slot::Idle);
    assert_eq!(
        engine.flight_control().begin_calls.len(),
        2,
        "行動数を超えて要求してはならない"
    );
}
