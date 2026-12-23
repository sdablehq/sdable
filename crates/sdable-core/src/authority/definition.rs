use super::*;

impl AuthorityStore {
    pub fn set_draft_observation(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        ref_name: String,
        commit: String,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        let change = self
            .changes
            .get_mut(change_id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if change.stage != Stage::Draft || change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        change.destination_ref = Some(ref_name.clone());
        change.observation = Some(DraftGitObservation { ref_name, commit });
        Ok(change.clone())
    }

    pub fn update_change_draft(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        title: String,
        description: String,
        spec_keys: Vec<String>,
        requirement_keys: Vec<String>,
        principle_keys: Vec<String>,
        destination_ref: Option<String>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.update_draft_definition(
            project_id,
            change_id,
            command_id,
            expected_revision,
            title,
            description,
            spec_keys,
            requirement_keys,
            principle_keys,
            destination_ref,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_draft_definition(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        title: String,
        description: String,
        spec_keys: Vec<String>,
        requirement_keys: Vec<String>,
        principle_keys: Vec<String>,
        destination_ref: Option<String>,
        delivery: Option<delivery::DeliveryDefinition>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        if title.trim().is_empty() {
            return Err(AuthorityError::EmptyChangeTitle);
        }
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if !requirement_keys.is_empty() {
            return Err(AuthorityError::DraftRequirementsUnsupported);
        }
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let mut payload = format!(
            "update-draft|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            title,
            description,
            spec_keys,
            requirement_keys,
            principle_keys,
            destination_ref,
        );
        if let Some(next) = &delivery {
            next.validate()?;
            payload.push_str(&next.fingerprint());
        }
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
                to: Stage::Draft,
            });
        }
        if change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        let title = title.trim().to_string();
        let description = description.trim().to_string();
        let destination_ref = destination_ref
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let definition_inputs_changed = change.description != description
            || change.destination_ref != destination_ref
            || change.spec_keys != spec_keys
            || change.principle_keys != principle_keys;
        let delivery_changed = delivery
            .as_ref()
            .is_some_and(|d| change.delivery.as_ref() != Some(d));
        if delivery_changed
            && change.delivery.is_some()
            && change.definition_documents.is_none()
            && change.definition_fingerprint.is_none()
        {
            return Err(AuthorityError::ContentDecode(
                "Finish saving the original workflow before changing delivery scope".into(),
            ));
        }
        let material_changed =
            definition_inputs_changed || change.title != title || delivery_changed;
        let invalidate_workspace = definition_inputs_changed
            && (change.workspace.state != WorkspaceState::Planned
                || change.workspace.base_ref.is_some()
                || change.workspace.base_head.is_some());
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change.title = title;
        if change.definition_documents.is_none() {
            change.open_spec_change_name = Some(open_spec_change_name(&change.title, &change.id));
        }
        let plain = change.definition_documents.is_none()
            && change.definition_fingerprint.is_some()
            && change.delivery.is_some();
        if plain
            && let Some(d) = change.delivery.as_mut()
            && d.plan == change.description
            && !description.is_empty()
        {
            d.plan = description.clone();
        }
        change.description = description;
        change.spec_keys = spec_keys;
        change.principle_keys = principle_keys;
        change.destination_ref = destination_ref;
        if definition_inputs_changed {
            invalidate_definition(change);
        }
        if delivery_changed && let Some(next) = delivery {
            let mut outcomes = next.project(change_id);
            outcomes.extend(
                change
                    .requirements
                    .drain(..)
                    .filter(|r| r.kind != RequirementKind::Outcome),
            );
            change.requirements = outcomes;
            change.requirement_keys = change
                .requirements
                .iter()
                .map(|r| r.id.as_str().to_string())
                .collect();
            if change.definition_documents.is_none() {
                change.definition_fingerprint = Some(next.fingerprint());
            }
            change.delivery = Some(next);
            change.verify_delivery()?;
        }
        if invalidate_workspace {
            change.workspace.state = WorkspaceState::Planned;
            change.workspace.base_ref = None;
            change.workspace.base_head = None;
            change.workspace.revision += 1;
        }
        if material_changed {
            advance_material_revision(change)?;
        }
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn confirmed_definition_revision(
        &self,
        action_id: &str,
        project_id: &ProjectId,
        change_id: &ChangeId,
        accepted_revision: Revision,
    ) -> Result<Revision, AuthorityError> {
        let current = self
            .changes
            .get(change_id)
            .filter(|change| &change.project_id == project_id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        let command = CommandId::from(format!("confirm-description:{action_id}"));
        let permitted = match self.command_outcomes.get(&command) {
            Some(CommandOutcome::Change(recorded))
                if &recorded.id == change_id && &recorded.project_id == project_id =>
            {
                recorded.revision
            }
            _ => accepted_revision,
        };
        if current.revision != permitted {
            return Err(AuthorityError::StaleRevision {
                expected: permitted,
                actual: current.revision,
            });
        }
        Ok(permitted)
    }

    pub fn definition_execution_receipt(
        &self,
        action_id: &str,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Option<(ChangeRecord, bool)> {
        let command = CommandId::from(format!("materialize-definition:{action_id}"));
        let CommandOutcome::Change(recorded) = self.command_outcomes.get(&command)? else {
            return None;
        };
        if &recorded.id != change_id
            || &recorded.project_id != project_id
            || recorded.definition_fingerprint.is_none()
        {
            return None;
        }
        let current = self.changes.get(change_id)?;
        let actionable = current.stage == Stage::Draft
            && current.frozen_definition.is_none()
            && current.definition_fingerprint == recorded.definition_fingerprint;
        Some((recorded.clone(), actionable))
    }

    pub fn record_definition(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        base_ref: String,
        base_head: String,
        fingerprint: String,
        documents: DefinitionDocuments,
        spec_impacts: Vec<SpecImpact>,
        requirements: Vec<RequirementDefinition>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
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
            "record-definition|{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            base_ref,
            base_head,
            fingerprint,
            documents,
            spec_impacts,
            requirements,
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
        if change.stage != Stage::Draft || change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        let before = change.clone();
        change.workspace.state = WorkspaceState::Planned;
        change.workspace.base_ref = None;
        change.workspace.base_head = None;
        change.workspace.revision += 1;
        change.observation = Some(DraftGitObservation {
            ref_name: base_ref,
            commit: base_head,
        });
        change.definition_fingerprint = Some(fingerprint);
        change.definition_documents = Some(documents);
        change.spec_impacts = spec_impacts;
        project_definition_requirements(change, requirements)?;
        if change.definition_fingerprint != before.definition_fingerprint
            || change.definition_documents != before.definition_documents
            || change.spec_impacts != before.spec_impacts
            || change.requirements != before.requirements
            || change.requirement_keys != before.requirement_keys
        {
            advance_material_revision(change)?;
        }
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn add_draft_requirement(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        definition: RequirementDefinition,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if definition.kind != RequirementKind::VisualResult || definition.content.trim().is_empty()
        {
            return Err(AuthorityError::DraftRequirementsUnsupported);
        }
        let payload = format!(
            "add-draft-requirement|{}|{}|{}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            definition,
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
        if change.stage != Stage::Draft || change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        let identity = format!("{}|{}", change_id.as_str(), command_id.as_str());
        let content_basis = format!(
            "{:?}|{}|{:?}",
            definition.kind,
            definition.content.trim(),
            definition.scenarios
        );
        let requirement = RequirementRecord {
            id: RequirementId::from(stable_id("requirement", &identity)),
            change_id: change_id.clone(),
            kind: definition.kind,
            spec: definition.spec,
            operation: definition.operation,
            content: definition.content.trim().to_string(),
            scenarios: definition.scenarios,
            content_fingerprint: stable_id("requirement-content", &content_basis),
        };
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change.requirements.push(requirement);
        change.requirement_keys = change
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().to_string())
            .collect();
        if change.definition_documents.is_some() || change.delivery.is_none() {
            change.definition_fingerprint = None;
        }
        change.spec_impacts.clear();
        advance_material_revision(change)?;
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn remove_draft_requirement(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        requirement_id: &RequirementId,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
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
            "remove-draft-requirement|{}|{}|{}|{}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            requirement_id.as_str(),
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
        if change.stage != Stage::Draft || change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        let removable = change.requirements.iter().any(|requirement| {
            &requirement.id == requirement_id && requirement.kind == RequirementKind::VisualResult
        });
        if !removable {
            return Err(AuthorityError::DraftRequirementsUnsupported);
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        change
            .requirements
            .retain(|requirement| &requirement.id != requirement_id);
        change.requirement_keys = change
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().to_string())
            .collect();
        if change.definition_documents.is_some() || change.delivery.is_none() {
            change.definition_fingerprint = None;
        }
        change.spec_impacts.clear();
        advance_material_revision(change)?;
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub fn delete_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        let mut change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if !matches!(change.stage, Stage::Draft | Stage::Running | Stage::Ready) {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Cancelled,
            });
        }
        let now_ms = self.command_time_ms()?;
        self.clear_change_execution(&change);
        change.enter_stage(Stage::Cancelled, now_ms);
        change.execution_state = ExecutionState::Idle;
        change.attempt_id = None;
        change.candidate_basis = None;
        change.workspace.state = WorkspaceState::Removed;
        change.workspace.revision += 1;
        self.changes.insert(change_id.clone(), change.clone());
        Ok(change)
    }

    fn clear_change_execution(&mut self, change: &ChangeRecord) {
        let project_id = &change.project_id;
        let change_id = &change.id;
        let mut attempt_ids = self
            .attempts
            .values()
            .filter(|attempt| &attempt.project_id == project_id && &attempt.change_id == change_id)
            .map(|attempt| attempt.id.clone())
            .collect::<BTreeSet<_>>();
        attempt_ids.extend(change.attempt_id.iter().cloned());
        let mut receipt_ids = self
            .accept_progress
            .get(change_id)
            .into_iter()
            .flat_map(|progress| progress.steps.iter())
            .filter_map(|step| step.receipt_id.clone())
            .collect::<BTreeSet<_>>();
        receipt_ids.extend(self.receipts.iter().filter_map(|(receipt_id, receipt)| {
            (receipt.change_id.as_ref() == Some(change_id)).then(|| receipt_id.clone())
        }));

        self.attempts.retain(|_, attempt| {
            &attempt.project_id != project_id || &attempt.change_id != change_id
        });
        self.accept_progress.remove(change_id);
        self.receipts
            .retain(|receipt_id, _| !receipt_ids.contains(receipt_id));
        self.command_outcomes.retain(|_, outcome| match outcome {
            CommandOutcome::Change(record) => &record.id != change_id,
            CommandOutcome::AttentionResolution(commit) => &commit.change.id != change_id,
            CommandOutcome::Changes(records) => {
                records.retain(|record| &record.id != change_id);
                !records.is_empty()
            }
            CommandOutcome::Attempt(attempt) => !attempt_ids.contains(&attempt.id),
            CommandOutcome::Receipt(receipt) => !receipt_ids.contains(&receipt.id),
        });
        self.command_payloads
            .retain(|command_id, _| self.command_outcomes.contains_key(command_id));
    }

    pub fn remove_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        let change = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &change.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        if change.stage != Stage::Cancelled {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Cancelled,
            });
        }
        self.clear_change_execution(&change);
        self.reviews.remove_change(change_id)?;
        self.changes.remove(change_id);
        for related in self.changes.values_mut() {
            let previous_len = related.context_change_ids.len();
            related.context_change_ids.retain(|id| id != change_id);
            if related.context_change_ids.len() != previous_len {
                related.revision += 1;
            }
        }
        Ok(change)
    }

    pub fn set_context_changes(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        context_change_ids: Vec<ChangeId>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
        )?;
        let current = self
            .changes
            .get(change_id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change_id.clone()))?;
        if &current.project_id != project_id {
            return Err(AuthorityError::ProjectMismatch);
        }
        let context_change_ids =
            self.validate_context_changes(project_id, Some(change_id), context_change_ids)?;
        let payload = format!(
            "set-context-changes|{}|{}|{}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
            context_change_ids
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if current.revision != expected_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: current.revision,
            });
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        if change.context_change_ids != context_change_ids {
            invalidate_definition(change);
            change.context_change_ids = context_change_ids;
            advance_material_revision(change)?;
        }
        let result = change.clone();
        self.record_command(command_id, &payload, CommandOutcome::Change(result.clone()));
        Ok(result)
    }

    pub(super) fn validate_context_capacity(ids: &[ChangeId]) -> Result<(), AuthorityError> {
        if ids.len() > crate::session_context::CONTEXT_CHANGE_LIMIT {
            return Err(AuthorityError::InvalidContextChanges(format!(
                "at most {} are allowed",
                crate::session_context::CONTEXT_CHANGE_LIMIT
            )));
        }
        Ok(())
    }

    pub(super) fn validate_context_changes(
        &self,
        project_id: &ProjectId,
        owner_id: Option<&ChangeId>,
        ids: Vec<ChangeId>,
    ) -> Result<Vec<ChangeId>, AuthorityError> {
        use std::collections::BTreeSet;
        Self::validate_context_capacity(&ids)?;
        let mut seen = BTreeSet::new();
        for id in &ids {
            self.ensure_change_mutable(
                id,
                crate::authority::cleanup::OrdinaryMutationOperation::Definition,
            )?;
            if owner_id == Some(id) {
                return Err(AuthorityError::InvalidContextChanges(
                    "a Change cannot reference itself".into(),
                ));
            }
            if !seen.insert(id.clone()) {
                return Err(AuthorityError::InvalidContextChanges(
                    "duplicate Change reference".into(),
                ));
            }
            let related = self
                .changes
                .get(id)
                .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
            if &related.project_id != project_id {
                return Err(AuthorityError::ProjectMismatch);
            }
        }
        Ok(ids)
    }

    pub fn freeze_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
        command_id: CommandId,
        expected_revision: Revision,
        destination_ref: String,
        destination_head: String,
        semantic_fingerprint: String,
        effective_principle_keys: Vec<String>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.ensure_change_mutable(
            change_id,
            crate::authority::cleanup::OrdinaryMutationOperation::Definition,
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
            "freeze|{}|{}|{}|{}|{}|{}|{:?}",
            project_id.as_str(),
            change_id.as_str(),
            expected_revision,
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
                to: change.stage,
            });
        }
        if change.frozen_definition.is_some() {
            return Err(AuthorityError::FrozenChange(change_id.clone()));
        }
        change.verify_delivery()?;
        if !change_has_saved_content(&change.description) {
            return Err(AuthorityError::EmptyChangeContent);
        }
        if let Some(expected_ref) = &change.destination_ref {
            if expected_ref != &destination_ref {
                return Err(AuthorityError::CommandPayloadMismatch(command_id));
            }
        }
        let change = self
            .changes
            .get_mut(change_id)
            .expect("change checked above");
        if change.destination_ref.is_none() {
            change.destination_ref = Some(destination_ref.clone());
        }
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
}

pub(super) fn project_definition_requirements(
    change: &mut ChangeRecord,
    requirements: Vec<RequirementDefinition>,
) -> Result<(), AuthorityError> {
    let mut projected_requirements = change
        .requirements
        .iter()
        .filter(|requirement| requirement.kind != RequirementKind::OpenSpec)
        .cloned()
        .collect::<Vec<_>>();
    let mut previous = BTreeMap::<_, std::collections::VecDeque<_>>::new();
    for old in &change.requirements {
        if old.kind == RequirementKind::OpenSpec {
            previous
                .entry(&old.content_fingerprint)
                .or_default()
                .push_back(old.id.clone());
        }
    }
    let mut occurrences = BTreeMap::<String, usize>::new();
    projected_requirements.extend(requirements.into_iter().map(|requirement| {
        let content_basis = format!(
            "{}|{:?}|{}|{:?}",
            requirement.spec, requirement.operation, requirement.content, requirement.scenarios
        );
        let fingerprint = stable_id("requirement-content", &content_basis);
        let ordinal = occurrences.entry(fingerprint.clone()).or_default();
        let identity = format!("{}|import|{fingerprint}|{ordinal}", change.id.as_str());
        *ordinal += 1;
        let id = previous
            .get_mut(&fingerprint)
            .and_then(|ids| ids.pop_front())
            .unwrap_or_else(|| RequirementId::from(stable_id("requirement", &identity)));
        RequirementRecord {
            id,
            change_id: change.id.clone(),
            kind: requirement.kind,
            spec: requirement.spec,
            operation: requirement.operation,
            content: requirement.content,
            scenarios: requirement.scenarios,
            content_fingerprint: fingerprint,
        }
    }));
    change.requirements = projected_requirements;
    change.requirement_keys = change
        .requirements
        .iter()
        .map(|requirement| requirement.id.as_str().to_string())
        .collect();
    Ok(())
}

fn invalidate_definition(change: &mut ChangeRecord) {
    change.definition_fingerprint =
        if change.definition_documents.is_none() && change.definition_fingerprint.is_some() {
            change.delivery.as_ref().map(|d| d.fingerprint())
        } else {
            None
        };
    if change.stage == Stage::Draft {
        change.spec_impacts.clear();
        change
            .requirements
            .retain(|requirement| requirement.kind != RequirementKind::OpenSpec);
        change.requirement_keys = change
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().to_string())
            .collect();
    }
}

pub(super) fn advance_material_revision(change: &mut ChangeRecord) -> Result<(), AuthorityError> {
    change.revision = change
        .revision
        .checked_add(1)
        .ok_or_else(|| AuthorityError::Persistence("Change material revision exhausted".into()))?;
    Ok(())
}
