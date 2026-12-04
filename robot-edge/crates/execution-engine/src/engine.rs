//! 行動実行エンジン本体。[ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の
//! Command Gateway・実行エンジンの層を1つの型にまとめている
//! (検証基盤の指示「責務ごとに独立したプロセスやクレートを作る必要はない」に従った選択)。
//! このファイルは発火・実行・進行(tick駆動)を持つ。受付・認可・重複排除は`gateway.rs`にある。
//!
//! 重要な制約: このロジックは模擬飛行制御でも実機でも同じものを使う
//! ([検証計画](../../../docs/architecture/drone-execution-verification.md)
//! 「実行エンジンは実装対象と同じロジックを使う。模擬実機専用の裁定ロジックを複製しない」)。

use crate::clock::{Clock, ClockReading, Tick};
use crate::domain::*;
use crate::persistence::{PersistError, PersistencePort};
use crate::ports::FlightControlPort;

#[derive(Debug)]
pub enum EngineError {
    Persistence(PersistError),
}

pub struct ExecutionEngine<C: Clock, P: PersistencePort, F: FlightControlPort> {
    pub(crate) clock: C,
    pub(crate) persistence: P,
    pub(crate) flight_control: F,
    pub(crate) state: StoreState,
}

impl<C: Clock, P: PersistencePort, F: FlightControlPort> ExecutionEngine<C, P, F> {
    pub fn new(clock: C, persistence: P, flight_control: F) -> Self {
        let state = persistence.load();
        Self {
            clock,
            persistence,
            flight_control,
            state,
        }
    }

    /// 仮想時計を1歩進める。実行中Jobの観測結果の反映と、
    /// 時間Triggerの発火判定(時刻不明時は新規自動実行をブロックする、TR-02)を行う。
    pub fn tick(&mut self) -> Result<(), EngineError> {
        self.advance_running_job();
        if let ClockReading::Known(now) = self.clock.now() {
            self.fire_due_occurrences(now);
        }
        self.persistence
            .save(&self.state)
            .map_err(EngineError::Persistence)
    }

    fn fire_due_occurrences(&mut self, now: Tick) {
        let due: Vec<(RoutineId, u64, Tick, Vec<Action>)> = self
            .state
            .routines
            .values()
            .filter(|r| !r.disabled)
            .filter_map(|r| r.scheduled_for.map(|t| (r, t)))
            .filter(|(_, t)| *t <= now)
            .map(|(r, t)| (r.routine_id.clone(), r.version, t, r.actions.clone()))
            .collect();

        for (routine_id, version, scheduled_for, actions) in due {
            let key = occurrence_key(&routine_id, scheduled_for);
            if self.state.consumed_occurrences.contains(&key) {
                continue;
            }
            // Occurrence消費とJob生成(またはSKIPPED、すなわち未開始)を同じ呼び出し内で確定する(TR-02)。
            self.state.consumed_occurrences.insert(key);
            let _ = self.try_start_locked(
                Priority::Automatic,
                Some(routine_id),
                Some(version),
                actions,
            );
        }
    }

    pub(crate) fn try_start_locked(
        &mut self,
        priority: Priority,
        routine_id: Option<RoutineId>,
        routine_version: Option<u64>,
        actions: Vec<Action>,
    ) -> CommandOutcome {
        match self.state.slot.clone() {
            Slot::Idle => {
                let job_id = self.spawn_job(routine_id, routine_version, actions, priority);
                CommandOutcome::Started { job_id }
            }
            Slot::Occupied { job_id } => {
                let current_priority = match self.state.jobs.get(&job_id) {
                    Some(j) => j.priority,
                    None => {
                        // 実行枠が参照しているJobが見つからない: 内部不整合。安全側にIdle扱いはしない。
                        return CommandOutcome::Rejected {
                            reason: RejectReason::Busy,
                        };
                    }
                };
                if priority <= current_priority {
                    return CommandOutcome::Rejected {
                        reason: RejectReason::Busy,
                    };
                }
                // より高い優先度の要求。中断が確認されるまで次の競合動作は開始しない。
                let handle = self.state.jobs.get(&job_id).and_then(|j| j.handle);
                let confirmed = match handle {
                    Some(h) => {
                        matches!(
                            self.flight_control
                                .request_interrupt(crate::ports::ActionHandle(h)),
                            crate::ports::InterruptOutcome::Confirmed
                        )
                    }
                    None => false,
                };
                if !confirmed {
                    return CommandOutcome::Rejected {
                        reason: RejectReason::InterruptionNotConfirmed,
                    };
                }
                self.finalize_interrupted(&job_id);
                let new_job_id = self.spawn_job(routine_id, routine_version, actions, priority);
                CommandOutcome::Started { job_id: new_job_id }
            }
        }
    }

    fn spawn_job(
        &mut self,
        routine_id: Option<RoutineId>,
        routine_version: Option<u64>,
        actions: Vec<Action>,
        priority: Priority,
    ) -> JobId {
        let job_id = self.next_job_id();
        let mut job = Job {
            job_id: job_id.clone(),
            routine_id,
            routine_version,
            actions,
            priority,
            status: JobStatus::Running,
            current_action_index: 0,
            attempt_status: ActionAttemptStatus::IntentRecorded,
            handle: None,
        };
        Self::begin_current_action(&mut self.flight_control, &mut job);
        self.state.jobs.insert(job_id.clone(), job);
        self.state.slot = Slot::Occupied {
            job_id: job_id.clone(),
        };
        job_id
    }

    fn next_job_id(&mut self) -> JobId {
        self.state.next_job_seq += 1;
        format!("job-{}", self.state.next_job_seq)
    }

    /// Action試行の意図を記録してから外部(飛行制御)へ要求する順序を守る(EX-02)。
    /// 既知の限界: この順序はエンジン呼び出し内での順序であり、呼び出し内部での
    /// クラッシュ注入はこのラウンドでは検証していない(PRの疑問点を参照)。
    fn begin_current_action(flight_control: &mut F, job: &mut Job) {
        job.attempt_status = ActionAttemptStatus::IntentRecorded;
        let action = job.actions[job.current_action_index].clone();
        let handle = flight_control.begin_action(&action);
        job.handle = Some(handle.0);
        job.attempt_status = ActionAttemptStatus::OutcomeUnknown;
    }

    fn finalize_interrupted(&mut self, job_id: &str) {
        if let Some(job) = self.state.jobs.get_mut(job_id) {
            job.status = JobStatus::Interrupted;
        }
        self.push_history(job_id.to_string(), JobStatus::Interrupted);
    }

    fn push_history(&mut self, job_id: JobId, status: JobStatus) {
        let observed_at_tick = match self.clock.now() {
            ClockReading::Known(t) => Some(t),
            ClockReading::Unknown => None,
        };
        self.state.history.push(ExecutionHistoryEntry {
            job_id,
            status,
            observed_at_tick,
        });
    }

    fn advance_running_job(&mut self) {
        let job_id = match &self.state.slot {
            Slot::Occupied { job_id } => job_id.clone(),
            Slot::Idle => return,
        };
        let handle = match self.state.jobs.get(&job_id) {
            Some(j) if j.status == JobStatus::Running => j.handle,
            _ => return,
        };
        let handle = match handle {
            Some(h) => h,
            None => return,
        };
        let outcome = self
            .flight_control
            .poll_action(crate::ports::ActionHandle(handle));

        let advance = {
            let job = self.state.jobs.get_mut(&job_id).unwrap();
            match outcome {
                crate::ports::ActionOutcome::Pending => Advance::None,
                crate::ports::ActionOutcome::Unknown => {
                    job.attempt_status = ActionAttemptStatus::OutcomeUnknown;
                    Advance::None
                }
                crate::ports::ActionOutcome::Succeeded => {
                    job.attempt_status = ActionAttemptStatus::Succeeded;
                    job.current_action_index += 1;
                    if job.current_action_index >= job.actions.len() {
                        job.status = JobStatus::Completed;
                        Advance::Completed
                    } else {
                        Advance::Continue
                    }
                }
                crate::ports::ActionOutcome::Failed => {
                    job.attempt_status = ActionAttemptStatus::Failed;
                    job.status = JobStatus::Failed;
                    Advance::Failed
                }
            }
        };

        match advance {
            Advance::None => {}
            Advance::Continue => {
                let job = self.state.jobs.get_mut(&job_id).unwrap();
                Self::begin_current_action(&mut self.flight_control, job);
            }
            Advance::Completed => {
                self.state.slot = Slot::Idle;
                self.push_history(job_id, JobStatus::Completed);
            }
            Advance::Failed => {
                self.state.slot = Slot::Idle;
                self.push_history(job_id, JobStatus::Failed);
            }
        }
    }

    // --- 観測用(テスト・レポート向け) ---

    pub fn job(&self, job_id: &str) -> Option<&Job> {
        self.state.jobs.get(job_id)
    }

    pub fn jobs_count(&self) -> usize {
        self.state.jobs.len()
    }

    pub fn slot(&self) -> &Slot {
        &self.state.slot
    }

    pub fn routine(&self, routine_id: &str) -> Option<&RoutineDefinition> {
        self.state.routines.get(routine_id)
    }

    pub fn history(&self) -> &[ExecutionHistoryEntry] {
        &self.state.history
    }

    /// テスト・レポートが模擬飛行制御への呼び出し回数などを観測するための読み取り専用アクセサ。
    pub fn flight_control(&self) -> &F {
        &self.flight_control
    }

    /// テストが仮想時計を直接進める・巻き戻す・不明状態にするためのアクセサ。
    pub fn clock(&self) -> &C {
        &self.clock
    }
}

enum Advance {
    None,
    Continue,
    Completed,
    Failed,
}
