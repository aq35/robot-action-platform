//! 優先6シナリオには含まれない補助テスト(P1-4への対応確認)。
//! `FileStore::load`は、保存先が存在しない場合の空状態と、存在するが破損している場合を
//! 区別する。破損を空状態へ化けさせて新規受付可能にしてはならない。

use execution_engine::{
    CommandOutcome, ExecutionEngine, FileStore, MemoryStore, RequestKind, Slot, SubmitCommand,
    VirtualClock,
};
use std::path::PathBuf;
use support::{navigate, FailingStore, Script, SimFlightControl};

mod support;

fn tmp_path(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/persistence-integrity-tmp");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn missing_file_initializes_as_empty_state() {
    let path = tmp_path("missing.json");
    let _ = std::fs::remove_file(&path);

    let engine = ExecutionEngine::new(
        execution_engine::VirtualClock::new(0),
        FileStore::new(&path),
        SimFlightControl::new(Script::SucceedAfter(1)),
    );
    assert!(
        engine.is_ok(),
        "保存先が存在しないだけなら、空の状態として正常に構築できる"
    );
    assert_eq!(engine.unwrap().jobs_count(), 0);
}

#[test]
fn corrupted_file_fails_construction_instead_of_silently_becoming_empty() {
    let path = tmp_path("corrupted.json");
    std::fs::write(&path, b"{ this is not valid json").unwrap();

    let result = ExecutionEngine::new(
        execution_engine::VirtualClock::new(0),
        FileStore::new(&path),
        SimFlightControl::new(Script::SucceedAfter(1)),
    );
    assert!(
        result.is_err(),
        "破損したデータを空の(=新規受付可能な)状態へ化けさせてはならない(P1-4)"
    );

    let _ = std::fs::remove_file(&path);
}

#[test]
fn persist_failure_before_any_physical_request_blocks_the_start_and_rolls_back() {
    // P1-1/EX-06: 意図(Job・実行枠)の保存は外部要求(begin_action)より先に行う。
    // この保存に失敗したら、外部へは一切要求せず、状態を呼び出し前へ戻す。
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        FailingStore::fail_on_nth_save(1),
        SimFlightControl::new(Script::SucceedAfter(1)),
    )
    .unwrap();
    engine.authorize_principal("owner-1", 1);

    let result = engine.submit(SubmitCommand {
        principal: "owner-1".into(),
        ownership_generation: 1,
        command_id: "cmd-1".into(),
        kind: RequestKind::ExecuteTrial {
            actions: vec![navigate("kitchen")],
        },
    });

    assert!(
        result.is_err(),
        "意図の保存に失敗した場合、新規動作の開始を報告してはならない(EX-06)"
    );
    assert_eq!(engine.jobs_count(), 0, "保存失敗後はJobを残してはならない");
    assert_eq!(
        engine.slot(),
        &Slot::Idle,
        "保存失敗後は実行枠占有を呼び出し前の状態へ戻す"
    );
    assert!(
        engine.flight_control().begin_calls.is_empty(),
        "保存に失敗した場合、外部(飛行制御)へ一切要求してはならない"
    );
}

#[test]
fn persist_failure_on_the_second_save_still_lets_the_already_started_job_proceed() {
    // 2回目以降(外部要求後)の保存失敗は、同一プロセス内での進行をブロックしない
    // (ベストエフォート。README既知の限界)。物理要求は既に発行済みのため後戻りできない。
    let mut engine = ExecutionEngine::new(
        VirtualClock::new(0),
        FailingStore::fail_on_nth_save(2),
        SimFlightControl::new(Script::SucceedAfter(1)),
    )
    .unwrap();
    engine.authorize_principal("owner-1", 1);

    let outcome = engine
        .submit(SubmitCommand {
            principal: "owner-1".into(),
            ownership_generation: 1,
            command_id: "cmd-1".into(),
            kind: RequestKind::ExecuteTrial {
                actions: vec![navigate("kitchen")],
            },
        })
        .unwrap();
    assert!(matches!(outcome, CommandOutcome::Started { .. }));
    assert_eq!(
        engine.flight_control().begin_calls.len(),
        1,
        "意図の保存(1回目)が成功していれば、外部要求は行われる"
    );
}

#[test]
fn memory_store_never_fails_to_load() {
    let engine = ExecutionEngine::new(
        execution_engine::VirtualClock::new(0),
        MemoryStore,
        SimFlightControl::new(Script::SucceedAfter(1)),
    );
    assert!(engine.is_ok());
}
