use super::*;

#[derive(Debug, Clone, Default)]
pub struct CreateChangeInput {
    pub restoration: Option<FileRestoration>,
    pub initial_space: Option<String>,
    pub source_session: Option<String>,
    pub title: String,
    pub draft_originals: Vec<references::Original>,
    pub description: String,
    pub spec_keys: Vec<String>,
    pub requirement_keys: Vec<String>,
    pub principle_keys: Vec<String>,
    pub destination_ref: Option<String>,
    pub context_change_ids: Vec<ChangeId>,
}

impl CreateChangeInput {
    pub(super) fn validate(&self) -> Result<(), AuthorityError> {
        if self.title.trim().is_empty() {
            return Err(AuthorityError::EmptyChangeTitle);
        }
        if !self.requirement_keys.is_empty() {
            return Err(AuthorityError::DraftRequirementsUnsupported);
        }
        references::validate_originals(&self.draft_originals)?;
        AuthorityStore::validate_context_capacity(&self.context_change_ids)
    }
}

impl AuthorityStore {
    pub fn create_change(
        &mut self,
        project_id: &ProjectId,
        command_id: CommandId,
        title: String,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_with_description(
            project_id,
            command_id,
            title,
            String::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            None,
        )
    }

    pub fn create_change_with_description(
        &mut self,
        project_id: &ProjectId,
        command_id: CommandId,
        title: String,
        description: String,
        spec_keys: Vec<String>,
        requirement_keys: Vec<String>,
        principle_keys: Vec<String>,
        destination_ref: Option<String>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_with_context(
            project_id,
            command_id,
            title,
            description,
            spec_keys,
            requirement_keys,
            principle_keys,
            destination_ref,
            Vec::new(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_change_with_context(
        &mut self,
        project_id: &ProjectId,
        command_id: CommandId,
        title: String,
        description: String,
        spec_keys: Vec<String>,
        requirement_keys: Vec<String>,
        principle_keys: Vec<String>,
        destination_ref: Option<String>,
        context_change_ids: Vec<ChangeId>,
    ) -> Result<ChangeRecord, AuthorityError> {
        let change_id = ChangeId::from(format!("change:{}", uuid::Uuid::new_v4().simple()));
        self.create_change_input(
            project_id,
            command_id,
            CreateChangeInput {
                title,
                description,
                spec_keys,
                requirement_keys,
                principle_keys,
                destination_ref,
                context_change_ids,
                draft_originals: Vec::new(),
                initial_space: None,
                restoration: None,
                source_session: None,
            },
            change_id,
            false,
        )
    }

    pub(super) fn creation_payload(
        &self,
        project_id: &ProjectId,
        input: &CreateChangeInput,
    ) -> Result<String, AuthorityError> {
        input.validate()?;
        self.validate_context_changes(project_id, None, input.context_change_ids.clone())?;
        Ok(Self::creation_payload_value(project_id, input))
    }

    pub(crate) fn receipt_creation_payload(
        change: &ChangeRecord,
        initial_space: Option<String>,
    ) -> String {
        let input = CreateChangeInput {
            initial_space,
            source_session: None,
            title: change.title.clone(),
            restoration: change.observation.as_ref().and_then(|o| o.restoration.clone()),
            description: change.description.clone(),
            spec_keys: change.spec_keys.clone(),
            requirement_keys: Vec::new(),
            draft_originals: change.draft_originals.clone(),
            principle_keys: change.principle_keys.clone(),
            destination_ref: change.destination_ref.clone(),
            context_change_ids: change.context_change_ids.clone(),
        };
        Self::creation_payload_value(&change.project_id, &input)
    }

    pub(super) fn creation_payload_value(
        project_id: &ProjectId,
        input: &CreateChangeInput,
    ) -> String {
        let mut payload = format!(
            "create|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}",
            project_id.as_str(),
            input.title,
            input.description,
            input.spec_keys,
            input.requirement_keys,
            input.principle_keys,
            input.destination_ref,
            input.context_change_ids
        );
        if let Some(plan) = &input.restoration {
            payload.push_str("|restoration:");
            payload.push_str(&serde_json::to_string(plan).expect("file restoration serializes"));
        }
        if let Some(space) = &input.initial_space {
            payload.push_str(&format!("|space:{space:?}"));
        }
        if !input.draft_originals.is_empty() {
            payload.push_str(
                &serde_json::to_string(&input.draft_originals).expect("originals serialize"),
            );
        }
        payload
    }

    pub(super) fn create_change_input(
        &mut self,
        project_id: &ProjectId,
        command_id: CommandId,
        input: CreateChangeInput,
        change_id: ChangeId,
        short_identity: bool,
    ) -> Result<ChangeRecord, AuthorityError> {
        let payload = self.creation_payload(project_id, &input)?;
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                CommandOutcome::Change(change) => Ok(change),
                _ => Err(AuthorityError::DuplicateCommand(command_id)),
            };
        }
        if let Some(existing) = self.changes.get(&change_id).cloned() {
            self.record_command(
                command_id,
                &payload,
                CommandOutcome::Change(existing.clone()),
            );
            return Ok(existing);
        }
        self.ensure_cleanup_identity_unused(&change_id)?;
        let record = self.new_draft(project_id, change_id.clone(), input, short_identity)?;
        self.changes.insert(change_id, record.clone());
        self.record_command(command_id, &payload, CommandOutcome::Change(record.clone()));
        Ok(record)
    }

    pub(super) fn new_draft(
        &self,
        project_id: &ProjectId,
        change_id: ChangeId,
        input: CreateChangeInput,
        short_identity: bool,
    ) -> Result<ChangeRecord, AuthorityError> {
        let now_ms = self.command_time_ms()?;
        let open_spec_name = open_spec_change_name(&input.title, &change_id);
        // The observation JSON is part of every database reload. The workspace
        // itself only persists its fixed identity and lifecycle columns.
        let observation = input.restoration.map(|plan| DraftGitObservation {
            ref_name: input.destination_ref.clone().unwrap_or_else(|| "HEAD".into()),
            commit: plan.target.clone(),
            restoration: Some(plan),
        });
        Ok(ChangeRecord {
            id: change_id.clone(),
            project_id: project_id.clone(),
            title: input.title,
            stage: Stage::Draft,
            created_at_ms: Some(now_ms),
            stage_entered_at_ms: Some(now_ms),
            stage_entry_times: [("Draft".into(), now_ms)].into(),
            execution_state: ExecutionState::Idle,
            revision: 0,
            attempt_id: None,
            description: input.description,
            spec_keys: input.spec_keys,
            spec_impacts: Vec::new(),
            requirement_keys: Vec::new(),
            draft_originals: input.draft_originals,
            requirements: Vec::new(),
            principle_keys: input.principle_keys,
            context_change_ids: input.context_change_ids,
            destination_ref: input.destination_ref,
            observation,
            frozen_definition: None,
            candidate_basis: None,
            open_spec_change_name: Some(open_spec_name),
            workspace: WorkspaceRecord {
                id: Some(creation_workspace_id(&change_id, short_identity)),
                ..WorkspaceRecord::default()
            },
            legacy_definition_worktree_path: None,
            definition_fingerprint: None,
            definition_documents: None,
            predecessor_change_id: None,
            definition_revision: None,
            definition_edit_revision: 0,
            review_revision: 0,
        })
    }
}

fn creation_workspace_id(id: &ChangeId, allocated: bool) -> WorkspaceId {
    if allocated {
        WorkspaceId::from(format!(
            "workspace-{}",
            id.as_str()
                .strip_prefix("change:")
                .expect("SQL allocator supplies Change prefix")
        ))
    } else {
        workspace_id(id)
    }
}
