use super::*;
#[cfg(test)]
use sdable_core::error::ErrorScope;
use sdable_core::{
    action::{
        ActionExecution, ActionExecutionId, ActionKey, ActionNext, ActionStatus, ActionStepStatus,
    },
    authority::ChangeRecord,
    error::ScopedError,
    session::{AgentSession, SessionId, TurnId},
};
fn implementation_event_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!("implement-change-{nanos}")
}

impl ChangeController {
    pub(crate) fn validate_implementation_blockers(
        blockers: &[sdable_core::work_round::HumanBlockerInput],
    ) -> Result<(), ErrorInput> {
        sdable_core::work_round::HumanBlockerInput::validate_submission(blockers)
            .map_err(ErrorInput::from)
    }

    pub(crate) fn register_implementation_objective(
        &self,
        running: &ChangeRecord,
        session: &AgentSession,
        trigger: &str,
        previous: Option<ActionExecution>,
        now: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.put_action(AuthorityRepository::new_implementation_receipt(
            running,
            session,
            trigger,
            previous,
            now,
            implementation_event_id().into(),
        )?)
    }

    #[cfg(test)]
    pub(crate) fn implementation_receipt_fixture(
        running: &ChangeRecord,
        session: &AgentSession,
        trigger: &str,
        previous: Option<ActionExecution>,
        now: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        AuthorityRepository::new_implementation_receipt(
            running,
            session,
            trigger,
            previous,
            now,
            implementation_event_id().into(),
        )
    }

    pub(crate) fn interrupt_implementation(
        &self,
        execution_id: &str,
        reason: &str,
        failure: Option<&ScopedError>,
    ) -> Result<ActionExecution, ErrorInput> {
        let id = sdable_core::action::ActionExecutionId::from(execution_id.to_owned());
        let project = self.action_project(&id)?;
        self.update_action(
            &project,
            &id,
            None,
            crate::control_plane::now_ms()?,
            |execution| {
                if execution.kind != sdable_core::action::ActionKey::ImplementChange {
                    return Err("ActionExecution is not an ImplementChange objective".into());
                }
                if execution.status != sdable_core::action::ActionStatus::Active {
                    return Ok(());
                }
                execution.status = sdable_core::action::ActionStatus::Cancelled;
                if let Some(failure) = failure {
                    execution.error_code = Some(failure.code);
                    execution.result_summary =
                        Some(serde_json::json!(crate::response::AppResponse::failure(
                            sdable_core::session_context::OutputLocale::EnUs,
                            failure.clone(),
                        )));
                }
                execution.result_reason = Some(reason.into());
                execution.blocker = Some("actionExecution.interrupted".into());
                execution.recoverable = true;
                execution.updated_at_ms =
                    crate::control_plane::now_ms()?.max(execution.updated_at_ms);
                if let Some(step) = execution.steps.first_mut() {
                    step.status = sdable_core::action::ActionStepStatus::Failed;
                    step.detail = Some(reason.into());
                }
                Ok(())
            },
        )
    }

    fn mutate_owned_execution(
        &self,
        id: &str,
        kind: ActionKey,
        mutation: impl FnOnce(&mut ActionExecution),
    ) -> Result<ActionExecution, ErrorInput> {
        let key = ActionExecutionId::from(id.to_owned());
        let project = self.action_project(&key)?;
        self.update_action(
            &project,
            &key,
            None,
            crate::control_plane::now_ms()?,
            |action| {
                if action.kind != kind {
                    return Err("ActionExecution does not belong to this domain operation".into());
                }
                if action.status == ActionStatus::Completed {
                    return Ok(());
                }
                mutation(action);
                action.updated_at_ms = crate::control_plane::now_ms()?.max(action.updated_at_ms);
                Ok(())
            },
        )
    }

    pub(crate) fn settle_implementation_turn(
        &self,
        id: &str,
        turn: &sdable_core::session::AgentTurn,
    ) -> Result<ActionExecution, ErrorInput> {
        let key = ActionExecutionId::from(id.to_owned());
        let project = self.action_project(&key)?;
        let original = self
            .action_snapshot(&project, &ActionReadScope::Execution(key.clone()))?
            .execution(&key)
            .cloned()
            .ok_or("Implementation receipt disappeared")?;
        if original.kind != ActionKey::ImplementChange
            || original.session_id.as_ref() != Some(&turn.session_id)
        {
            return Err("Session Turn does not belong to this ImplementChange objective".into());
        }
        if matches!(
            turn.outcome,
            Some(
                sdable_core::session::AgentTurnOutcome::Interrupted
                    | sdable_core::session::AgentTurnOutcome::Unknown
            )
        ) {
            return self.interrupt_implementation(
                id,
                ActionExecution::DISPATCH_TURN_INTERRUPTED_REASON,
                None,
            );
        }
        if turn.outcome == Some(sdable_core::session::AgentTurnOutcome::Failed) {
            return self.mutate_owned_execution(id, ActionKey::ImplementChange, |action| {
                if action.status == ActionStatus::Active {
                    action.status = ActionStatus::Failed;
                    action.error_code = Some(sdable_core::action::ErrorCode::AGENT_TURN_FAILED);
                    action.result_reason = Some(
                        turn.error
                            .clone()
                            .unwrap_or_else(|| "Session Turn failed".into()),
                    );
                    if let Some(step) = action.steps.first_mut() {
                        step.status = ActionStepStatus::Failed;
                    }
                }
            });
        }
        if turn.outcome != Some(sdable_core::session::AgentTurnOutcome::Completed) {
            return Err("Session Turn has no completed outcome".into());
        }
        self.mutate_owned_execution(id, ActionKey::ImplementChange, |action| {
            if action.status == ActionStatus::Active {
                action.status = ActionStatus::Completed;
                action.result_reason = Some(ActionExecution::DISPATCH_TURN_COMPLETED_REASON.into());
                if let Some(step) = action.steps.first_mut() {
                    step.status = ActionStepStatus::Completed;
                }
            }
        })
    }

    pub(crate) fn fail_owned_definition_execution(
        &self,
        project: &ProjectId,
        id: &str,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
        validation_failure: bool,
        primary: &ScopedError,
    ) -> Result<ActionExecution, ErrorInput> {
        self.update_action_with_continuation(
            project,
            &ActionExecutionId::from(id.to_owned()),
            None,
            crate::control_plane::now_ms()?,
            permit,
            |action| Self::project_definition_failure(action, validation_failure, primary),
        )
    }
    fn project_definition_failure(
        action: &mut ActionExecution,
        validation_failure: bool,
        primary: &ScopedError,
    ) -> Result<(), ErrorInput> {
        if action.kind != ActionKey::DefineChange {
            return Err("Action is not a Definition execution".into());
        }
        if matches!(
            action.status,
            ActionStatus::Completed | ActionStatus::Failed | ActionStatus::Cancelled
        ) {
            return Ok(());
        }
        action.status = if validation_failure {
            ActionStatus::NeedsInput
        } else {
            ActionStatus::Failed
        };
        action.error_code = (!validation_failure).then_some(primary.code);
        let mut diagnostic =
            crate::response::diagnostic("defineChangeFailed", primary.clone());
        crate::control_plane::failure::retain_governance_binding(
            action.result_summary.as_ref(),
            &mut diagnostic,
        );
        action.result_summary = Some(diagnostic);
        action.recoverable = validation_failure;
        action.result_reason = Some(primary.technical_detail.clone());
        action.blocker = Some(
            if validation_failure {
                "openspec.validationFailed"
            } else {
                "actionExecution.failed"
            }
            .into(),
        );
        action.next_action = Some(ActionNext {
            key: "retryDefine".into(),
            label: "Revise in Chat and retry".into(),
            enabled: false,
        });
        let active: Vec<_> = action
            .steps
            .iter()
            .filter(|step| step.status == ActionStepStatus::Active)
            .map(|step| step.key.clone())
            .collect();
        for key in active {
            sdable_core::action::progress::observe_fact(
                &mut action.steps,
                &key,
                ActionStepStatus::Failed,
                crate::control_plane::now_ms()?,
                Some(primary.technical_detail.clone()),
                Some(crate::response::diagnostic(
                    "defineChangeFailed",
                    primary.clone(),
                )),
                None,
                None,
            )?;
        }
        action.updated_at_ms = crate::control_plane::now_ms()?.max(action.updated_at_ms);
        Ok(())
    }

    pub(crate) fn reactivate_owned_definition_execution(
        &self,
        project: &ProjectId,
        id: &str,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<ActionExecution, ErrorInput> {
        self.update_action_with_continuation(
            project,
            &ActionExecutionId::from(id.to_owned()),
            None,
            crate::control_plane::now_ms()?,
            permit,
            Self::reactivate_definition_action,
        )
    }
    fn reactivate_definition_action(action: &mut ActionExecution) -> Result<(), ErrorInput> {
        if action.kind != ActionKey::DefineChange
            || matches!(
                action.status,
                ActionStatus::Completed | ActionStatus::Cancelled
            )
        {
            return Err("Only an unfinished Definition can explicitly resume".into());
        }
        sdable_core::action::definition_plan::validate(&action.steps)
            .map_err(ErrorInput::message)?;
        sdable_core::action::definition_plan::restart_materialization(action);
        Ok(())
    }

    pub(crate) fn cancel_superseded_definition_action(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(), ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority.clear_definition_next_action(project, change)
        })
    }

    pub(crate) fn submit_ready_request(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
        expected_round: &str,
        key: &str,
        session: &SessionId,
        turn: &TurnId,
        commit_message: &str,
        work_report: &sdable_core::work_round::WorkReport,
        now: u64,
    ) -> Result<(sdable_core::action::ready_request::ReadyRequest, bool), ErrorInput> {
        self.authority.write_owned(project, |authority| {
            let action = authority
                .action_receipts(project, &id)?
                .execution(id)
                .cloned()
                .ok_or("Ready objective disappeared")?;
            let change_id = action
                .change_id
                .as_ref()
                .ok_or("Ready requires its Change")?;
            let change = authority.change(project, change_id)?;
            let rounds = authority.round_store(project, change_id)?;
            if change.stage != sdable_core::authority::Stage::Running
                || change
                    .attempt_id
                    .as_ref()
                    .and_then(|attempt| rounds.active_round(change_id, attempt))
                    .is_none_or(|round| {
                        round.round_id != expected_round || &round.worker_session_id != session
                    })
            {
                return Err(crate::agents::tool_rejection(
                    "The original WorkRound no longer accepts Ready",
                ));
            }
            if authority.has_current_round_blocker(project, change_id)? {
                return Err(crate::agents::tool_rejection(
                    "Resolve the current WorkRound blocker before submitting Ready",
                ));
            }
            authority.submit_ready_request(
                project,
                id,
                key,
                session,
                turn,
                commit_message,
                work_report,
                now,
            )
        })
    }

    pub(crate) fn settle_ready_request(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
        key: &str,
        result: Result<serde_json::Value, ErrorInput>,
        now: u64,
    ) -> Result<(), ErrorInput> {
        self.authority.write_owned(project, |authority| {
            authority
                .settle_ready_request(project, id, key, result, now)
                .map_err(ErrorInput::from)
        })
    }

    pub(crate) fn admit_candidate_verification(
        &self,
        running: &ChangeRecord,
        session_id: &SessionId,
        command_id: &str,
        material_basis: &str,
        configuration_basis: &str,
        now_ms: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        let project_id = running.project_id.clone();
        let change_id = running.id.clone();
        let attempt_id = running
            .attempt_id
            .clone()
            .ok_or("Running Change has no bound Attempt")?;
        let action_execution_id = ActionExecutionId::from(format!("verify-candidate:{command_id}"));
        let action_execution = sdable_core::action::ActionExecution {
            id: action_execution_id.clone(),
            project_id: project_id.clone(),
            change_id: Some(change_id.clone()),
            attempt_id: Some(attempt_id.clone()),
            session_id: Some(session_id.clone()),
            domain: sdable_core::action::ActionDomain::Evidence,
            actor: sdable_core::action::ActionActor::Human,
            kind: sdable_core::action::ActionKey::VerifyCandidate,
            title: "Verify Candidate".to_string(),
            presentation: sdable_core::action::ActionPresentation::Inline,
            status: sdable_core::action::ActionStatus::Active,
            started_at_ms: now_ms,
            updated_at_ms: now_ms,
            deadline_at_ms: now_ms.saturating_add(30 * 60 * 1_000),
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: Some(material_basis.to_owned()),
            configuration_basis: Some(configuration_basis.to_owned()),
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: Some(command_id.to_owned()),
            confirmation_basis: None,
            steps: sdable_core::action::ActionDefinition::registered(ActionKey::VerifyCandidate)
                .steps
                .iter()
                .map(|key| sdable_core::action::ActionStep {
                    key: (*key).into(),
                    depends_on: Some(Vec::new()),
                    status: ActionStepStatus::Active,
                    ..Default::default()
                })
                .collect(),
            outputs: Vec::new(),
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: None,
            projection_revision: None,
            revision: 0,
        };

        self.authority.write_owned(&project_id, |authority| {
            authority
                .admit_candidate_verification(action_execution)
                .map_err(ErrorInput::from)
        })
    }

    pub(crate) fn settle_candidate_verification(
        &self,
        id: &ActionExecutionId,
        revision: u64,
        outcome: Result<std::process::Output, ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        use sdable_core::candidate_gate::{CandidateGateOutcome, CandidateGateResult};
        let project = self.action_project(id)?;
        let mut action = self
            .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))?
            .execution(id)
            .cloned()
            .ok_or("Candidate verification receipt disappeared")?;
        if action.kind != ActionKey::VerifyCandidate || action.revision != revision {
            return Err("Gate Action changed before settlement".into());
        }
        let gate_outcome = match outcome {
            Ok(output) if output.status.success() => {
                action.complete();
                CandidateGateOutcome::Succeeded
            }
            Ok(output) => {
                let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let reason = if detail.is_empty() {
                    format!("Candidate gate exited with {}", output.status)
                } else {
                    detail
                };
                action.status = ActionStatus::NeedsInput;
                action.steps[0].status = ActionStepStatus::Failed;
                action.steps[0].detail = Some(reason.clone());
                action.result_reason = Some(reason);
                action.blocker = Some("candidateGate.notPassed".into());
                action.recoverable = true;
                CandidateGateOutcome::Failed
            }
            Err(error) => match crate::git::GitMaterialError::material_change(&error) {
                Some(detail) => {
                    action.cancel();
                    action.result_reason = Some(detail.to_owned());
                    action.result_summary = Some(serde_json::json!({
                        "status":"continue","reason":"basisChanged","detail":detail,
                        "instruction":"Read the current material and run Candidate verification again.",
                    }));
                    CandidateGateOutcome::Interrupted
                }
                None => {
                    let error = sdable_core::error::ErrorScope::named(
                        "candidateGateExecutionFailed",
                    ).capture(error);
                    crate::control_plane::project_action_failure(
                        &mut action,
                        &error,
                        true,
                        crate::control_plane::now_ms()?,
                    );
                    CandidateGateOutcome::Failed
                }
            },
        };
        let result = CandidateGateResult {
            project_id: action.project_id.clone(),
            change_id: action
                .change_id
                .clone()
                .ok_or("Gate Action has no bound Change")?,
            attempt_id: action
                .attempt_id
                .clone()
                .ok_or("Gate Action has no bound Attempt")?,
            action_execution_id: action.id.clone(),
            material_basis: action
                .material_basis
                .clone()
                .ok_or("Gate Action has no material basis")?,
            configuration_basis: action
                .configuration_basis
                .clone()
                .ok_or("Gate Action has no configuration basis")?,
            outcome: gate_outcome,
            reason: action.result_reason.clone(),
        };
        self.commit_gate_result(action, result)
    }
}

#[cfg(test)]
mod tests;
