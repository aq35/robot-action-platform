//! 共通命令受付(Command Gateway)。[ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の
//! 認可・重複排除・内容衝突の判定を持つ。経路(クラウド/直接)は呼び出し元が模擬クラウド・模擬スマホの
//! どちらであるかだけの違いであり、ここでは区別しない
//! ([ADR 0062](../../../docs/adr/0062-drone-communication-contract.md) CM-02: 経路は重複排除キーに含めない)。

use crate::clock::Clock;
use crate::domain::*;
use crate::engine::{EngineError, ExecutionEngine};
use crate::persistence::PersistencePort;
use crate::ports::FlightControlPort;

pub struct SubmitCommand {
    pub principal: PrincipalId,
    pub ownership_generation: OwnershipGeneration,
    pub command_id: CommandId,
    pub priority: Priority,
    pub kind: RequestKind,
}

pub struct ApplyOutcome {
    pub routine_id: RoutineId,
    /// 実機に実際に適用されている版。ACKはこの値を使う(「ACKと実機適用版が一致する」)。
    pub applied_version: u64,
}

impl<C: Clock, P: PersistencePort, F: FlightControlPort> ExecutionEngine<C, P, F> {
    pub fn authorize_principal(
        &mut self,
        principal: impl Into<PrincipalId>,
        generation: OwnershipGeneration,
    ) {
        self.state.ownership_generation = generation;
        self.state.authorized_principals.insert(principal.into());
    }

    pub fn revoke_principal(&mut self, principal: &str) {
        self.state.authorized_principals.remove(principal);
    }

    /// 無効化・削除済みの定義より古い版が後から到着しても適用しない(SY-01)。
    pub fn apply_routine_version(
        &mut self,
        def: RoutineDefinition,
    ) -> Result<ApplyOutcome, EngineError> {
        let routine_id = def.routine_id.clone();
        let applied_version = match self.state.routines.get(&routine_id) {
            Some(existing) if existing.version >= def.version => existing.version,
            _ => {
                let version = def.version;
                self.state.routines.insert(routine_id.clone(), def);
                version
            }
        };
        self.persistence
            .save(&self.state)
            .map_err(EngineError::Persistence)?;
        Ok(ApplyOutcome {
            routine_id,
            applied_version,
        })
    }

    pub fn submit(&mut self, cmd: SubmitCommand) -> Result<CommandOutcome, EngineError> {
        // 認可は毎回確認する。失効後は、以前に成立していた結果のキャッシュも開示しない
        // ([ADR 0062](../../../docs/adr/0062-drone-communication-contract.md) 認証・認可の境界)。
        if cmd.ownership_generation != self.state.ownership_generation
            || !self.state.authorized_principals.contains(&cmd.principal)
        {
            return Ok(CommandOutcome::Rejected {
                reason: RejectReason::NotAuthorized,
            });
        }

        let key = command_key(&cmd.principal, cmd.ownership_generation, &cmd.command_id);
        if let Some(existing) = self.state.commands.get(&key) {
            return Ok(if existing.kind == cmd.kind {
                // 同一の認可主体・機体・所有権世代・命令IDの再送は既存結果を返す(EX-01)。
                existing.outcome.clone()
            } else {
                // 同じキーに別の操作内容: 内容衝突として拒否する。既存の記録は変更しない。
                CommandOutcome::Rejected {
                    reason: RejectReason::ContentConflict,
                }
            });
        }

        let (routine_id, routine_version, actions) = match &cmd.kind {
            RequestKind::ExecuteRoutine { routine_id } => match self.state.routines.get(routine_id)
            {
                None => {
                    return Ok(CommandOutcome::Rejected {
                        reason: RejectReason::RoutineNotFound,
                    })
                }
                Some(r) if r.disabled => {
                    return Ok(CommandOutcome::Rejected {
                        reason: RejectReason::RoutineDisabled,
                    })
                }
                Some(r) => (
                    Some(r.routine_id.clone()),
                    Some(r.version),
                    r.actions.clone(),
                ),
            },
            RequestKind::ExecuteTrial { actions } => (None, None, actions.clone()),
        };

        // Occurrence消費と同じく、Job生成(または拒否)と命令の重複排除記録を
        // 同一のローカル整合性境界(1回のsave)で確定する。
        let outcome = self.try_start_locked(cmd.priority, routine_id, routine_version, actions);
        self.state.commands.insert(
            key,
            CommandRecord {
                principal: cmd.principal,
                ownership_generation: cmd.ownership_generation,
                command_id: cmd.command_id,
                kind: cmd.kind,
                outcome: outcome.clone(),
            },
        );
        self.persistence
            .save(&self.state)
            .map_err(EngineError::Persistence)?;
        Ok(outcome)
    }
}
