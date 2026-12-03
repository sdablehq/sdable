use super::*;
#[cfg(test)]
use std::{io, path::Path};

#[derive(Debug, Clone)]
pub enum ActionStoreError {
    NotFound(ActionExecutionId),
    StaleRevision { expected: u64, actual: u64 },
    Persistence(crate::error::ErrorInput),
    InvalidExecution(String),
    GovernanceBindingConflict(String),
    IdentityConflict(Box<crate::error::ScopedError>),
    ActiveObjectiveConflict(Box<crate::error::ScopedError>),
}

impl std::fmt::Display for ActionStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "action execution not found: {}", id.as_str()),
            Self::StaleRevision { expected, actual } => write!(
                f,
                "stale action execution revision: expected {expected}, actual {actual}"
            ),
            Self::InvalidExecution(message) | Self::GovernanceBindingConflict(message) => {
                write!(f, "invalid action execution: {message}")
            }
            Self::IdentityConflict(diagnostic) | Self::ActiveObjectiveConflict(diagnostic) => {
                write!(f, "invalid action execution: {diagnostic}")
            }
            Self::Persistence(message) => {
                write!(
                    f,
                    "action execution persistence failed: {}",
                    message.as_error()
                )
            }
        }
    }
}

impl std::error::Error for ActionStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Persistence(cause) => Some(cause.as_error()),
            Self::IdentityConflict(diagnostic) | Self::ActiveObjectiveConflict(diagnostic) => {
                Some(diagnostic.as_ref())
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionStore {
    pub(crate) executions: BTreeMap<ActionExecutionId, ActionExecution>,
    #[serde(default)]
    pub(crate) submissions: BTreeMap<String, crate::work_round::WorkRoundSubmission>,
    #[serde(default)]
    pub(crate) pending_commits: BTreeMap<ActionExecutionId, super::commit::ActionCommit>,
}

impl ActionStore {
    pub(super) fn validate_governance_binding_transition(
        previous: Option<&ActionExecution>,
        next: &ActionExecution,
    ) -> Result<(), ActionStoreError> {
        let previous_anchor = previous
            .map(ActionExecution::governance_binding)
            .transpose()
            .map_err(ActionStoreError::GovernanceBindingConflict)?
            .flatten();
        let next_anchor = next
            .governance_binding()
            .map_err(ActionStoreError::GovernanceBindingConflict)?;
        match (previous_anchor, next_anchor) {
            (Some(previous), Some(next)) if previous == next => Ok(()),
            (Some(_), Some(_)) | (Some(_), None) => Err(
                ActionStoreError::GovernanceBindingConflict(
                    "existing governance binding cannot be removed or changed".into(),
                ),
            ),
            (None, Some(_)) => Err(ActionStoreError::GovernanceBindingConflict(
                "governance binding requires the dedicated Definition transition".into(),
            )),
            (None, None) => Ok(()),
        }
    }

    pub(super) fn validate_identity_and_objective(
        &self,
        next: &ActionExecution,
    ) -> Result<(), ActionStoreError> {
        if let Some(current) = self.executions.get(&next.id)
            && (current.project_id != next.project_id
                || current.change_id != next.change_id
                || current.kind != next.kind)
        {
            let mut diagnostic = crate::error::ErrorScope::named("actionIdentityConflict")
                .message("Action identity changed");
            diagnostic.context = serde_json::json!({
                "executionId": next.id,
                "expected": {"projectId": current.project_id, "changeId": current.change_id, "kind": current.kind},
                "actual": {"projectId": next.project_id, "changeId": next.change_id, "kind": next.kind},
            });
            return Err(ActionStoreError::IdentityConflict(Box::new(diagnostic)));
        }
        if next.kind == ActionKey::ImplementChange
            && next.status == ActionStatus::Active
            && let Some(prior) = self.executions.values().find(|prior| {
                prior.id != next.id
                    && prior.kind == next.kind
                    && prior.project_id == next.project_id
                    && prior.change_id == next.change_id
                    && prior.status == ActionStatus::Active
            })
        {
            let mut diagnostic = crate::error::ErrorScope::named("actionActiveObjectiveConflict")
                .message("Change already owns an active ImplementChange objective");
            diagnostic.context = serde_json::json!({
                "projectId": next.project_id, "changeId": next.change_id,
                "executionId": next.id, "activeExecutionId": prior.id,
            });
            return Err(ActionStoreError::ActiveObjectiveConflict(Box::new(
                diagnostic,
            )));
        }
        if matches!(
            next.kind,
            ActionKey::ApproveAndRun | ActionKey::ResumeChange
        ) && next.status == ActionStatus::Active
            && self.executions.get(&next.id).is_none()
            && let Some(change) = next.change_id.as_ref()
        {
            let previous: Vec<_> = self
                .executions
                .values()
                .filter(|item| {
                    item.project_id == next.project_id
                        && item.change_id.as_ref() == Some(change)
                        && matches!(
                            item.kind,
                            ActionKey::ApproveAndRun | ActionKey::ResumeChange
                        )
                })
                .cloned()
                .collect();
            let busy = previous
                .iter()
                .any(|item| item.status == ActionStatus::Active)
                || crate::action::startup::unfinished_plan(&previous, &next.project_id, change)
                    .map_or(true, |item| item.is_some());
            if busy {
                let mut diagnostic =
                    crate::error::ErrorScope::named("actionActiveObjectiveConflict")
                        .message("Change already owns an unfinished startup plan");
                diagnostic.context = serde_json::json!({"projectId": next.project_id, "changeId": change, "executionId": next.id});
                return Err(ActionStoreError::ActiveObjectiveConflict(Box::new(
                    diagnostic,
                )));
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, ActionStoreError> {
        match fs::read_to_string(path) {
            Ok(contents) => {
                let store: Self = serde_json::from_str(&contents)
                    .map_err(|error| ActionStoreError::Persistence(error.into()))?;
                for execution in store.executions.values() {
                    execution.validate().map_err(|error| {
                        ActionStoreError::Persistence(crate::error::ErrorInput::message(error))
                    })?;
                }
                for (id, commit) in &store.pending_commits {
                    commit.validate()?;
                    if id != &commit.execution.id {
                        return Err(ActionStoreError::Persistence(
                            "Pending Action key mismatch".into(),
                        ));
                    }
                }
                Ok(store)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ActionStoreError::Persistence(error.into())),
        }
    }

    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), ActionStoreError> {
        for execution in self.executions.values() {
            execution.validate().map_err(|error| {
                ActionStoreError::Persistence(crate::error::ErrorInput::message(error))
            })?;
        }
        for commit in self.pending_commits.values() {
            commit.validate()?;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| ActionStoreError::Persistence(error.into()))?;
        }
        let contents = serde_json::to_string_pretty(self)
            .map_err(|error| ActionStoreError::Persistence(error.into()))?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, contents)
            .map_err(|error| ActionStoreError::Persistence(error.into()))?;
        fs::rename(&temporary, path).map_err(|error| ActionStoreError::Persistence(error.into()))
    }

    pub fn executions_for_project(&self, project_id: &ProjectId) -> Vec<ActionExecution> {
        self.executions
            .values()
            .filter(|execution| &execution.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn session_change_bindings(&self) -> Vec<(ProjectId, SessionId, ChangeId)> {
        self.executions
            .values()
            .filter_map(|execution| {
                Some((
                    execution.project_id.clone(),
                    execution.session_id.clone()?,
                    execution.change_id.clone()?,
                ))
            })
            .collect()
    }

    pub fn execution(&self, id: &ActionExecutionId) -> Option<&ActionExecution> {
        self.executions.get(id)
    }

    pub fn remove(&mut self, id: &ActionExecutionId) -> Option<ActionExecution> {
        let removed = self.executions.remove(id)?;
        self.submissions
            .retain(|_, request| request.execution_id != *id);
        Some(removed)
    }

    pub fn delete_for_change(&mut self, project_id: &ProjectId, change_id: &ChangeId) -> usize {
        let before = self.executions.len();
        self.executions.retain(|_, execution| {
            &execution.project_id != project_id || execution.change_id.as_ref() != Some(change_id)
        });
        self.submissions
            .retain(|_, request| self.executions.contains_key(&request.execution_id));
        before - self.executions.len()
    }

    pub fn put(
        &mut self,
        mut execution: ActionExecution,
    ) -> Result<ActionExecution, ActionStoreError> {
        if self.pending_commits.contains_key(&execution.id) {
            return Err(ActionStoreError::InvalidExecution(
                "Action has an incomplete commit".into(),
            ));
        }
        crate::authority::decisions::validate_action_decision_update(
            self.executions.get(&execution.id),
            &execution,
        )?;
        Self::validate_governance_binding_transition(
            self.executions.get(&execution.id),
            &execution,
        )?;
        self.validate_identity_and_objective(&execution)?;
        execution.revision = match self.executions.get(&execution.id) {
            Some(current) => current
                .revision
                .checked_add(1)
                .ok_or_else(|| ActionStoreError::InvalidExecution("revision exhausted".into()))?,
            None => 0,
        };
        execution
            .validate()
            .map_err(ActionStoreError::InvalidExecution)?;
        self.executions
            .insert(execution.id.clone(), execution.clone());
        Ok(execution)
    }

    pub fn bind_definition_governance(
        &mut self,
        id: &ActionExecutionId,
        expected_revision: u64,
        digest: &str,
        now_ms: u64,
    ) -> Result<ActionExecution, ActionStoreError> {
        let current = self
            .executions
            .get(id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        if current.revision != expected_revision {
            return Err(ActionStoreError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        if current.kind != ActionKey::DefineChange
            || current.change_id.is_none()
            || (!current.recoverable && current.status != ActionStatus::Active)
        {
            return Err(ActionStoreError::GovernanceBindingConflict(
                "only an active or recoverable bound DefineChange Action may own a governance binding"
                    .into(),
            ));
        }
        let anchor = GovernanceBindingAnchor {
            version: 1,
            digest: digest.to_owned(),
            action_execution_id: current.id.as_str().to_owned(),
        };
        let mut next = current.clone();
        if let Some(existing) = current
            .governance_binding()
            .map_err(ActionStoreError::GovernanceBindingConflict)?
        {
            if existing == anchor {
                return Ok(current);
            }
            return Err(ActionStoreError::GovernanceBindingConflict(
                "existing governance binding cannot be changed".into(),
            ));
        }
        let mut summary = match next.result_summary.take() {
            Some(serde_json::Value::Object(summary)) => summary,
            None => serde_json::Map::new(),
            Some(_) => {
                return Err(ActionStoreError::GovernanceBindingConflict(
                    "governance-bound result summary must be an object".into(),
                ));
            }
        };
        summary.insert(
            GOVERNANCE_BINDING_KEY.into(),
            serde_json::to_value(anchor).map_err(|error| {
                ActionStoreError::GovernanceBindingConflict(error.to_string())
            })?,
        );
        next.result_summary = Some(serde_json::Value::Object(summary));
        next.updated_at_ms = now_ms;
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or_else(|| ActionStoreError::InvalidExecution("revision exhausted".into()))?;
        next.validate()
            .map_err(ActionStoreError::InvalidExecution)?;
        crate::authority::decisions::validate_action_decision_update(Some(&current), &next)?;
        self.validate_identity_and_objective(&next)?;
        self.executions.insert(id.clone(), next.clone());
        Ok(next)
    }

    pub fn interrupt_active_candidate_verifications(
        &mut self,
        now_ms: u64,
    ) -> Vec<ActionExecution> {
        let mut interrupted = Vec::new();
        for execution in self.executions.values_mut().filter(|execution| {
            execution.kind == ActionKey::VerifyCandidate
                && execution.status == ActionStatus::Active
                && (!self.pending_commits.contains_key(&execution.id)
                    || self
                        .pending_commits
                        .get(&execution.id)
                        .is_some_and(|commit| {
                            matches!(
                                commit.postcondition,
                                super::commit::ActionPostcondition::ProjectFiles { .. }
                            )
                        }))
        }) {
            execution.status = ActionStatus::Cancelled;
            execution.updated_at_ms = now_ms;
            execution.error_code = Some(ErrorCode::new(90_003));
            execution.recoverable = true;
            execution.result_reason =
                Some("Candidate gate was interrupted before Host recorded completion".to_string());
            execution.blocker = Some("actionExecution.interrupted".into());
            for step in &mut execution.steps {
                if step.status == ActionStepStatus::Active {
                    step.status = ActionStepStatus::Failed;
                }
            }
            execution.revision += 1;
            interrupted.push(execution.clone());
        }
        interrupted
    }

    pub fn interrupt_active(&mut self, now_ms: u64, error_code: ErrorCode) -> Vec<ActionExecution> {
        self.recover_submissions(now_ms, &std::collections::BTreeSet::new());
        self.interrupt_active_executions(now_ms, error_code)
    }

    pub fn interrupt_active_protecting(
        &mut self,
        now_ms: u64,
        error_code: ErrorCode,
        protected_submissions: &std::collections::BTreeSet<String>,
    ) -> Vec<ActionExecution> {
        self.recover_submissions(now_ms, protected_submissions);
        self.interrupt_active_executions(now_ms, error_code)
    }

    fn interrupt_active_executions(
        &mut self,
        now_ms: u64,
        error_code: ErrorCode,
    ) -> Vec<ActionExecution> {
        let mut interrupted = Vec::new();
        for execution in self.executions.values_mut().filter(|execution| {
            execution.status == ActionStatus::Active
                && (!self.pending_commits.contains_key(&execution.id)
                    || self
                        .pending_commits
                        .get(&execution.id)
                        .is_some_and(|commit| {
                            matches!(
                                commit.postcondition,
                                super::commit::ActionPostcondition::ProjectFiles { .. }
                            )
                        }))
        }) {
            execution.status = ActionStatus::Failed;
            execution.updated_at_ms = now_ms;
            if execution.failure_diagnostic().is_none() {
                execution.error_code = Some(error_code);
                execution.result_reason = Some(
                    "Host restarted before the action produced a terminal receipt".to_string(),
                );
            }
            execution.recoverable = true;
            execution.blocker = Some("actionExecution.interrupted".into());
            for step in &mut execution.steps {
                if step.status == ActionStepStatus::Active {
                    step.status = ActionStepStatus::Failed;
                }
            }
            execution.revision += 1;
            interrupted.push(execution.clone());
        }
        interrupted
    }

    pub fn update<F>(
        &mut self,
        id: &ActionExecutionId,
        expected_revision: u64,
        now_ms: u64,
        update: F,
    ) -> Result<ActionExecution, ActionStoreError>
    where
        F: FnOnce(&mut ActionExecution),
    {
        if self.pending_commits.contains_key(id) {
            return Err(ActionStoreError::InvalidExecution(
                "Action has an incomplete commit".into(),
            ));
        }
        let mut execution = self
            .executions
            .get(id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        if execution.revision != expected_revision {
            return Err(ActionStoreError::StaleRevision {
                expected: expected_revision,
                actual: execution.revision,
            });
        }
        update(&mut execution);
        execution.updated_at_ms = now_ms;
        execution.revision = execution
            .revision
            .checked_add(1)
            .ok_or_else(|| ActionStoreError::InvalidExecution("revision exhausted".into()))?;
        if &execution.id != id {
            return Err(ActionStoreError::InvalidExecution(
                "update cannot change Action identity".into(),
            ));
        }
        execution
            .validate()
            .map_err(ActionStoreError::InvalidExecution)?;
        Self::validate_governance_binding_transition(self.executions.get(id), &execution)?;
        crate::authority::decisions::validate_action_decision_update(
            self.executions.get(&execution.id),
            &execution,
        )?;
        self.validate_identity_and_objective(&execution)?;
        self.executions.insert(id.clone(), execution.clone());
        Ok(execution)
    }
}
