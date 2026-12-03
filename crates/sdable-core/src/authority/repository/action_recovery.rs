use super::proofs::record_gate_once;
use super::*;
use crate::{
    action::{ActionExecution, ActionExecutionId, ActionKey, ActionStatus, ActionStoreError},
    candidate_gate::{CandidateGateOutcome, CandidateGateResult},
    error::{ErrorInput, ErrorScope, ScopedError},
    work_storage::RecordSelection,
};

const CHANGE_RECOVERY_SCOPE: ErrorScope = ErrorScope::named("changeStartupFailed");

#[derive(Debug, Clone)]
pub struct ActionRecoveryFailure {
    pub project_id: ProjectId,
    pub change_id: Option<ChangeId>,
    pub action_execution_id: Option<ActionExecutionId>,
    pub retry_key: String,
    pub error: ScopedError,
}

impl ActionRecoveryFailure {
    pub fn project_level(project: &ProjectId, error: ErrorInput) -> Self {
        Self {
            project_id: project.clone(),
            change_id: None,
            action_execution_id: None,
            retry_key: format!("changeActionRecovery:{}", project.as_str()),
            error: CHANGE_RECOVERY_SCOPE.capture(error),
        }
    }

    fn scope(project: &ProjectId, scope: &RecordSelection, error: ErrorInput) -> Self {
        match scope {
            RecordSelection::Change(change) => Self {
                project_id: project.clone(),
                change_id: Some(change.clone()),
                action_execution_id: None,
                retry_key: format!(
                    "changeActionRecovery:{}:change:{}",
                    project.as_str(),
                    change.as_str()
                ),
                error: CHANGE_RECOVERY_SCOPE.capture(error),
            },
            RecordSelection::Action(action) => Self {
                project_id: project.clone(),
                change_id: None,
                action_execution_id: Some(action.clone()),
                retry_key: format!(
                    "changeActionRecovery:{}:action:{}",
                    project.as_str(),
                    action.as_str()
                ),
                error: CHANGE_RECOVERY_SCOPE.capture(error),
            },
            _ => Self::project_level(project, error),
        }
    }

    pub fn into_error(self) -> ErrorInput {
        self.error.into()
    }

    pub fn combined_errors(failures: Vec<Self>) -> ErrorInput {
        ErrorInput::combined(
            "Change Action recovery failed",
            failures
                .into_iter()
                .map(ActionRecoveryFailure::into_error)
                .collect(),
        )
    }
}

impl AuthorityRepository {
    pub fn reconcile_restart_actions(
        &mut self,
        project: &ProjectId,
        at: u64,
    ) -> Result<(), ErrorInput> {
        let failures = self.reconcile_restart_actions_with_runtime_failures(project, at, None);
        Self::finish_action_recovery(failures)
    }

    pub fn reconcile_restart_actions_with_runtime(
        &mut self,
        project: &ProjectId,
        at: u64,
        runtime: Option<&crate::runtime::RuntimeStore>,
    ) -> Result<(), ErrorInput> {
        let failures = self.reconcile_restart_actions_with_runtime_failures(project, at, runtime);
        Self::finish_action_recovery(failures)
    }

    pub fn reconcile_restart_actions_with_runtime_failures(
        &mut self,
        project: &ProjectId,
        at: u64,
        runtime: Option<&crate::runtime::RuntimeStore>,
    ) -> Vec<ActionRecoveryFailure> {
        if let Err(error) = self.verify_project_owner(project).map_err(ErrorInput::from) {
            return vec![ActionRecoveryFailure::project_level(project, error)];
        }
        let loaded = (|| -> Result<_, ErrorInput> {
            let progresses = self.accept_progress_for_project(project)?;
            let mut statement = self.db.prepare(
                "SELECT a.id,a.change_id FROM work_actions a WHERE (json_extract(a.record_json,'$.status')='active'
                     OR EXISTS(SELECT 1 FROM work_round_submissions r
                          WHERE r.action_id=a.id
                            AND json_extract(r.record_json,'$.status')='working'))
                   ORDER BY a.id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })?;
            Ok((progresses, rows.collect::<Result<Vec<_>, _>>()?))
        })();
        let (progresses, identities) = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                return vec![ActionRecoveryFailure::project_level(project, error)];
            }
        };
        let mut changes = std::collections::BTreeSet::new();
        let mut scopes = Vec::new();
        for (action, change) in identities {
            if let Some(change) = change {
                changes.insert(ChangeId::from(change));
            } else {
                scopes.push(RecordSelection::Action(ActionExecutionId::from(action)));
            }
        }
        scopes.extend(changes.into_iter().map(RecordSelection::Change));
        let mut failures = Vec::new();
        for scope in scopes {
            if let Err(error) = self.edit_domains(
                project,
                &scope,
                |(actions, gates, rounds): &mut (
                    crate::action::ActionStore,
                    crate::candidate_gate::CandidateGateStore,
                    crate::work_round::RoundStore,
                )| {
                    for original in actions.executions_for_project(project) {
                        if original.status != ActionStatus::Active {
                            continue;
                        }
                        let mut projected = original.clone();
                        for progress in &progresses {
                            projected.project_accept_progress(progress);
                        }
                        if let Some(runtime) = runtime {
                            for capture in runtime.captures_for_project(project) {
                                projected.project_capture(&capture);
                            }
                        }
                        if projected != original {
                            actions
                                .update(&original.id, original.revision, at, |action| {
                                    *action = projected;
                                })
                                .map_err(ErrorInput::from)?;
                        }
                    }
                    for execution in actions.interrupt_active_candidate_verifications(at) {
                        let (Some(change), Some(attempt), Some(material), Some(configuration)) = (
                            execution.change_id.clone(),
                            execution.attempt_id.clone(),
                            execution.material_basis.clone(),
                            execution.configuration_basis.clone(),
                        ) else {
                            continue;
                        };
                        record_gate_once(
                            gates,
                            CandidateGateResult {
                                project_id: project.clone(),
                                change_id: change,
                                attempt_id: attempt,
                                action_execution_id: execution.id.clone(),
                                material_basis: material,
                                configuration_basis: configuration,
                                outcome: CandidateGateOutcome::Interrupted,
                                reason: execution.result_reason.clone(),
                            },
                        )?;
                    }
                    let open_submissions: std::collections::BTreeSet<String> = rounds
                        .rounds
                        .values()
                        .filter(|round| round.is_open())
                        .filter_map(|round| round.submission_id.clone())
                        .collect();
                    actions.interrupt_active_protecting(
                        at,
                        crate::action::ActionExecution::HOST_RESTART_INTERRUPTED_CODE,
                        &open_submissions,
                    );
                    Ok(())
                },
            ) {
                failures.push(ActionRecoveryFailure::scope(project, &scope, error));
            }
        }
        failures
    }

    fn finish_action_recovery(failures: Vec<ActionRecoveryFailure>) -> Result<(), ErrorInput> {
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ActionRecoveryFailure::combined_errors(failures))
        }
    }

    pub fn materialize_accept_action(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        request_command: &str,
        at: u64,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        let Some(progress) = self.accept_progress(change)? else {
            return Ok(Vec::new());
        };
        if progress.failed && !progress.done {
            return Ok(Vec::new());
        }
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |actions: &mut crate::action::ActionStore| {
                let originals = actions
                    .executions_for_project(project)
                    .into_iter()
                    .filter(|action| {
                        action.kind == ActionKey::AcceptChange
                            && action.change_id.as_ref() == Some(change)
                            && action.source_command_id.as_deref() == Some(request_command)
                            && action.status == ActionStatus::Active
                    })
                    .collect::<Vec<_>>();
                let mut projected = Vec::new();
                for original in originals {
                    let mut next = original.clone();
                    next.project_accept_progress(&progress);
                    if next == original {
                        projected.push(original);
                        continue;
                    }
                    let stored = actions
                        .update(&original.id, original.revision, at, |action| {
                            action.project_accept_progress(&progress);
                        })
                        .map_err(ErrorInput::from)?;
                    projected.push(stored);
                }
                Ok(projected)
            },
        )
    }
    pub fn reconcile_definition_action(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        id: &ActionExecutionId,
        at: u64,
    ) -> Result<Vec<ActionExecution>, ErrorInput> {
        let command = CommandId::from(format!("materialize-definition:{}", id.as_str()));
        self.edit_change_domains(
            project,
            change,
            &[command],
            &[],
            |authority, actions: &mut crate::action::ActionStore| {
                (actions
                    .reconcile_definition_receipt_using(
                        id,
                        |action| {
                            Ok(authority
                                .definition_execution_receipt(action.id.as_str(), project, change)
                                .map(|(_, actionable)| actionable))
                        },
                        at,
                    )
                    .map_err(|error: ActionStoreError| ErrorInput::source(error)))
                .map_err(ErrorInput::from)
            },
        )
    }
}
