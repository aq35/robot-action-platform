//! V06: 自動・手動の競合(ロボット自身の必須動作との競合は本ラウンドの対象外。PRの疑問点に記録する)。
//! 対応要件: DR-04/08/09。対応不変条件: EX-01/07。
//! 合格条件: 同時実行枠は1つ。中断が未確認の状態で次の競合動作を開始しない。

mod support;

use execution_engine::{
    CommandOutcome, ExecutionEngine, InterruptOutcome, JobStatus, MemoryStore, Priority,
    RejectReason, RequestKind, RoutineDefinition, Slot, SubmitCommand, VirtualClock,
};
use support::{navigate, Script, SimFlightControl};

type Engine = ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl>;

fn build_engine_with_running_automatic_job(flight_control: SimFlightControl) -> (Engine, String) {
    let mut engine =
        ExecutionEngine::new(VirtualClock::new(0), MemoryStore, flight_control).unwrap();
    engine.authorize_principal("owner-1", 1);
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "auto-routine".into(),
            version: 1,
            actions: vec![navigate("living-room")],
            disabled: false,
            scheduled_for: Some(0),
        })
        .unwrap();
    engine
        .apply_routine_version(RoutineDefinition {
            routine_id: "manual-routine".into(),
            version: 1,
            actions: vec![navigate("entrance")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();

    engine.tick().unwrap(); // 自動実行がtick=0で発火し、実行枠を占有する(SucceedAfterが大きいため完了しない)。
    assert_eq!(engine.jobs_count(), 1);
    let job_id = match engine.slot().clone() {
        Slot::Occupied { job_id } => job_id,
        Slot::Idle => panic!("自動実行のJobが実行枠を占有しているはず"),
    };
    assert_eq!(engine.job(&job_id).unwrap().priority, Priority::Automatic);
    (engine, job_id)
}

fn submit_manual(engine: &mut Engine, command_id: &str) -> CommandOutcome {
    engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: command_id.into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "manual-routine".into(),
            },
        })
        .unwrap()
}

#[test]
fn higher_priority_request_starts_only_after_interruption_is_confirmed() {
    // SimFlightControlは既定でConfirmedを返す。
    let (mut engine, automatic_job_id) =
        build_engine_with_running_automatic_job(SimFlightControl::new(Script::SucceedAfter(100)));

    let outcome = submit_manual(&mut engine, "cmd-manual-1");
    let manual_job_id = match outcome {
        CommandOutcome::Started { job_id } => job_id,
        other => panic!("中断がConfirmedのため受理されるはず: {other:?}"),
    };

    assert_eq!(engine.jobs_count(), 2);
    assert_eq!(
        engine.job(&automatic_job_id).unwrap().status,
        JobStatus::Interrupted,
        "中断が確認されたため、元の自動実行Jobは中断状態になる"
    );
    assert_eq!(
        engine.slot(),
        &Slot::Occupied {
            job_id: manual_job_id
        },
        "実行枠は新しい(手動の)Jobに引き継がれる"
    );
}

#[test]
fn interruption_not_confirmed_keeps_current_job_running_and_does_not_start_competitor() {
    let mut flight_control = SimFlightControl::new(Script::SucceedAfter(100));
    flight_control.queue_interrupt_outcome(InterruptOutcome::NotConfirmed);
    let (mut engine, automatic_job_id) = build_engine_with_running_automatic_job(flight_control);

    let outcome = submit_manual(&mut engine, "cmd-manual-1");
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::InterruptionNotConfirmed
        },
        "中断が確認できない場合、より高い優先度の要求を実行してはならない"
    );
    assert_eq!(engine.jobs_count(), 1, "新しいJobを開始してはならない");
    assert_eq!(
        engine.job(&automatic_job_id).unwrap().status,
        JobStatus::Running,
        "元のJobは中断未確認のまま実行中として残る"
    );
    assert_eq!(
        engine.slot(),
        &Slot::Occupied {
            job_id: automatic_job_id
        }
    );
}

#[test]
fn interruption_outcome_unknown_also_blocks_the_competing_request() {
    let mut flight_control = SimFlightControl::new(Script::SucceedAfter(100));
    flight_control.queue_interrupt_outcome(InterruptOutcome::Unknown);
    let (mut engine, automatic_job_id) = build_engine_with_running_automatic_job(flight_control);

    let outcome = submit_manual(&mut engine, "cmd-manual-1");
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::InterruptionNotConfirmed
        },
        "中断結果が不明な場合、新しい実行を開始してはならない"
    );
    assert_eq!(engine.jobs_count(), 1);
    // 中断結果Unknownは「中断していない」と確定視できない。安全側に倒し、既存Jobを
    // RecoveryRequiredにして通常進行(ポーリングでの前進)もブロックする(P1-7)。
    assert_eq!(
        engine.job(&automatic_job_id).unwrap().status,
        JobStatus::RecoveryRequired,
        "中断結果不明の既存Jobは、物理状態を再確認するまでRecoveryRequiredにする"
    );

    // RecoveryRequiredになった後は、別の新規要求(優先度を問わず)もブロックされる。
    let second = submit_manual(&mut engine, "cmd-manual-2");
    assert_eq!(
        second,
        CommandOutcome::Rejected {
            reason: RejectReason::RecoveryRequired
        },
        "RecoveryRequiredの間は新規の競合動作も開始しない"
    );
    assert_eq!(
        engine.jobs_count(),
        1,
        "RecoveryRequiredの間に新規Jobを作らない"
    );
}

#[test]
fn same_priority_competitor_is_rejected_without_starting_a_third_job() {
    let (mut engine, _automatic_job_id) =
        build_engine_with_running_automatic_job(SimFlightControl::new(Script::SucceedAfter(100)));

    let first = submit_manual(&mut engine, "cmd-manual-1");
    let manual_job_id = match first {
        CommandOutcome::Started { job_id } => job_id,
        other => panic!("1件目の手動要求は受理されるはず: {other:?}"),
    };

    // 同一優先度(Manual)どうしの2件目の競合。
    let second = submit_manual(&mut engine, "cmd-manual-2");
    assert_eq!(
        second,
        CommandOutcome::Rejected {
            reason: RejectReason::Busy
        },
        "同順位の後続要求は拒否する(本実装の選択。中断を試みず即時拒否する。PRの疑問点に記録する)"
    );
    assert_eq!(engine.jobs_count(), 2, "3件目のJobは生成されない");
    assert_eq!(
        engine.slot(),
        &Slot::Occupied {
            job_id: manual_job_id
        }
    );
}
