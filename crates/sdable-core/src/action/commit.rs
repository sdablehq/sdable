use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ActionPostcondition {
    ProjectFiles { files: Vec<ProjectFileChange> },
    DefinitionTurn { turn_id: crate::session::TurnId },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFileChange {
    pub path: std::path::PathBuf,
    pub before: Option<String>,
    pub after: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionCommit {
    pub execution: ActionExecution,
    pub postcondition: ActionPostcondition,
}
impl ActionStore {
    pub fn pending_commits(&self) -> Vec<ActionCommit> {
        self.pending_commits.values().cloned().collect()
    }
    pub fn has_pending_commit(&self, project: &ProjectId, change: &ChangeId) -> bool {
        self.pending_commits.values().any(|c| {
            matches!(c.postcondition, ActionPostcondition::ProjectFiles { .. })
                && &c.execution.project_id == project
                && c.execution.change_id.as_ref() == Some(change)
        })
    }
    pub fn prepare_commit(&mut self, commit: ActionCommit) -> Result<(), ActionStoreError> {
        commit.validate()?;
        Self::validate_governance_binding_transition(
            self.executions.get(&commit.execution.id),
            &commit.execution,
        )?;
        crate::authority::decisions::validate_action_decision_update(
            self.executions.get(&commit.execution.id),
            &commit.execution,
        )?;
        self.validate_identity_and_objective(&commit.execution)?;
        if let Some(current) = self.executions.get(&commit.execution.id) {
            if current.revision != commit.execution.revision {
                return Err(ActionStoreError::StaleRevision {
                    expected: commit.execution.revision,
                    actual: current.revision,
                });
            }
        }
        if let Some(prior) = self.pending_commits.get(&commit.execution.id) {
            if serde_json::to_vec(prior).map_err(|e| ActionStoreError::Persistence(e.into()))?
                != serde_json::to_vec(&commit)
                    .map_err(|e| ActionStoreError::Persistence(e.into()))?
            {
                return Err(ActionStoreError::InvalidExecution(
                    "Pending Action commit changed".into(),
                ));
            }
            return Ok(());
        }
        self.pending_commits
            .insert(commit.execution.id.clone(), commit);
        Ok(())
    }
    pub fn begin_project_files_commit(
        &mut self,
        id: &ActionExecutionId,
        now_ms: u64,
    ) -> Result<ActionExecution, ActionStoreError> {
        let commit = self
            .pending_commits
            .get(id)
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        if !matches!(
            commit.postcondition,
            ActionPostcondition::ProjectFiles { .. }
        ) {
            return Err(ActionStoreError::InvalidExecution(
                "Not a ProjectFiles commit".into(),
            ));
        }
        let mut active = commit.execution.clone();
        active.revision = self.executions.get(id).map_or(Ok(0), |prior| {
            prior
                .revision
                .checked_add(1)
                .ok_or_else(|| ActionStoreError::InvalidExecution("revision exhausted".into()))
        })?;
        active.status = ActionStatus::Active;
        active.updated_at_ms = now_ms;
        active.error_code = None;
        active.result_summary = None;
        active.result_reason = None;
        active.blocker = None;
        active.recoverable = false;
        for step in &mut active.steps {
            step.status = ActionStepStatus::Active;
        }
        Self::validate_governance_binding_transition(self.executions.get(id), &active)?;
        active
            .validate()
            .map_err(ActionStoreError::InvalidExecution)?;
        self.executions.insert(id.clone(), active.clone());
        Ok(active)
    }

    pub fn record_project_files_failure(
        &mut self,
        id: &ActionExecutionId,
        now_ms: u64,
        code: ErrorCode,
        diagnostic: serde_json::Value,
    ) -> Result<ActionExecution, ActionStoreError> {
        let commit = self.pending_commits.get(id).cloned().ok_or_else(|| {
            ActionStoreError::InvalidExecution("Not a pending ProjectFiles commit".into())
        })?;
        if !matches!(
            commit.postcondition,
            ActionPostcondition::ProjectFiles { .. }
        ) {
            return Err(ActionStoreError::InvalidExecution(
                "Not a pending ProjectFiles commit".into(),
            ));
        }
        let mut action = self
            .executions
            .get(id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        action.status = ActionStatus::Failed;
        action.updated_at_ms = now_ms;
        action.error_code = Some(code);
        action.result_summary = Some(diagnostic);
        action.blocker = Some("actionExecution.interrupted".into());
        action.recoverable = true;
        for step in &mut action.steps {
            if step.status == ActionStepStatus::Active {
                step.status = ActionStepStatus::Failed;
            }
        }
        action.revision = action
            .revision
            .checked_add(1)
            .ok_or_else(|| ActionStoreError::InvalidExecution("revision exhausted".into()))?;
        Self::validate_governance_binding_transition(Some(&commit.execution), &action)?;
        self.executions.insert(id.clone(), action.clone());
        Ok(action)
    }

    pub fn finish_commit(
        &mut self,
        id: &ActionExecutionId,
    ) -> Result<ActionExecution, ActionStoreError> {
        let commit = self
            .pending_commits
            .get(id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        self.pending_commits.remove(id);
        match self.put(commit.execution.clone()) {
            Ok(result) => Ok(result),
            Err(error) => {
                self.pending_commits.insert(id.clone(), commit);
                Err(error)
            }
        }
    }
}

impl ActionCommit {
    pub(crate) fn validate(&self) -> Result<(), ActionStoreError> {
        let action = &self.execution;
        action
            .validate()
            .map_err(ActionStoreError::InvalidExecution)?;
        let valid = match &self.postcondition {
            ActionPostcondition::DefinitionTurn { turn_id } => {
                action.kind == ActionKey::DefineChange
                    && action.session_id.is_some()
                    && !turn_id.as_str().is_empty()
            }
            ActionPostcondition::ProjectFiles { files } => {
                action.kind == ActionKey::IntegratePreview
                    && action.status == ActionStatus::Completed
                    && action.material_basis.is_some()
                    && files.iter().all(|f| f.path.is_absolute())
            }
        };
        if valid {
            Ok(())
        } else {
            Err(ActionStoreError::InvalidExecution(
                "Postcondition does not match its Action".into(),
            ))
        }
    }
}
