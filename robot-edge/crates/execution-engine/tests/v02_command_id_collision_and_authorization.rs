//! V02: 同じキーで異なる操作内容、または異なる認可主体。
//! 対応要件: DR-10。対応不変条件: EX-01。
//! 合格条件: 内容衝突を拒否する。別主体の結果を開示しない。
//!
//! 重複排除キーは principal・ownership_generation・command_id の組([ADR 0061](
//! ../../../../docs/adr/0061-drone-execution-contract.md)、[ADR 0062](
//! ../../../../docs/adr/0062-drone-communication-contract.md) CM-02)。「別の認可主体」の解釈は
//! 本実装の選択であり、PRの疑問点に記録する。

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
        SimFlightControl::new(Script::SucceedAfter(100)), // 完了させない(枠を占有したままにする)
    )
    .unwrap();
    engine.authorize_principal("owner-1", 1);
    engine.authorize_principal("owner-2", 1);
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
        .apply_routine_version(RoutineDefinition {
            routine_id: "r2".into(),
            version: 1,
            actions: vec![navigate("bedroom")],
            disabled: false,
            scheduled_for: None,
        })
        .unwrap();
    engine
}

#[test]
fn same_key_different_content_is_rejected_as_conflict() {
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
    let job_id = match first {
        CommandOutcome::Started { job_id } => job_id,
        other => panic!("1回目は受理されるべき: {other:?}"),
    };

    // 同じ命令ID・同じ主体だが、操作内容が異なる(別のRoutineを指す)。
    let second = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r2".into(),
            },
        })
        .unwrap();
    assert_eq!(
        second,
        CommandOutcome::Rejected {
            reason: RejectReason::ContentConflict
        }
    );

    // 衝突後も、元の命令IDでの正しい再送(同じ内容)は既存結果を返す。記録は上書きされていない。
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
    assert_eq!(replay, CommandOutcome::Started { job_id });
    assert_eq!(engine.jobs_count(), 1, "衝突した要求はJobを生成しない");
}

#[test]
fn revoked_principal_cannot_read_back_previous_result() {
    let mut engine = build_engine();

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
    assert!(matches!(outcome, CommandOutcome::Started { .. }));

    engine.revoke_principal("owner-1");

    // 同一主体・同一命令ID・同一内容の再送でも、認可は毎回確認する。
    // キャッシュされた"Started"結果を、失効後に開示してはならない。
    let after_revoke = engine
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
        after_revoke,
        CommandOutcome::Rejected {
            reason: RejectReason::NotAuthorized
        },
        "失効した主体には、以前の実行結果も開示してはならない"
    );
}

#[test]
fn same_command_id_used_independently_by_a_different_principal_is_not_a_collision() {
    // 重複排除キーに認可主体を含めるため、別の主体が同じcommand_id文字列を独立に使うのは
    // 「衝突」ではなく別のキーとして扱う。これは本ADRが明示していない選択であり、PRの疑問点に記録する。
    let mut engine = build_engine();

    let owner1_outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "shared-id".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert!(matches!(owner1_outcome, CommandOutcome::Started { .. }));

    // owner-2の要求は、枠が既にowner-1のJobで占有されているため競合により拒否されるが、
    // それは「NotAuthorized」や「ContentConflict」ではなく「Busy」であるべき
    // (= 認可自体は別キーとして独立に評価された)。
    let owner2_outcome = engine
        .submit(SubmitCommand {
            principal: "owner-2".into(),
            ownership_generation: 1,
            command_id: "shared-id".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r2".into(),
            },
        })
        .unwrap();
    assert_eq!(
        owner2_outcome,
        CommandOutcome::Rejected {
            reason: RejectReason::Busy
        }
    );
}

#[test]
fn principal_and_command_id_concatenation_does_not_collide_across_fields() {
    // P1-5の退行防止テスト。重複排除キーがかつて文字列結合("{principal}|{gen}|{command_id}")
    // だった頃は、principal="a"・command_id="b|1|c" と principal="a|1|b"・command_id="c"
    // (いずれもownership_generation=1)が同じ文字列"a|1|b|1|c"に結合され、無関係な2件の命令が
    // 衝突していた。現在はフィールドごとの一致で判定するため、この2件は独立に扱われる。
    let mut engine = build_engine();
    engine.authorize_principal("a", 1);
    engine.authorize_principal("a|1|b", 1);

    let first = engine
        .submit(SubmitCommand {
            principal: "a".into(),
            ownership_generation: 1,
            command_id: "b|1|c".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r1".into(),
            },
        })
        .unwrap();
    assert!(matches!(first, CommandOutcome::Started { .. }));

    let second = engine
        .submit(SubmitCommand {
            principal: "a|1|b".into(),
            ownership_generation: 1,
            command_id: "c".into(),
            kind: RequestKind::ExecuteRoutine {
                routine_id: "r2".into(),
            },
        })
        .unwrap();
    // 文字列結合キーが衝突していた旧実装では、kindの不一致からContentConflictを返していた。
    // 正しくは完全に独立な命令であり、実行枠が先の命令で占有されているためBusyになる。
    assert_eq!(
        second,
        CommandOutcome::Rejected {
            reason: RejectReason::Busy
        },
        "別フィールドの組み合わせによる重複排除キーの衝突があってはならない"
    );
}
