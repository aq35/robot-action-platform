//! [ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の概念表(Routine/Command/Occurrence/
//! Job/Action試行/ExecutionHistory)をRustの型として表す。ADRは提案段階であり、ここでの型の形は
//! 本クレートの実装上の選択である。確定した契約ではない。
//!
//! 本クレートの`StoreState`1つが1台の実機のローカル状態を表す(機体IDを持たない)。
//! 複数機体を1つのStoreで扱う構成は対象外(レビュー指摘により明示)。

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
    /// 進行中のJobは実行開始時点のactionsのスナップショットを持つため、この値は影響しない(SY-02)。
    pub disabled: bool,
    /// 時間Trigerの発火予定(TR-01: 初期はRoutineにつき1つを想定)。
    pub scheduled_for: Option<Tick>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Automatic,
    /// 利用者の手動操作(呼び寄せ・お試し実行)。PRDの競合ルール
    /// ([docs/prd/schedule-robot-fleet-conflict-and-failure.md](../../../docs/prd/schedule-robot-fleet-conflict-and-failure.md))
    /// の優先順位2で、手動操作とお試し実行は同じ階層として既に決定済み。
    Manual,
}

/// この値は呼び出し元が指定できない。`submit`は常にManualとして扱い、Automaticは
/// Occurrence発火(`fire_due_occurrences`)の内部でのみ使う(レビュー指摘: 優先度を信頼境界内で導出する)。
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
    /// より高い優先度の要求に中断が確認された上で中断された(確定仕様ではなく本実装の内部状態)。
    Interrupted,
    /// 中断結果が不明、または再起動直後で物理状態を確認できていない(EX-03/04)。
    /// この状態の間、通常進行(ポーリングでの前進)も新規の競合動作もブロックする。
    /// 「物理的に再利用可能」であることの証明にはならない(安全制御の実装は対象外)。
    RecoveryRequired,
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
    /// 行動の列が空(副作用の前に拒否する。開始後にpanicさせない)。
    EmptyActionList,
    /// 実行枠が同一以上の優先度の実行で占有されている。
    Busy,
    /// より高い優先度の要求だったが、現在の実行の中断が確認できなかった
    /// (明示的な未確認。中断は起きていないと判断できる)。
    InterruptionNotConfirmed,
    /// 実行枠が`RecoveryRequired`(再起動直後または中断結果不明)のJobに占有されており、
    /// 物理状態が確認できるまで新規の競合動作を開始できない。
    RecoveryRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandOutcome {
    Started { job_id: JobId },
    Rejected { reason: RejectReason },
}

/// 重複排除キーは principal・ownership_generation・command_id の組の**値の一致**で判定する
/// (文字列結合によるキーではない。別々のフィールドが結合時に衝突しうるため、[ADR 0061](
/// ../../../docs/adr/0061-drone-execution-contract.md)のCM-02が言う3要素をそのまま構造体で保持する)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandRecord {
    pub principal: PrincipalId,
    pub ownership_generation: OwnershipGeneration,
    pub command_id: CommandId,
    pub kind: RequestKind,
    pub outcome: CommandOutcome,
}

impl CommandRecord {
    pub fn matches_key(
        &self,
        principal: &str,
        ownership_generation: OwnershipGeneration,
        command_id: &str,
    ) -> bool {
        self.principal == principal
            && self.ownership_generation == ownership_generation
            && self.command_id == command_id
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionHistoryEntry {
    pub job_id: JobId,
    pub status: JobStatus,
    pub observed_at_tick: Option<Tick>,
}

/// 発火機会はあったがJobを生成しなかった記録(時刻が過ぎて見送った、または競合で敗れた)。
/// P2改善: 消費したが未開始のOccurrenceの理由を残す。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedOccurrence {
    pub routine_id: RoutineId,
    pub scheduled_for: Tick,
    pub reason: SkippedReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkippedReason {
    /// 時計不明や観測の欠落により、発火予定の瞬間を観測できなかった(過去の発火を追いかけない、TR-03)。
    Missed,
    /// 発火を試みたが、実行枠の競合などで開始できなかった。
    Rejected(RejectReason),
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
    /// 線形探索で重複排除キー(principal・ownership_generation・command_id)の一致を判定する。
    /// 本クレートの想定規模では十分であり、文字列結合キーの衝突リスクを避ける(レビュー指摘)。
    pub commands: Vec<CommandRecord>,
    /// 消費済みのOccurrence: (routine_id, scheduled_for)の組(TR-01/02)。
    pub consumed_occurrences: HashSet<(RoutineId, Tick)>,
    pub skipped_occurrences: Vec<SkippedOccurrence>,
    pub history: Vec<ExecutionHistoryEntry>,
    pub slot: Slot,
    pub next_job_seq: u64,
    pub authorized_principals: HashSet<PrincipalId>,
    pub ownership_generation: OwnershipGeneration,
}
