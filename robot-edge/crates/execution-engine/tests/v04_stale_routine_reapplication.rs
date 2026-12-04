//! V04: 無効化・削除の後に旧版が到着する。
//! 対応要件: DR-05/11。対応不変条件: SY-01/02。
//! 合格条件: 旧版は適用されない。ACKと実機適用版が一致する。

mod support;

use execution_engine::{
    CommandOutcome, ExecutionEngine, MemoryStore, RejectReason, RequestKind, RoutineDefinition,
    SubmitCommand, VirtualClock,
};
use support::{navigate, Script, SimFlightControl};

fn build_engine() -> ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl> {
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(100)),
    )
    .unwrap();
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

#[test]
fn rejection_for_missing_routine_is_cached_and_not_overturned_by_a_later_definition() {
    // P1-5: 確定済みの拒否(RoutineNotFound)も記録し、状況が変わった後の同じ命令IDの
    // 再送で別の結果(Started)に変えてはならない(EX-01)。
    let mut engine = build_engine();

    let first = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert_eq!(
        first,
        CommandOutcome::Rejected {
            reason: RejectReason::RoutineNotFound
        }
    );

    // r1が後から作られる。
    engine.apply_routine_version(v1()).unwrap();

    let replay = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert_eq!(
        replay,
        CommandOutcome::Rejected {
            reason: RejectReason::RoutineNotFound
        },
        "確定済みの拒否は、後からRoutineが作られても再送で別の結果に変わってはならない"
    );
    assert_eq!(engine.jobs_count(), 0);
}

#[test]
fn in_flight_job_completes_with_its_frozen_actions_after_the_routine_is_disabled() {
    // SY-02: 進行中のJobは開始時点のactionsのスナップショットで完結し、
    // 無効化は新規開始だけを止める(既存の実行には影響しない)。
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(1)),
    )
    .unwrap();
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
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    let job_id = match outcome {
        CommandOutcome::Started { job_id } => job_id,
        other => panic!("受理されるはず: {other:?}"),
    };

    engine.tick().unwrap(); // 1番目の行動が成功し、2番目へ進む。
    assert_eq!(engine.job(&job_id).unwrap().current_action_index, 1);

    // 進行中に無効化(新しい版)が到着する。
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "r1".into(),
            version: 2,
            actions: vec![navigate("kitchen"), navigate("bedroom")],
            disabled: true,
            scheduled_for: None,
        })
        .unwrap();

    // 無効化の後も、進行中のJobは開始時点のactions(2番目の行動)をそのまま完了させる。
    engine.tick().unwrap();
    assert_eq!(
        engine.job(&job_id).unwrap().status,
        execution_engine::JobStatus::Completed,
        "進行中のJobは無効化の影響を受けず、開始時点のactionsで完結する(SY-02)"
    );

    // 無効化は新規開始だけを止める。
    let new_attempt = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-2".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert_eq!(
        new_attempt,
        CommandOutcome::Rejected {
            reason: RejectReason::RoutineDisabled
        }
    );
}
