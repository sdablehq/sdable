use super::*;
use crate::{
    action::{
        ActionExecution, ActionExecutionId, ActionKey, ActionStatus, ActionStore, ActionStoreError,
        commit::ActionCommit,
        ready_request::{ReadyRequest, ReadyRequestStatus},
    },
    error::ErrorInput,
    session::{SessionId, TurnId},
    work_storage::RecordSelection,
};

impl AuthorityRepository {
    pub fn bind_definition_governance(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        id: &ActionExecutionId,
        digest: &str,
        now_ms: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_change_domains(
            project,
            change,
            &[],
            &[],
            |_authority, actions: &mut ActionStore| {
                let revision = actions
                    .execution(id)
                    .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?
                    .revision;
                actions
                    .bind_definition_governance(id, revision, digest, now_ms)
                    .map_err(ErrorInput::from)
            },
        )
    }

    pub fn put_action(&mut self, action: ActionExecution) -> Result<ActionExecution, ErrorInput> {
        if action.kind == ActionKey::VerifyCandidate {
            return self.admit_candidate_verification(action);
        }
        if action.kind == ActionKey::ImplementChange && action.change_id.is_none() {
            return Err(ActionStoreError::InvalidExecution(
                "ImplementChange requires its Change basis".into(),
            )
            .into());
        }
        let project = action.project_id.clone();
        if let Some(change) = action.change_id.clone() {
            self.edit_change_domains(
                &project,
                &change,
                &[],
                &[],
                |authority, actions: &mut crate::action::ActionStore| {
                    if action.kind == ActionKey::ImplementChange
                        && action.status == ActionStatus::Active
                    {
                        authority.ensure_change_mutable(
                            &change,
                            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
                        )?;
                        authority.require_registered_workspace_recovery(&project, &change)?;
                        let current = authority
                            .changes
                            .get(&change)
                            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                        if current.stage != Stage::Running
                            || current
                                .definition_revision
                                .as_ref()
                                .is_some_and(|pending| pending.approved)
                            || current.attempt_id != action.attempt_id
                        {
                            return Err(AuthorityError::ExecutionNotPrepared(change.clone()).into());
                        }
                        let executions = actions.executions_for_project(&project);
                        if actions.execution(&action.id).is_none() {
                            let previous = executions
                                .iter()
                                .filter(|prior| {
                                    prior.kind == ActionKey::ImplementChange
                                        && prior.change_id.as_ref() == Some(&change)
                                })
                                .max_by_key(|prior| (prior.started_at_ms, prior.id.as_str()));
                            if action.supersedes_execution_id.as_ref()
                                != previous.map(|prior| &prior.id)
                            {
                                return Err(ActionStoreError::InvalidExecution(
                                    "Implementation replacement basis changed".into(),
                                )
                                .into());
                            }
                        }
                    }
                    put_public_action(actions, action)
                },
            )
        } else {
            self.edit_domains(
                &project,
                &RecordSelection::Action(action.id.clone()),
                |actions: &mut crate::action::ActionStore| put_public_action(actions, action),
            )
        }
    }

    pub fn admit_candidate_verification(
        &mut self,
        action: ActionExecution,
    ) -> Result<ActionExecution, ErrorInput> {
        if action.kind != ActionKey::VerifyCandidate || action.status != ActionStatus::Active {
            return Err(ActionStoreError::InvalidExecution(
                "Candidate verification requires an active original Action".into(),
            )
            .into());
        }
        let project = action.project_id.clone();
        let change = action
            .change_id
            .clone()
            .ok_or("Gate Action requires a Change")?;
        self.edit_change_domains(
            &project,
            &change,
            &[],
            &[],
            |authority, actions: &mut crate::action::ActionStore| {
                authority.ensure_change_mutable(
                    &change,
                    crate::authority::cleanup::OrdinaryMutationOperation::Execution,
                )?;
                authority.require_registered_workspace_recovery(&project, &change)?;
                let current = authority
                    .changes
                    .get(&change)
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
                if current.stage != Stage::Running
                    || current.attempt_id != action.attempt_id
                    || action
                        .material_basis
                        .as_ref()
                        .is_none_or(|basis| basis.is_empty())
                    || action
                        .configuration_basis
                        .as_ref()
                        .is_none_or(|basis| basis.is_empty())
                {
                    return Err(ActionStoreError::InvalidExecution(
                        "Candidate verification lost its Running Attempt basis".into(),
                    )
                    .into());
                }
                if actions.execution(&action.id).is_some() {
                    return Err(ActionStoreError::InvalidExecution(
                        "verification command already admitted".into(),
                    )
                    .into());
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }

    pub fn update_action(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
        revision: Option<u64>,
        at: u64,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        let reference = self
            .action_execution(project, id)?
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        let selection = if reference.kind == ActionKey::ImplementChange {
            reference
                .change_id
                .map(RecordSelection::Change)
                .unwrap_or_else(|| RecordSelection::Action(id.clone()))
        } else {
            RecordSelection::Action(id.clone())
        };
        self.edit_domains(project, &selection, |actions: &mut ActionStore| {
            let current = actions
                .execution(id)
                .cloned()
                .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
            if let Some(expected) = revision
                && expected != current.revision
            {
                return Err(ActionStoreError::StaleRevision {
                    expected,
                    actual: current.revision,
                }
                .into());
            }
            let mut next = current.clone();
            update(&mut next)?;
            if serde_json::to_value(&next)? == serde_json::to_value(&current)? {
                return Ok(current);
            }
            validate_public_action_update(&current, &next)?;
            next.updated_at_ms = at.max(current.updated_at_ms);
            actions.put(next).map_err(ErrorInput::from)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_ready_request(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
        key: &str,
        requester: &SessionId,
        turn: &TurnId,
        commit_message: &str,
        work_report: &crate::work_round::WorkReport,
        at: u64,
    ) -> Result<(ReadyRequest, bool), ErrorInput> {
        let reference = self
            .action_receipts(project, id)?
            .execution(id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        let change = reference
            .change_id
            .ok_or("Ready request requires its Change")?;
        self.edit_change_domains(
            project,
            &change,
            &[],
            &[],
            |authority,
             (actions, rounds): &mut (
                crate::action::ActionStore,
                crate::work_round::RoundStore,
            )| {
                if actions.submission(id, key).is_none() {
                    authority.require_registered_workspace_recovery(project, &change)?;
                }

                actions
                    .submit_work_round_submission(
                        rounds,
                        id,
                        key,
                        requester,
                        turn,
                        commit_message,
                        work_report,
                        at,
                    )
                    .map_err(ErrorInput::message)
            },
        )
    }

    pub fn settle_ready_request(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
        key: &str,
        result: Result<Value, ErrorInput>,
        at: u64,
    ) -> Result<(), ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(id.clone()),
            |actions: &mut crate::action::ActionStore| {
                let request = actions
                    .submission(id, key)
                    .ok_or("Ready request disappeared")?;
                if request.status != ReadyRequestStatus::Working {
                    return Ok(());
                }
                actions
                    .finish_submission(id, key, result, at)
                    .map(|_| ())
                    .map_err(ErrorInput::message)
            },
        )
    }

    pub fn prepare_action_commit(&mut self, commit: ActionCommit) -> Result<(), ErrorInput> {
        if commit.execution.kind != ActionKey::IntegratePreview
            || !matches!(
                commit.postcondition,
                crate::action::commit::ActionPostcondition::ProjectFiles { .. }
            )
        {
            return Err(ActionStoreError::InvalidExecution(
                "External file commit requires its project integration Action".into(),
            )
            .into());
        }
        let project = commit.execution.project_id.clone();
        let scope = RecordSelection::Action(commit.execution.id.clone());
        self.edit_domains(
            &project,
            &scope,
            |actions: &mut crate::action::ActionStore| {
                actions.prepare_commit(commit).map_err(ErrorInput::from)
            },
        )
    }

    pub fn finish_action_commit(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(id.clone()),
            |actions: &mut crate::action::ActionStore| {
                if actions
                    .pending_commits()
                    .iter()
                    .any(|pending| &pending.execution.id == id)
                {
                    actions.finish_commit(id).map_err(ErrorInput::from)
                } else {
                    actions
                        .execution(id)
                        .cloned()
                        .ok_or_else(|| ActionStoreError::NotFound(id.clone()).into())
                }
            },
        )
    }

    pub fn begin_project_files_commit(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(id.clone()),
            |actions: &mut crate::action::ActionStore| {
                actions
                    .begin_project_files_commit(id, at)
                    .map_err(ErrorInput::from)
            },
        )
    }

    pub fn record_project_files_failure(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
        at: u64,
        code: crate::action::ErrorCode,
        diagnostic: Value,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(id.clone()),
            |actions: &mut crate::action::ActionStore| {
                actions
                    .record_project_files_failure(id, at, code, diagnostic)
                    .map_err(ErrorInput::from)
            },
        )
    }

    pub fn clear_definition_next_action(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(), ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(mut action) = actions
                    .executions_for_project(project)
                    .into_iter()
                    .rev()
                    .find(|action| {
                        action.change_id.as_ref() == Some(change)
                            && action.kind == ActionKey::DefineChange
                    })
                {
                    action.next_action = None;
                    actions.put(action)?;
                }
                Ok(())
            },
        )
    }
}

fn put_public_action(
    actions: &mut ActionStore,
    action: ActionExecution,
) -> Result<ActionExecution, ErrorInput> {
    if action.kind == ActionKey::AdmitEvidence
        || (action.kind == ActionKey::VerifyCandidate && action.status != ActionStatus::Active)
    {
        return Err(ActionStoreError::InvalidExecution(
            "Proof settlement requires its joint domain command".into(),
        )
        .into());
    }
    if let Some(current) = actions.execution(&action.id) {
        if serde_json::to_value(current)? == serde_json::to_value(&action)? {
            return Ok(current.clone());
        }
        validate_public_action_update(current, &action)?;
        if current.revision != action.revision {
            return Err(ActionStoreError::StaleRevision {
                expected: action.revision,
                actual: current.revision,
            }
            .into());
        }
    }
    actions.put(action).map_err(ErrorInput::from)
}

fn validate_public_action_update(
    current: &ActionExecution,
    next: &ActionExecution,
) -> Result<(), ErrorInput> {
    if next.id != current.id
        || next.project_id != current.project_id
        || next.change_id != current.change_id
        || next.kind != current.kind
        || next.attempt_id != current.attempt_id
        || next.session_id != current.session_id
        || next.material_basis != current.material_basis
        || next.configuration_basis != current.configuration_basis
        || next.supersedes_execution_id != current.supersedes_execution_id
    {
        return Err(
            ActionStoreError::InvalidExecution("Action identity or basis changed".into()).into(),
        );
    }
    if current.kind == ActionKey::ImplementChange && current.status == ActionStatus::NeedsInput {
        return Err(ActionStoreError::InvalidExecution(
            "Human blocker settlement requires its decision command".into(),
        )
        .into());
    }
    if next.kind == ActionKey::AdmitEvidence
        || (next.kind == ActionKey::VerifyCandidate && next.status != current.status)
    {
        return Err(ActionStoreError::InvalidExecution(
            "Proof settlement requires its joint domain command".into(),
        )
        .into());
    }
    Ok(())
}
