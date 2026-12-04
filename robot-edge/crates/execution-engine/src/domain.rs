//! [ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の概念表(Routine/Command/Occurrence/
//! Job/Action試行/ExecutionHistory)をRustの型として表す。ADRは提案段階であり、ここでの型の形は
//! 本クレートの実装上の選択である。確定した契約ではない。

use crate::clock::Tick;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub type RoutineId = String;
pub type CommandId = String;
pub type PrincipalId = String;
pub type JobId = String;
pub type OwnershipGeneration = u64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Navigate { destination: String },
    Speak { text_code: String },
    Wait { seconds: u64 },
}

/// 利用者が保存した版付きのRoutine定義。クラウドが正本([ADR 0061](../../../docs/adr/0061-drone-execution-contract.md))。
/// 本クレートはクラウドそのものを持たず、実機側が保持する「適用済みの最新版」のみを表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineDefinition {
    pub routine_id: RoutineId,
    pub version: u64,
    pub actions: Vec<Action>,
    /// 無効化・削除済み(SY-01)。trueの場合、新規実行の対象にしない。
    pub disabled: bool,
    /// 時間Trigerの発火予定(TR-01: 初期はRoutineにつき1つを想定)。
    pub scheduled_for: Option<Tick>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Automatic,
    /// お試し実行(V13)も暫定的にこの優先度として扱う。ADRは優先度を明記していないため、
    /// この割り当ては本クレートの選択であり確定した仕様ではない(PRの疑問点を参照)。
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestKind {
    ExecuteRoutine {
        routine_id: RoutineId,
    },
    /// 保存前の試行(EX-07)。保存済み定義を変更しない。
    ExecuteTrial {
        actions: Vec<Action>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Running,
    Completed,
    Failed,
    /// より高い優先度の要求に中断された(確定仕様ではなく本実装の内部状態)。
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionAttemptStatus {
    IntentRecorded,
    OutcomeUnknown,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub job_id: JobId,
    pub routine_id: Option<RoutineId>,
    pub routine_version: Option<u64>,
    pub actions: Vec<Action>,
    pub priority: Priority,
    pub status: JobStatus,
    pub current_action_index: usize,
    pub attempt_status: ActionAttemptStatus,
    pub handle: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    NotAuthorized,
    ContentConflict,
    RoutineDisabled,
    RoutineNotFound,
    /// 実行枠が同一以上の優先度の実行で占有されている。
    Busy,
    /// より高い優先度の要求だったが、現在の実行の中断が確認できなかった。
    InterruptionNotConfirmed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandOutcome {
    Started { job_id: JobId },
    Rejected { reason: RejectReason },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandRecord {
    pub principal: PrincipalId,
    pub ownership_generation: OwnershipGeneration,
    pub command_id: CommandId,
    pub kind: RequestKind,
    pub outcome: CommandOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionHistoryEntry {
    pub job_id: JobId,
    pub status: JobStatus,
    pub observed_at_tick: Option<Tick>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Slot {
    #[default]
    Idle,
    Occupied {
        job_id: JobId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoreState {
    pub routines: HashMap<RoutineId, RoutineDefinition>,
    pub jobs: HashMap<JobId, Job>,
    /// 重複排除キー: "{principal}|{ownership_generation}|{command_id}"。
    /// (ADR 0061/[ADR 0062](../../../docs/adr/0062-drone-communication-contract.md) CM-02)
    pub commands: HashMap<String, CommandRecord>,
    /// 消費済みのOccurrenceキー: "{routine_id}@{scheduled_for}"(TR-01/02)。
    pub consumed_occurrences: HashSet<String>,
    pub history: Vec<ExecutionHistoryEntry>,
    pub slot: Slot,
    pub next_job_seq: u64,
    pub authorized_principals: HashSet<PrincipalId>,
    pub ownership_generation: OwnershipGeneration,
}

pub fn command_key(
    principal: &str,
    ownership_generation: OwnershipGeneration,
    command_id: &str,
) -> String {
    format!("{principal}|{ownership_generation}|{command_id}")
}

pub fn occurrence_key(routine_id: &str, scheduled_for: Tick) -> String {
    format!("{routine_id}@{scheduled_for}")
}
