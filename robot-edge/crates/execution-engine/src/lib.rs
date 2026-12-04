//! ドローン行動実行エンジンの模擬実機検証基盤。
//!
//! [検証計画](../../../docs/architecture/drone-execution-verification.md)のStage Sのみを対象にする。
//! 実機・AWS・BLE/Wi-Fiの実装は持たない。ここでの実行エンジンのロジックは、将来実機向けの
//! バイナリに組み込む際にも同じものを再利用する想定で書かれている(模擬専用の裁定ロジックを複製しない)。
//!
//! 対象外・未検証事項は `robot-edge/README.md` を参照。

pub mod clock;
pub mod domain;
pub mod engine;
pub mod gateway;
pub mod persistence;
pub mod ports;

pub use clock::{Clock, ClockReading, Tick, VirtualClock};
pub use domain::{
    Action, ActionAttemptStatus, CommandOutcome, CommandRecord, ExecutionHistoryEntry, Job, JobId,
    JobStatus, OwnershipGeneration, PrincipalId, Priority, RejectReason, RequestKind,
    RoutineDefinition, RoutineId, SkippedOccurrence, SkippedReason, Slot, StoreState,
};
pub use engine::{EngineError, ExecutionEngine};
pub use gateway::{ApplyOutcome, SubmitCommand};
pub use persistence::{FileStore, MemoryStore, PersistError, PersistencePort};
pub use ports::{ActionHandle, ActionOutcome, FlightControlPort, InterruptOutcome};
