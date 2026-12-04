//! 共通命令受付(Command Gateway)。[ADR 0061](../../../docs/adr/0061-drone-execution-contract.md)の
//! 認可・重複排除・内容衝突の判定を持つ。経路(クラウド/直接)は呼び出し元が模擬クラウド・模擬スマホの
//! どちらであるかだけの違いであり、ここでは区別しない
//! ([ADR 0062](../../../docs/adr/0062-drone-communication-contract.md) CM-02: 経路は重複排除キーに含めない)。

use crate::clock::Clock;
use crate::domain::*;
use crate::engine::{EngineError, ExecutionEngine};
use crate::persistence::PersistencePort;
use crate::ports::FlightControlPort;

/// `priority`フィールドは持たない。外部からの要求は常にManual(手動操作・お試し実行、PRDの
/// [競合ルール](../../../docs/prd/schedule-robot-fleet-conflict-and-failure.md)の優先順位2)として
/// 扱う。Automaticは`fire_due_occurrences`の内部でのみ使う
/// (レビュー指摘: 優先度を外部から自由に指定できるAPIにしない)。
pub struct SubmitCommand {
    pub principal: PrincipalId,
    pub ownership_generation: OwnershipGeneration,
    pub command_id: CommandId,
    pub kind: RequestKind,
}

pub struct ApplyOutcome {
    pub routine_id: RoutineId,
    /// 実機に実際に適用されている版。ACKはこの値を使う(「ACKと実機適用版が一致する」)。
    pub applied_version: u64,
}

struct ResolvedExecution {
    routine_id: Option<RoutineId>,
    routine_version: Option<u64>,
    actions: Vec<Action>,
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
    /// 進行中のJobはこの呼び出しの影響を受けない(SY-02: actionsは開始時点のスナップショット)。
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
        self.persist()?;
        Ok(ApplyOutcome {
            routine_id,
            applied_version,
        })
    }

    pub fn submit(&mut self, cmd: SubmitCommand) -> Result<CommandOutcome, EngineError> {
        // 認可は毎回確認する。失効後は、以前に成立していた結果のキャッシュも開示しない
        // ([ADR 0062](../../../docs/adr/0062-drone-communication-contract.md) 認証・認可の境界)。
        // この判定だけは、結果をcommandsへ記録しない(認可状態は命令の内容ではないため)。
        if cmd.ownership_generation != self.state.ownership_generation
            || !self.state.authorized_principals.contains(&cmd.principal)
        {
            return Ok(CommandOutcome::Rejected {
                reason: RejectReason::NotAuthorized,
            });
        }

        if let Some(existing) = self
            .state
            .commands
            .iter()
            .find(|c| c.matches_key(&cmd.principal, cmd.ownership_generation, &cmd.command_id))
        {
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

        // Routine参照の解決。副作用(Job生成・外部要求)はまだ発生させない。
        let resolution: Result<ResolvedExecution, RejectReason> = match &cmd.kind {
            RequestKind::ExecuteRoutine { routine_id } => match self.state.routines.get(routine_id)
            {
                None => Err(RejectReason::RoutineNotFound),
                Some(r) if r.disabled => Err(RejectReason::RoutineDisabled),
                Some(r) => Ok(ResolvedExecution {
                    routine_id: Some(r.routine_id.clone()),
                    routine_version: Some(r.version),
                    actions: r.actions.clone(),
                }),
            },
            RequestKind::ExecuteTrial { actions } => Ok(ResolvedExecution {
                routine_id: None,
                routine_version: None,
                actions: actions.clone(),
            }),
        };

        // Job生成(または拒否)と命令の重複排除記録を同一のローカル整合性境界で確定する。
        // 確定済みの拒否(RoutineNotFound/Disabled等)も含めて結果をcommandsへ記録する。
        // そうしないと、状況が変わった後の同じ命令IDの再送で別の結果が返ってしまう
        // (EX-01違反。レビュー指摘のP1-5)。
        let outcome = match resolution {
            Err(reason) => CommandOutcome::Rejected { reason },
            Ok(resolved) => self.try_start_locked(
                Priority::Manual,
                resolved.routine_id,
                resolved.routine_version,
                resolved.actions,
            )?,
        };

        self.state.commands.push(CommandRecord {
            principal: cmd.principal,
            ownership_generation: cmd.ownership_generation,
            command_id: cmd.command_id,
            kind: cmd.kind,
            outcome: outcome.clone(),
        });
        // この時点で、Started系の安全側に重要な永続化(意図→外部要求、EX-02)は
        // try_start_locked/spawn_job内で既に完了している。ここでの保存失敗はdedupキャッシュの
        // 耐久性のみに関わるベストエフォートとする(同一プロセス内の再送はBusyへ、再起動後は
        // RecoveryRequiredへ安全側に倒れるため、失敗しても二重実行には至らない)。
        let _ = self.persist();
        Ok(outcome)
    }
}
