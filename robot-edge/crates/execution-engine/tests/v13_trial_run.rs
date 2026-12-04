//! V13: 保存前の試行(お試し実行)。
//! 対応要件: DR-04。対応不変条件: EX-07。
//! 合格条件: 保存済み定義は変わらない。通常の認可と安全条件を使う(特別な抜け道を作らない)。

mod support;

use execution_engine::{
    CommandOutcome, ExecutionEngine, MemoryStore, Priority, RejectReason, RequestKind,
    RoutineDefinition, SubmitCommand, VirtualClock,
};
use support::{navigate, Script, SimFlightControl};

type Engine = ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl>;

fn build_engine() -> Engine {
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
            actions: vec![navigate("kitchen")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();
    engine
}

#[test]
fn trial_run_executes_ad_hoc_actions_without_mutating_the_saved_routine() {
    let mut engine = build_engine();

    let trial_outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-trial-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteTrial {
                actions: vec![navigate("balcony")],
            },
        })
        .unwrap();
    let job_id = match trial_outcome {
        CommandOutcome::Started { job_id } => job_id,
        other => panic!("お試し実行は受理されるはず: {other:?}"),
    };

    let job = engine.job(&job_id).unwrap();
    assert_eq!(
        job.routine_id, None,
        "お試し実行は保存済みRoutineを参照しない"
    );
    assert_eq!(job.actions, vec![navigate("balcony")]);
    assert_eq!(
        engine.flight_control().begin_calls.last(),
        Some(&navigate("balcony")),
        "お試し実行の行動が実機へ要求される"
    );

    // tickで完了させる。
    engine.tick().unwrap();
    assert_eq!(
        engine.job(&job_id).unwrap().status,
        execution_engine::JobStatus::Completed
    );

    let saved = engine.routine("r1").unwrap();
    assert_eq!(saved.version, 1);
    assert_eq!(
        saved.actions,
        vec![navigate("kitchen")],
        "保存済みのRoutine定義はお試し実行によって変更されてはならない"
    );
}

#[test]
fn trial_run_obeys_the_same_execution_slot_competition_as_a_normal_run() {
    // お試し実行の完了まで検証するわけではないため、ここでは`build_engine()`(SucceedAfter(1))を使わず、
    // 先に通常の手動実行で実行枠を占有したまま保持できるスクリプトで直接組み立てる。
    let mut engine = {
        let mut e = ExecutionEngine::new(
            VirtualClock::new(0),
            MemoryStore,
            SimFlightControl::new(Script::SucceedAfter(100)),
        );
        e.authorize_principal("owner-1", 1);
        e.apply_routine_version(RoutineDefinition {
            routine_id: "r1".into(),
            version: 1,
            actions: vec![navigate("kitchen")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();
        e
    };
    let occupying = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-occupy".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert!(matches!(occupying, CommandOutcome::Started { .. }));

    // 同一優先度(Manual)のお試し実行は、特別な抜け道なしに同じ競合規則で拒否される。
    let trial_outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-trial-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteTrial {
                actions: vec![navigate("balcony")],
            },
        })
        .unwrap();
    assert_eq!(
        trial_outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::Busy
        },
        "お試し実行にも通常の実行枠競合規則が適用される"
    );
    assert_eq!(engine.jobs_count(), 1);
}

#[test]
fn trial_run_still_requires_authorization() {
    let mut engine = build_engine();
    engine.revoke_principal("owner-1");

    let outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-trial-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteTrial {
                actions: vec![navigate("balcony")],
            },
        })
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::NotAuthorized
        },
        "お試し実行であっても認可されていない主体の要求は拒否する"
    );
}
