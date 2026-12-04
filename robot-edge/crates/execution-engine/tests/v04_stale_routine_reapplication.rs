//! V04: 無効化・削除の後に旧版が到着する。
//! 対応要件: DR-05/11。対応不変条件: SY-01/02。
//! 合格条件: 旧版は適用されない。ACKと実機適用版が一致する。

mod support;

use execution_engine::{
    CommandOutcome, ExecutionEngine, MemoryStore, Priority, RejectReason, RequestKind,
    RoutineDefinition, SubmitCommand, VirtualClock,
};
use support::{navigate, Script, SimFlightControl};

fn build_engine() -> ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl> {
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(100)),
    );
    engine.authorize_principal("owner-1", 1);
    engine
}

fn v1() -> RoutineDefinition {
    RoutineDefinition {
        routine_id: "r1".into(),
        version: 1,
        actions: vec![navigate("kitchen")],
        disabled: false,
        scheduled_for: None,
    }
}

fn v2_disabled() -> RoutineDefinition {
    RoutineDefinition {
        routine_id: "r1".into(),
        version: 2,
        actions: vec![navigate("kitchen")],
        disabled: true,
        scheduled_for: None,
    }
}

#[test]
fn stale_version_arriving_after_disable_is_not_applied() {
    let mut engine = build_engine();

    let applied_v1 = engine.apply_routine_version(v1()).unwrap();
    assert_eq!(applied_v1.applied_version, 1);

    let applied_v2 = engine.apply_routine_version(v2_disabled()).unwrap();
    assert_eq!(applied_v2.applied_version, 2);

    // 遅延していたv1の再送(すでにv2で無効化された後に到着する)。
    let applied_stale = engine.apply_routine_version(v1()).unwrap();
    assert_eq!(
        applied_stale.applied_version, 2,
        "ACKは実機に実際に適用されている版(v2)と一致するべきで、到着した旧版(v1)を示してはならない"
    );
    assert!(
        engine.routine("r1").unwrap().disabled,
        "旧版の再到着で無効化状態が復活してはならない"
    );
    assert_eq!(engine.routine("r1").unwrap().version, 2);
}

#[test]
fn disabled_routine_rejects_new_manual_execution() {
    let mut engine = build_engine();
    engine.apply_routine_version(v1()).unwrap();
    engine.apply_routine_version(v2_disabled()).unwrap();
    // 遅延した旧版の再送(無効化を迂回しようとする状況を模す)。
    engine.apply_routine_version(v1()).unwrap();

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
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::RoutineDisabled
        },
        "無効化・削除済みの定義は新規実行の対象にならない(DR-05)"
    );
    assert_eq!(engine.jobs_count(), 0);
}
