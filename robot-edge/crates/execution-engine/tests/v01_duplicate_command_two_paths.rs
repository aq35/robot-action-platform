//! V01: 同一命令を両経路(模擬クラウド・模擬スマホ)から同時に送る。
//! 対応要件: DR-06/07/10。対応不変条件: EX-01。
//! 合格条件: Jobは1件。外部要求(模擬飛行制御への要求)は重複しない。
//!
//! 「両経路」は、本検証基盤では同じ共通命令受付(`ExecutionEngine::submit`)への
//! 2回の呼び出しとして表す。経路そのもの(ネットワーク接続)は検証範囲外([ADR 0062](
//! ../../../../docs/adr/0062-drone-communication-contract.md) CM-01)。

mod support;

use execution_engine::{
    ExecutionEngine, MemoryStore, Priority, RequestKind, RoutineDefinition, Slot, SubmitCommand,
    VirtualClock,
};
use support::{one_shot_action, Script, SimFlightControl};

fn build_engine() -> ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl> {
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
            actions: vec![one_shot_action()],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();
    engine
}

fn submit_cmd_1(
    engine: &mut ExecutionEngine<VirtualClock, MemoryStore, SimFlightControl>,
) -> execution_engine::CommandOutcome {
    engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap()
}

#[test]
fn same_command_via_two_paths_yields_exactly_one_job() {
    let mut engine = build_engine();

    // 模擬クラウド経由の送信。
    let via_cloud = submit_cmd_1(&mut engine);
    // 模擬スマホ(直接)経由の、同一命令IDの再送。
    let via_phone = submit_cmd_1(&mut engine);

    let job_id = match via_cloud {
        execution_engine::CommandOutcome::Started { job_id } => job_id,
        other => panic!("1回目は受理されるべき: {other:?}"),
    };
    assert_eq!(
        via_phone,
        execution_engine::CommandOutcome::Started {
            job_id: job_id.clone()
        },
        "再送は同一の既存結果を返すべきで、新しいJobを生成してはならない"
    );
    assert_eq!(engine.jobs_count(), 1, "Jobは1件のみ");
    assert_eq!(
        engine.flight_control().begin_calls.len(),
        1,
        "実機への実行要求(begin_action)は重複して送られてはならない"
    );
    assert_eq!(
        engine.slot(),
        &Slot::Occupied { job_id },
        "実行枠は該当Jobで占有されたままである"
    );
}

/// 不変条件を破る反例: 重複排除キーに命令IDを含めない(=常に新規とみなす)実装であれば、
/// 2回のJobが生成されてしまう。この動作を模すため、意図的に異なるcommand_idで送った場合は
/// 正しく2件のJobになることを確認し、上の「同一IDなら1件」という結果が
/// 「常に1件にまとめる」という誤った実装ではないことを示す。
#[test]
fn different_command_ids_are_not_merged() {
    let mut engine = build_engine();

    let first = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-a".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert!(matches!(
        first,
        execution_engine::CommandOutcome::Started { .. }
    ));

    // 1件目の実行枠がまだ占有中のため、異なる命令IDの2件目は(V06が検証する競合規則により)拒否される。
    // ここではJobが「無条件に1件へ統合される」という誤りではなく、重複排除キーの一致判定が
    // 実際に効いていることだけを確認する(枠が空であれば2件目のJobが生成されることはV13等で別途確認する)。
    let second = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-b".into(),
            priority: Priority::Manual,
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert_eq!(
        second,
        execution_engine::CommandOutcome::Rejected {
            reason: execution_engine::RejectReason::Busy
        }
    );
    assert_eq!(engine.jobs_count(), 1);
}
