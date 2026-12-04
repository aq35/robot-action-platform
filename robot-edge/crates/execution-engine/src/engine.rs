//! 行動実行エンジン本体。[ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の
//! Command Gateway・実行エンジンの層を1つの型にまとめている
//! (検証基盤の指示「責務ごとに独立したプロセスやクレートを作る必要はない」に従った選択)。
//! このファイルは発火・実行・進行(tick駆動)を持つ。受付・認可・重複排除は`gateway.rs`にある。
//!
//! 重要な制約: このロジックは模擬飛行制御でも実機でも同じものを使う
//! ([検証計画](../../../docs/architecture/drone-execution-verification.md)
//! 「実行エンジンは実装対象と同じロジックを使う。模擬実機専用の裁定ロジックを複製しない」)。
//!
//! 永続化の順序(EX-02): Job・実行枠の占有という「意図」は、外部(飛行制御)への要求より
//! 必ず先に保存する。保存に失敗した場合は外部へ要求せず、状態を呼び出し前に戻す(EX-06)。
//! 外部要求の後の保存はベストエフォートであり、失敗してもプロセス内の進行は継続する
//! (既知の限界。README参照)。

use crate::clock::{Clock, ClockReading, Tick};
use crate::domain::*;
use crate::persistence::{PersistError, PersistencePort};
use crate::ports::{ActionHandle, ActionOutcome, FlightControlPort, InterruptOutcome};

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
    /// 読み込み障害(破損・権限エラー等)は空の状態へ化けさせず、構築そのものを失敗させる
    /// (レビュー指摘のP1-4。`PersistencePort::load`のドキュメントを参照)。
    pub fn new(clock: C, persistence: P, flight_control: F) -> Result<Self, EngineError> {
        let mut state = persistence.load().map_err(EngineError::Persistence)?;
        for job in state.jobs.values_mut() {
            if job.status == JobStatus::Running {
                // 再起動直後。模擬飛行制御(実機)側は新しい世代で、過去のhandleの意味を
                // 保証しない。そのまま通常進行(ポーリングでの前進)をさせてはならない
                // (EX-03/04。レビュー指摘のP1-3)。明示的な復旧要求と許可再確認を待つ。
                job.status = JobStatus::RecoveryRequired;
            }
        }
        Ok(Self {
            clock,
            persistence,
            flight_control,
            state,
        })
    }

    pub(crate) fn persist(&mut self) -> Result<(), EngineError> {
        self.persistence
            .save(&self.state)
            .map_err(EngineError::Persistence)
    }

    /// 仮想時計を1歩進める。実行中Jobの観測結果の反映と、
    /// 時間Triggerの発火判定(時刻不明時は新規自動実行をブロックする、TR-02)を行う。
    pub fn tick(&mut self) -> Result<(), EngineError> {
        self.advance_running_job()?;
        if let ClockReading::Known(now) = self.clock.now() {
            self.fire_due_occurrences(now)?;
        }
        Ok(())
    }

    /// 発火規則は暫定(P1-2): `scheduled_for == now`の厳密一致でのみ発火する。
    /// `scheduled_for < now`(時計不明等により観測できず既に過ぎた予定)は追いかけず、
    /// SKIPPEDとして消費する(TR-03「過去の発火を追いかけない」)。
    /// 実時間のtick粒度・許容遅延への対応は未決(検証計画が明記する範囲)。
    fn fire_due_occurrences(&mut self, now: Tick) -> Result<(), EngineError> {
        let mut due: Vec<(RoutineId, u64, Tick, Vec<Action>, bool)> = self
            .state
            .routines
            .values()
            .filter(|r| !r.disabled)
            .filter_map(|r| r.scheduled_for.map(|t| (r, t)))
            .filter(|(_, t)| *t <= now)
            .map(|(r, t)| {
                (
                    r.routine_id.clone(),
                    r.version,
                    t,
                    r.actions.clone(),
                    t == now,
                )
            })
            .collect();
        // HashMapの反復順は不定。複数Routineが同一tickで競合する場合の試験上の裁定順を
        // routine_idで固定する(再現性のため。製品での裁定順は未決、レビュー指摘のP2)。
        due.sort_by(|a, b| a.0.cmp(&b.0));

        for (routine_id, version, scheduled_for, actions, on_time) in due {
            let occ_key = (routine_id.clone(), scheduled_for);
            if self.state.consumed_occurrences.contains(&occ_key) {
                continue;
            }
            // Occurrence消費とJob生成(またはSKIPPED)を同じ呼び出し内で確定する(TR-02)。
            self.state.consumed_occurrences.insert(occ_key);

            if !on_time {
                self.state.skipped_occurrences.push(SkippedOccurrence {
                    routine_id,
                    scheduled_for,
                    reason: SkippedReason::Missed,
                });
                self.persist()?;
                continue;
            }

            match self.try_start_locked(
                Priority::Automatic,
                Some(routine_id.clone()),
                Some(version),
                actions,
            )? {
                CommandOutcome::Started { .. } => {}
                CommandOutcome::Rejected { reason } => {
                    self.state.skipped_occurrences.push(SkippedOccurrence {
                        routine_id,
                        scheduled_for,
                        reason: SkippedReason::Rejected(reason),
                    });
                    self.persist()?;
                }
            }
        }
        Ok(())
    }

    /// `priority`は呼び出し元が自由に指定できる値ではない。外部からの`submit`は常にManualを渡し、
    /// Automaticは`fire_due_occurrences`だけが渡す(レビュー指摘: 優先度は信頼境界内で導出する)。
    pub(crate) fn try_start_locked(
        &mut self,
        priority: Priority,
        routine_id: Option<RoutineId>,
        routine_version: Option<u64>,
        actions: Vec<Action>,
    ) -> Result<CommandOutcome, EngineError> {
        // 副作用(外部要求)の前に、空の行動列を明示的に拒否する(P1-6: 開始後のpanicを防ぐ)。
        if actions.is_empty() {
            return Ok(CommandOutcome::Rejected {
                reason: RejectReason::EmptyActionList,
            });
        }

        match self.state.slot.clone() {
            Slot::Idle => {
                let job_id =
                    self.spawn_job(routine_id, routine_version, actions, priority, Slot::Idle)?;
                Ok(CommandOutcome::Started { job_id })
            }
            Slot::Occupied { job_id } => {
                let current = match self.state.jobs.get(&job_id) {
                    Some(j) => j.clone(),
                    None => {
                        // 実行枠が参照しているJobが見つからない: 内部不整合。安全側に倒す。
                        return Ok(CommandOutcome::Rejected {
                            reason: RejectReason::Busy,
                        });
                    }
                };
                if current.status == JobStatus::RecoveryRequired {
                    // 再起動直後または中断結果不明。物理状態が確認できるまで新規競合動作も
                    // 開始しない(P1-3/P1-7。既存Jobへの中断要求自体も試みない)。
                    return Ok(CommandOutcome::Rejected {
                        reason: RejectReason::RecoveryRequired,
                    });
                }
                if priority <= current.priority {
                    return Ok(CommandOutcome::Rejected {
                        reason: RejectReason::Busy,
                    });
                }
                // より高い優先度の要求。中断が確認されるまで次の競合動作は開始しない。
                let interrupt_outcome = match current.handle {
                    Some(h) => self.flight_control.request_interrupt(ActionHandle(h)),
                    None => InterruptOutcome::Unknown,
                };
                match interrupt_outcome {
                    InterruptOutcome::Confirmed => {
                        self.finalize_interrupted(&job_id);
                        let new_job_id = self.spawn_job(
                            routine_id,
                            routine_version,
                            actions,
                            priority,
                            Slot::Idle,
                        )?;
                        Ok(CommandOutcome::Started { job_id: new_job_id })
                    }
                    InterruptOutcome::NotConfirmed => {
                        // 明示的に「中断していない」と分かる。既存Jobは通常のRunningのまま。
                        Ok(CommandOutcome::Rejected {
                            reason: RejectReason::InterruptionNotConfirmed,
                        })
                    }
                    InterruptOutcome::Unknown => {
                        // 中断できたかどうか分からない。安全側に倒し、既存Jobを復旧待ちにする
                        // (P1-7: Unknownを「中断していない」と確定視して通常進行させない)。
                        self.mark_recovery_required(&job_id);
                        self.persist()?;
                        Ok(CommandOutcome::Rejected {
                            reason: RejectReason::InterruptionNotConfirmed,
                        })
                    }
                }
            }
        }
    }

    fn spawn_job(
        &mut self,
        routine_id: Option<RoutineId>,
        routine_version: Option<u64>,
        actions: Vec<Action>,
        priority: Priority,
        fallback_slot: Slot,
    ) -> Result<JobId, EngineError> {
        let job_id = self.next_job_id();
        let job = Job {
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
        self.state.jobs.insert(job_id.clone(), job);
        self.state.slot = Slot::Occupied {
            job_id: job_id.clone(),
        };

        // 意図(Job・実行枠の占有)を外部要求より先に保存する(EX-02)。失敗したら外部へは
        // 一切要求せず、状態を呼び出し前に戻す(EX-06: 保存失敗時は新規動作を開始しない)。
        if let Err(e) = self.persist() {
            self.state.jobs.remove(&job_id);
            self.state.slot = fallback_slot;
            return Err(e);
        }

        let job = self.state.jobs.get_mut(&job_id).unwrap();
        Self::begin_current_action(&mut self.flight_control, job);
        // 外部要求後の保存はベストエフォート。既に物理要求を発行済みのため後戻りはできない。
        let _ = self.persist();

        Ok(job_id)
    }

    fn next_job_id(&mut self) -> JobId {
        self.state.next_job_seq += 1;
        format!("job-{}", self.state.next_job_seq)
    }

    /// Action試行の意図を記録してから外部(飛行制御)へ要求する(EX-02)。
    /// 呼び出し元が`actions`が空でないことを保証する(P1-6。空ならここに到達しない)。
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

    fn mark_recovery_required(&mut self, job_id: &str) {
        if let Some(job) = self.state.jobs.get_mut(job_id) {
            job.status = JobStatus::RecoveryRequired;
        }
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

    /// `RecoveryRequired`・`Interrupted`・終端状態のJobはここでポーリングしない
    /// (P1-3/P1-7: 不確かな物理状態のまま通常進行させない)。
    fn advance_running_job(&mut self) -> Result<(), EngineError> {
        let job_id = match &self.state.slot {
            Slot::Occupied { job_id } => job_id.clone(),
            Slot::Idle => return Ok(()),
        };
        let handle = match self.state.jobs.get(&job_id) {
            Some(j) if j.status == JobStatus::Running => j.handle,
            _ => return Ok(()),
        };
        let handle = match handle {
            Some(h) => h,
            None => return Ok(()),
        };
        let outcome = self.flight_control.poll_action(ActionHandle(handle));

        let advance = {
            let job = self.state.jobs.get_mut(&job_id).unwrap();
            match outcome {
                ActionOutcome::Pending => Advance::None,
                ActionOutcome::Unknown => {
                    job.attempt_status = ActionAttemptStatus::OutcomeUnknown;
                    Advance::None
                }
                ActionOutcome::Succeeded => {
                    job.attempt_status = ActionAttemptStatus::Succeeded;
                    job.current_action_index += 1;
                    if job.current_action_index >= job.actions.len() {
                        job.status = JobStatus::Completed;
                        Advance::Completed
                    } else {
                        Advance::Continue
                    }
                }
                ActionOutcome::Failed => {
                    job.attempt_status = ActionAttemptStatus::Failed;
                    job.status = JobStatus::Failed;
                    Advance::Failed
                }
            }
        };

        match advance {
            Advance::None => self.persist(),
            Advance::Continue => {
                // 次の行動を要求する前に、1つ前の行動の成功という事実を先に保存する(EX-02)。
                self.persist()?;
                let job = self.state.jobs.get_mut(&job_id).unwrap();
                Self::begin_current_action(&mut self.flight_control, job);
                let _ = self.persist(); // 外部要求後はベストエフォート(spawn_jobと同様)。
                Ok(())
            }
            Advance::Completed => {
                self.state.slot = Slot::Idle;
                self.push_history(job_id, JobStatus::Completed);
                self.persist()
            }
            Advance::Failed => {
                self.state.slot = Slot::Idle;
                self.push_history(job_id, JobStatus::Failed);
                self.persist()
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

    pub fn skipped_occurrences(&self) -> &[SkippedOccurrence] {
        &self.state.skipped_occurrences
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
