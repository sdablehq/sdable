use super::*;
use sdable_core::authority::ActionRecoveryFailure;
use sdable_core::error::ErrorInput;
use sdable_core::{action::ActionExecution, candidate_gate::CandidateGateResult, session::TurnId};

impl ChangeController {
    pub(crate) fn materialize_accept_action(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        request_command: &str,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.materialize_accept_action(
                project,
                change,
                request_command,
                crate::control_plane::now_ms()?,
            )
        })
    }

    #[cfg(test)]
    pub(crate) fn settle_turn_receipt(
        &self,
        session_controller: &crate::agent_runtime::SessionController,
        project: &ProjectId,
        turn_id: &TurnId,
        action_id: &str,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        session_controller.with_turn_owned(turn_id, |sessions| {
            let settlement = self.authority.write_owned(project, |authority| {
                Self::settle_turn_receipt_in(sessions, authority, project, turn_id, action_id)
            })?;
            match settlement {
                Some(receipt) => sessions.adopt_receipt(receipt),
                None => Ok(Vec::new()),
            }
        })
    }

    pub(crate) fn settle_owned_turn_receipt(
        &self,
        owner: &crate::agent_runtime::SessionTurnGuard,
        action_id: &str,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        owner.settle_receipt(self, action_id)
    }

    pub(crate) fn commit_owned_turn_receipt(
        &self,
        owner: &crate::agent_runtime::SessionTurnGuard,
        sessions: &sdable_core::session::SessionStore,
        action_id: &str,
    ) -> Result<Option<sdable_core::authority::CommittedTurnReceipt>, ErrorInput> {
        self.authority.write_owned_continuation(
            owner.project_id(),
            owner.continuation(),
            |authority| {
                Self::settle_turn_receipt_in(
                    sessions,
                    authority,
                    owner.project_id(),
                    owner.turn_id(),
                    action_id,
                )
            },
        )
    }

    fn settle_turn_receipt_in(
        sessions: &sdable_core::session::SessionStore,
        authority: &mut AuthorityRepository,
        project: &ProjectId,
        turn_id: &TurnId,
        action_id: &str,
    ) -> Result<Option<sdable_core::authority::CommittedTurnReceipt>, ErrorInput> {
        if !sessions
            .pending_terminal_receipts()
            .iter()
            .any(|(turn, action)| &turn.id == turn_id && action == action_id)
        {
            return Ok(None);
        }
        let turn = sessions.turn(turn_id).ok_or("Receipt Turn disappeared")?;
        authority
            .settle_turn_receipt(project, sessions, &turn, action_id)
            .map(Some)
            .map_err(ErrorInput::from)
    }

    #[cfg(test)]
    pub(crate) fn update_actions<T>(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
        seed: impl FnOnce(&mut ActionStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.seed_domains_for_test(project, &scope.fixture_selection(), |work| {
                seed(&mut work.actions)
            })
        })
    }
    pub(in crate::control_plane) fn put_action(
        &self,
        action: ActionExecution,
    ) -> Result<ActionExecution, ErrorInput> {
        self.put_action_with_recovery(action, None)
    }
    pub(in crate::control_plane) fn put_action_with_recovery(
        &self,
        action: ActionExecution,
        recovery: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<ActionExecution, ErrorInput> {
        let project = action.project_id.clone();
        let write =
            |authority: &mut AuthorityRepository| Self::put_action_locked(authority, action);
        match recovery {
            Some(recovery) => self
                .authority
                .write_owned_recovery(&project, recovery, write),
            None => self.authority.write_owned(&project, write),
        }
    }
    pub(in crate::control_plane) fn put_action_admitted(
        &self,
        action: ActionExecution,
    ) -> Result<
        (
            ActionExecution,
            crate::control_plane::project_handle::ProjectContinuation,
        ),
        ErrorInput,
    > {
        let project = action.project_id.clone();
        self.authority.write_owned_admitted(&project, |authority| {
            Self::put_action_locked(authority, action)
        })
    }
    pub(in crate::control_plane) fn put_action_with_continuation(
        &self,
        action: ActionExecution,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<ActionExecution, ErrorInput> {
        let project = action.project_id.clone();
        self.authority
            .write_owned_continuation(&project, permit, |authority| {
                Self::put_action_locked(authority, action)
            })
    }
    fn put_action_locked(
        authority: &mut AuthorityRepository,
        action: ActionExecution,
    ) -> Result<ActionExecution, ErrorInput> {
        if matches!(
            action.kind,
            sdable_core::action::ActionKey::ApproveAndRun
                | sdable_core::action::ActionKey::ResumeChange
        ) {
            if let Some(command) = action.source_command_id.as_deref() {
                if !authority
                    .actions_for_command(&action.project_id, command)?
                    .is_empty()
                {
                    return Err(
                        "Startup command already has an execution; read its original result".into(),
                    );
                }
            }
        }
        authority.put_action(action)
    }
    pub(crate) fn update_action(
        &self,
        project: &ProjectId,
        id: &sdable_core::action::ActionExecutionId,
        revision: Option<u64>,
        at: u64,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        self.update_action_with_recovery(project, id, revision, at, None, update)
    }
    pub(crate) fn bind_definition_governance_with_continuation(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        id: &sdable_core::action::ActionExecutionId,
        digest: &str,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<ActionExecution, ErrorInput> {
        self.authority
            .write_owned_continuation(project, permit, |authority| {
                authority.bind_definition_governance(
                    project,
                    change,
                    id,
                    digest,
                    crate::control_plane::now_ms()?,
                )
            })
    }
    pub(crate) fn bind_definition_governance(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        id: &sdable_core::action::ActionExecutionId,
        digest: &str,
    ) -> Result<ActionExecution, ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.bind_definition_governance(
                project,
                change,
                id,
                digest,
                crate::control_plane::now_ms()?,
            )
        })
    }
    pub(in crate::control_plane) fn update_action_with_recovery(
        &self,
        project: &ProjectId,
        id: &sdable_core::action::ActionExecutionId,
        revision: Option<u64>,
        at: u64,
        recovery: Option<&std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        let write = |authority: &mut AuthorityRepository| {
            authority.update_action(project, id, revision, at, update)
        };
        match recovery {
            Some(recovery) => self
                .authority
                .write_owned_recovery(project, recovery, write),
            None => self.authority.write_owned(project, write),
        }
    }
    pub(in crate::control_plane) fn update_action_with_continuation(
        &self,
        project: &ProjectId,
        id: &sdable_core::action::ActionExecutionId,
        revision: Option<u64>,
        at: u64,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        self.authority
            .write_owned_continuation(project, permit, |authority| {
                authority.update_action(project, id, revision, at, update)
            })
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn seal_candidate(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &sdable_core::authority::AttemptId,
        basis: String,
        requirements: Vec<String>,
        review_session_id: &sdable_core::session::SessionId,
        review_input: &sdable_core::evidence::review::ReviewInput,
        request: &sdable_core::action::ready_request::ReadyRequest,
        material: String,
        node_basis: &str,
        command: String,
    ) -> Result<sdable_core::candidate::CandidateRecord, ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.seal_candidate(
                project,
                change,
                attempt,
                basis,
                requirements,
                review_session_id,
                review_input,
                request,
                material,
                node_basis,
                command,
            )
        })
    }
    pub(crate) fn commit_gate_result(
        &self,
        action: ActionExecution,
        result: CandidateGateResult,
    ) -> Result<ActionExecution, ErrorInput> {
        self.authority
            .write_owned(&action.project_id.clone(), |authority| {
                authority.commit_gate_result(action, result)
            })
    }
    #[cfg(test)]
    pub(crate) fn reconcile_restart_actions_with_runtime(
        &self,
        project: &ProjectId,
        at: u64,
        runtime: Option<&sdable_core::runtime::RuntimeStore>,
    ) -> Result<(), ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.reconcile_restart_actions_with_runtime(project, at, runtime)
        })
    }
    pub(crate) fn reconcile_activation_actions_typed(
        &self,
        project: &ProjectId,
        at: u64,
        runtime: &sdable_core::runtime::RuntimeStore,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Vec<ActionRecoveryFailure> {
        match self.authority.write_owned_recovery_result(
            project,
            lifecycle,
            |error| ActionRecoveryFailure::project_level(project, error),
            |authority| {
                Ok::<_, ActionRecoveryFailure>(
                    authority.reconcile_restart_actions_with_runtime_failures(
                        project,
                        at,
                        Some(runtime),
                    ),
                )
            },
        ) {
            Ok(failures) => failures,
            Err(failure) => vec![failure],
        }
    }
    pub(crate) fn reconcile_owned_definition_action(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        id: &str,
        at: u64,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        self.authority
            .write_owned_continuation(project, permit, |authority| {
                authority.reconcile_definition_action(project, change, &id.to_owned().into(), at)
            })
    }
}
