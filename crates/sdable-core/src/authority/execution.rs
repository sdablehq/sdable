use super::*;

impl AuthorityStore {
    #[allow(clippy::too_many_arguments)]
    pub fn begin_running_with_basis(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        workspace_id: WorkspaceId,
        destination_ref: String,
        destination_head: String,
        semantic_fingerprint: String,
        effective_principle_keys: Vec<String>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "begin-running-with-basis|{}|{}|{}|{}|{}|{}|{}|{}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            attempt_id.as_str(),
            workspace_id.as_str(),
            destination_ref,
            destination_head,
            semantic_fingerprint,
            effective_principle_keys
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if change.revision != expected_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: change.revision,
            });
        }
        if change.stage != Stage::Draft {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Running,
            });
        }
        change.verify_legacy_scope()?;
        if (change.legacy_scope.is_some()
            || !change.draft_originals.is_empty()
            || !change.references().is_empty())
            && first_start_plan_issue(&change).is_some()
        {
            return Err(AuthorityError::ExecutionNotPrepared(change_id.clone()));
        }
        if !change_has_saved_content(&change.description) {
            return Err(AuthorityError::EmptyChangeContent);
        }
        if change.frozen_definition.is_some() || change.attempt_id.is_some() {
            return Err(AuthorityError::ExecutionNotPrepared(change_id.clone()));
        }
        if change.workspace.id.as_ref() != Some(&workspace_id) {
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        if self.attempts.contains_key(&attempt_id) {
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        if let Some(expected_ref) = &change.destination_ref
            && expected_ref != &destination_ref
        {
            return Err(AuthorityError::CommandPayloadMismatch(command_id));
        }

        let now_ms = self.command_time_ms()?;
        let attempt = AttemptRecord {
            id: attempt_id.clone(),
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            target_ref: destination_ref.clone(),
            workspace_id: Some(workspace_id),
            legacy_worktree_path: None,
            legacy_allocation_receipt_id: None,
            state: AttemptState::Bound,
        };
        self.attempts.insert(attempt_id.clone(), attempt);
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        if change.destination_ref.is_none() {
            change.destination_ref = Some(destination_ref.clone());
        }
        change.enter_stage(Stage::Running, now_ms);
        change.execution_state = ExecutionState::Active;
        change.attempt_id = Some(attempt_id);
        change.workspace.state = WorkspaceState::Active;
        change.workspace.base_ref = Some(destination_ref.clone());
        change.workspace.base_head = Some(destination_head.clone());
        change.workspace.revision += 1;
        change.frozen_definition = Some(FrozenDefinition {
            revision: change.revision,
            destination_ref,
            destination_head,
            semantic_fingerprint,
            spec_keys: change.spec_keys.clone(),
            requirement_keys: change.requirement_keys.clone(),
            principle_keys: effective_principle_keys,
        });
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn discard_draft_preparation(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let current = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &current.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if current.stage != Stage::Draft {
            return Err(AuthorityError::InvalidTransition {
                from: current.stage,
                to: Stage::Draft,
            });
        }
        if let Some(attempt_id) = current.attempt_id.as_ref()
            && let Some(attempt) = self.attempts.get_mut(attempt_id)
        {
            attempt.state = AttemptState::Retired;
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        if change.frozen_definition.is_none()
            && change.attempt_id.is_none()
            && change.workspace.state == WorkspaceState::Planned
        {
            return Ok(change.clone());
        }
        change.frozen_definition = None;
        change.attempt_id = None;
        change.workspace.state = WorkspaceState::Planned;
        change.workspace.base_ref = None;
        change.workspace.base_head = None;
        change.workspace.revision += 1;
        Ok(change.clone())
    }

    pub fn begin_running(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "transition|{}|{}|{}|{:?}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            Stage::Running,
            TransitionOwner::C1
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if change.revision != expected_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: change.revision,
            });
        }
        if change.stage != Stage::Draft {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Running,
            });
        }
        let prepared = change.frozen_definition.is_some()
            && change
                .attempt_id
                .as_ref()
                .and_then(|attempt_id| self.attempts.get(attempt_id))
                .is_some_and(|attempt| attempt.state == AttemptState::Bound);
        if !prepared {
            return Err(AuthorityError::ExecutionNotPrepared(change_id.clone()));
        }
        self.transition(
            project_id,
            change_id,
            command_id,
            expected_revision,
            Stage::Running,
            TransitionOwner::C1,
        )
    }

    pub fn stop_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, AuthorityError> {
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "stop-change|{}|{}|{}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if change.stage != Stage::Running {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: change.stage,
            });
        }
        if change.execution_state == ExecutionState::Idle {
            self.record_command(command_id, &payload, CommandOutcome::Change(change.clone()));
            return Ok(change);
        }
        if change.execution_state != ExecutionState::Active {
            return Err(AuthorityError::InvalidExecutionState {
                expected: ExecutionState::Active,
                actual: change.execution_state,
            });
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change.execution_state = ExecutionState::Idle;
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn resume_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let payload = format!(
            "resume-change|{}|{}|{}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        self.require_registered_workspace_recovery(project_id, change_id)?;
        if change.stage != Stage::Running {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: change.stage,
            });
        }
        if change.execution_state == ExecutionState::Active {
            self.record_command(command_id, &payload, CommandOutcome::Change(change.clone()));
            return Ok(change);
        }
        if change.execution_state != ExecutionState::Idle {
            return Err(AuthorityError::InvalidExecutionState {
                expected: ExecutionState::Idle,
                actual: change.execution_state,
            });
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change.execution_state = ExecutionState::Active;
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn stop_all(
        &mut self,
        project_id: &ProjectId,
        command_id: CommandId,
    ) -> Result<Vec<ChangeRecord>, AuthorityError> {
        let payload = format!("stop-all|{}", project_id.as_str());
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Changes(changes) => Ok(changes),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        let change_ids: Vec<ChangeId> = self
            .changes
            .values()
            .filter(|change| {
                &change.project_id == project_id
                    && change.stage == Stage::Running
                    && change.execution_state == ExecutionState::Active
            })
            .map(|change| change.id.clone())
            .collect();
        let mut stopped = Vec::with_capacity(change_ids.len());
        for change_id in change_ids {
            let change = self
                .changes
                .get_mut(&change_id)
                .expect("change collected above");
            change.execution_state = ExecutionState::Idle;
            stopped.push(change.clone());
        }
        self.restart_project(project_id);
        self.record_command(
            command_id,
            &payload,
            CommandOutcome::Changes(stopped.clone()),
        );
        Ok(stopped)
    }

    pub fn reserve_attempt(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        attempt_id: AttemptId,
        target_ref: String,
        workspace_id: WorkspaceId,
    ) -> Result<AttemptRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Execution,
        )?;
        let payload = format!(
            "reserve-attempt|{}|{}|{}|{}|{}|{}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            attempt_id.as_str(),
            target_ref,
            workspace_id.as_str()
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Attempt(attempt) => Ok(attempt),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if change.revision != expected_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: change.revision,
            });
        }
        if change.workspace.id.as_ref() != Some(&workspace_id) {
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        if let Some(existing) = self.attempts.get(&attempt_id) {
            if existing.change_id == *change_id
                && existing.target_ref == target_ref
                && existing.workspace_id.as_ref() == Some(&workspace_id)
            {
                return Ok(existing.clone());
            }
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        if change.attempt_id.is_some() {
            return Err(AuthorityError::AttemptConflict(attempt_id));
        }
        let attempt = AttemptRecord {
            id: attempt_id.clone(),
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            target_ref,
            workspace_id: Some(workspace_id),
            legacy_worktree_path: None,
            legacy_allocation_receipt_id: None,
            state: AttemptState::Bound,
        };
        self.attempts.insert(attempt_id, attempt.clone());
        self.changes
            .get_mut(change_id)
            .expect("change checked above")
            .attempt_id = Some(attempt.id.clone());
        self.record_command(
            command_id,
            &payload,
            CommandOutcome::Attempt(attempt.clone()),
        );
        Ok(attempt)
    }
}

#[cfg(test)]
mod tests;
