use super::*;
use crate::authority_storage::{AuthorityRepository, error, read, write};
use rusqlite::{Connection, OptionalExtension};

impl AuthorityRepository {
    pub fn change_original(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        version: &str,
    ) -> Result<serde_json::Value, crate::error::ErrorInput> {
        let record = self.change(project, change)?;
        let original = record
            .originals()
            .into_iter()
            .find(|item| item.version == version)
            .ok_or("No such original in this Change")?;
        crate::experiment::publication(
            &self.db,
            &original.space,
            version,
            &original.manifest,
            Some(&format!("definition:{}", change.as_str())),
        )
    }

    pub fn creation_command_receipt(
        &self,
        project: &ProjectId,
        command: &CommandId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        let receipt: Option<(String,String)> = self.db.query_row(
            "SELECT payload_basis,outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
            [command.as_str()], |r| Ok((r.get(0)?,r.get(1)?)),
        ).optional().map_err(error)?;
        let Some((payload, outcome)) = receipt else {
            return Ok(None);
        };
        match serde_json::from_str::<CommandOutcome>(&outcome).map_err(error)? {
            CommandOutcome::Change(change) if &change.project_id == project => {
                let initial_space = self
                    .db
                    .query_row(
                        "SELECT initial_space FROM exploration_change_origins WHERE change_id=?1",
                        [change.id.as_str()],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(error)?
                    .flatten();
                let input = CreateChangeInput {
                    initial_space,
                    source_session: None,
                    title: change.title.clone(),
                    description: change.description.clone(),
                    spec_keys: change.spec_keys.clone(),
                    requirement_keys: Vec::new(),
                    draft_originals: change.draft_originals.clone(),
                    legacy_scope: change.legacy_scope.clone(),
                    pending_workflow: change.legacy_scope.is_some()
                        && change.definition_fingerprint.is_none(),
                    principle_keys: change.principle_keys.clone(),
                    destination_ref: change.destination_ref.clone(),
                    context_change_ids: change.context_change_ids.clone(),
                };
                let mut scope = AuthorityStore::default();
                scope.command_payloads.insert(command.clone(), payload);
                scope
                    .command_outcomes
                    .insert(command.clone(), CommandOutcome::Change(change.clone()));
                scope.existing_command(
                    command,
                    &AuthorityStore::creation_payload_value(project, &input),
                )?;
                Ok(Some(change))
            }
            _ => Err(AuthorityError::ProjectMismatch),
        }
    }

    pub fn creation_outcome(
        &self,
        project: &ProjectId,
        command: &CommandId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        let outcome: Option<String> = self
            .db
            .query_row(
                "SELECT outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
                [command.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        let Some(outcome) = outcome else {
            return Ok(None);
        };
        match serde_json::from_str::<CommandOutcome>(&outcome).map_err(error)? {
            CommandOutcome::Change(change) if &change.project_id == project => Ok(Some(change)),
            _ => Err(AuthorityError::ProjectMismatch),
        }
    }

    pub fn cancelled_plan_draft_receipt(
        &self,
        project: &ProjectId,
        source_id: &ChangeId,
        expected_revision: Revision,
        command: &CommandId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        let payload = cancelled_plan_payload(project, source_id, expected_revision)?;
        replay(&self.db, command, &payload)
    }

    pub fn create_draft_from_cancelled_plan(
        &mut self,
        project: &ProjectId,
        source_id: &ChangeId,
        expected_revision: Revision,
        command: CommandId,
        observation: DraftGitObservation,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_draft_from_cancelled_plan_with_pin(
            project,
            source_id,
            expected_revision,
            command,
            observation,
            None,
        )
    }

    pub fn create_draft_from_cancelled_plan_with_pin(
        &mut self,
        project: &ProjectId,
        source_id: &ChangeId,
        expected_revision: Revision,
        command: CommandId,
        observation: DraftGitObservation,
        pin: Option<&str>,
    ) -> Result<ChangeRecord, AuthorityError> {
        let payload = cancelled_plan_payload(project, source_id, expected_revision)?;
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        if let Some(result) = replay(&tx, &command, &payload)? {
            tx.commit().map_err(error)?;
            return Ok(result);
        }
        let mut scope = AuthorityStore::default();
        load_reference(&tx, &mut scope, source_id)?;
        scope.ensure_not_cleaning(
            source_id,
            crate::authority::cleanup::CleanupConflictAttempt::OrdinaryMutation(
                crate::authority::cleanup::OrdinaryMutationOperation::Stage,
            ),
        )?;
        let source = scope
            .changes
            .get(source_id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(source_id.clone()))?;
        if &source.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if source.revision != expected_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_revision,
                actual: source.revision,
            });
        }
        if source.stage != Stage::Cancelled {
            return Err(AuthorityError::InvalidTransition {
                from: source.stage,
                to: Stage::Draft,
            });
        }

        let input = CreateChangeInput {
            title: source.title.clone(),
            draft_originals: source.draft_originals.clone(),
            legacy_scope: source.legacy_scope.clone(),
            pending_workflow: source.definition_documents.is_some(),
            description: source.description.clone(),
            destination_ref: Some(observation.ref_name.clone()),
            ..Default::default()
        };
        input.validate()?;
        let id = allocate_change_id(&tx, &mut random_suffix)?;
        let mut draft = scope.new_draft(project, id, input, true)?;
        draft.observation = Some(observation);
        draft.definition_documents = source.definition_documents.clone();
        for (index, requirement) in source.requirements.iter().enumerate() {
            if requirement.kind == RequirementKind::VisualResult {
                let mut requirement = requirement.clone();
                let identity = format!("{}|visual-result|{index}", draft.id.as_str());
                requirement.id = RequirementId::from(stable_id("requirement", &identity));
                requirement.change_id = draft.id.clone();
                draft
                    .requirement_keys
                    .push(requirement.id.as_str().to_owned());
                draft.requirements.push(requirement);
            }
        }
        scope.record_command(
            command.clone(),
            &payload,
            CommandOutcome::Change(draft.clone()),
        );
        persist_created(&tx, &scope, &command, &draft)?;
        crate::change_history::append(
            &tx,
            project,
            &draft.id,
            &[crate::change_history::created_fact(&draft, command)],
        )?;
        repository::record_creation_governance(&tx, &draft, pin)?;
        tx.commit().map_err(error)?;
        Ok(draft)
    }

    pub fn create_change(
        &mut self,
        project: &ProjectId,
        command: CommandId,
        input: CreateChangeInput,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_observed_using(project, command, input, None, None, random_suffix)
    }

    #[cfg(test)]
    fn create_change_using(
        &mut self,
        project: &ProjectId,
        command: CommandId,
        input: CreateChangeInput,
        suffix: impl FnMut(&Connection) -> Result<String, AuthorityError>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_observed_using(project, command, input, None, None, suffix)
    }

    pub fn create_change_observed(
        &mut self,
        project: &ProjectId,
        command: CommandId,
        input: CreateChangeInput,
        ref_name: String,
        commit: String,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_observed_with_pin(project, command, input, ref_name, commit, None)
    }

    pub fn create_change_observed_with_pin(
        &mut self,
        project: &ProjectId,
        command: CommandId,
        input: CreateChangeInput,
        ref_name: String,
        commit: String,
        pin: Option<&str>,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.create_change_observed_using(
            project,
            command,
            input,
            Some((ref_name, commit)),
            pin,
            random_suffix,
        )
    }

    fn create_change_observed_using(
        &mut self,
        project: &ProjectId,
        command: CommandId,
        input: CreateChangeInput,
        observation: Option<(String, String)>,
        pin: Option<&str>,
        suffix: impl FnMut(&Connection) -> Result<String, AuthorityError>,
    ) -> Result<ChangeRecord, AuthorityError> {
        input.validate()?;
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        if input.legacy_scope.is_some() {
            let payload = AuthorityStore::creation_payload_value(project, &input);
            return replay(&tx, &command, &payload)?
                .ok_or(AuthorityError::DraftRequirementsUnsupported);
        }
        let result = create_change_in(&tx, project, command, input, observation, pin, suffix)?;
        tx.commit().map_err(error)?;
        Ok(result)
    }
}

pub(crate) fn create_observed_draft_in(
    db: &Connection,
    project: &ProjectId,
    command: CommandId,
    input: CreateChangeInput,
    observation: &DraftGitObservation,
    pin: Option<&str>,
) -> Result<ChangeRecord, AuthorityError> {
    input.validate()?;
    create_change_in(
        db,
        project,
        command,
        input,
        Some((observation.ref_name.clone(), observation.commit.clone())),
        pin,
        random_suffix,
    )
}

fn create_change_in(
    db: &Connection,
    project: &ProjectId,
    command: CommandId,
    input: CreateChangeInput,
    observation: Option<(String, String)>,
    pin: Option<&str>,
    mut suffix: impl FnMut(&Connection) -> Result<String, AuthorityError>,
) -> Result<ChangeRecord, AuthorityError> {
    let mut scope = AuthorityStore::default();
    for id in &input.context_change_ids {
        load_reference(db, &mut scope, id)?;
    }
    let payload = scope.creation_payload(project, &input)?;
    if let Some(replay) = replay(db, &command, &payload)? {
        return Ok(replay);
    }
    let id = allocate_change_id(db, &mut suffix)?;
    let placement = (input.initial_space.clone(), input.source_session.clone());
    let result = scope.create_change_input(project, command.clone(), input, id, true)?;
    persist_created(db, &scope, &command, &result)?;
    if placement.0.is_some() || placement.1.is_some() {
        let (space, source) = placement;
        db.execute("INSERT INTO exploration_change_origins(change_id,source,initial_space) VALUES(?1,?2,?3)",
            rusqlite::params![result.id.as_str(),source,space]).map_err(error)?;
        let assigned = db
            .execute(
                "INSERT INTO exploration_change_homes(change_id,space)
             SELECT ?1,id FROM exploration_spaces WHERE NOT archived AND
             id=coalesce(?2,(SELECT space FROM exploration_sessions WHERE session=?3))",
                rusqlite::params![result.id.as_str(), space, source],
            )
            .map_err(error)?;
        if space.is_some() && assigned != 1 {
            return Err(AuthorityError::ContentDecode(
                "The selected space is unavailable".into(),
            ));
        }
    }
    let result = if let Some((ref_name, commit)) = observation {
        let current = scope
            .changes
            .get(&result.id)
            .cloned()
            .ok_or_else(|| AuthorityError::ChangeNotFound(result.id.clone()))?;
        if current.observation.is_some() {
            current
        } else {
            let observed = scope.set_draft_observation(project, &result.id, ref_name, commit)?;
            write::update(
                db,
                "changes",
                write::CHANGE_FIELDS,
                &serde_json::to_value(&observed).map_err(error)?,
                "id",
                observed.id.as_str(),
            )?;
            observed
        }
    } else {
        result
    };
    db.execute("UPDATE authority_command_receipts SET outcome_json=?1 WHERE domain='authority' AND command_id=?2", (serde_json::to_string(&CommandOutcome::Change(result.clone())).map_err(error)?, command.as_str())).map_err(error)?;
    crate::change_history::append(
        db,
        project,
        &result.id,
        &[crate::change_history::created_fact(&result, command)],
    )?;
    repository::record_creation_governance(db, &result, pin)?;
    Ok(result)
}

fn cancelled_plan_payload(
    project: &ProjectId,
    source_id: &ChangeId,
    expected_revision: Revision,
) -> Result<String, AuthorityError> {
    serde_json::to_string(&(
        "create-draft-from-cancelled-plan",
        project,
        source_id,
        expected_revision,
    ))
    .map_err(error)
}

fn random_suffix(db: &Connection) -> Result<String, AuthorityError> {
    db.query_row("SELECT lower(hex(randomblob(6)))", [], |r| r.get(0))
        .map_err(error)
}

fn allocate_change_id(
    db: &Connection,
    suffix: &mut impl FnMut(&Connection) -> Result<String, AuthorityError>,
) -> Result<ChangeId, AuthorityError> {
    for _ in 0..32 {
        let candidate = suffix(db)?;
        if candidate.len() != 12
            || !candidate
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(error("Short Change allocator returned invalid identity"));
        }
        let id = format!("change:{candidate}");
        let used: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM changes WHERE id=?1 OR workspace_id=?2) OR EXISTS(SELECT 1 FROM change_cleanup_progress WHERE change_id=?1)", (&id, format!("workspace-{candidate}")), |r| r.get(0)).map_err(error)?;
        if !used {
            return Ok(ChangeId::from(id));
        }
    }
    Err(error(
        "Short Change identity allocation exhausted after 32 collisions",
    ))
}

fn replay(
    db: &Connection,
    command: &CommandId,
    payload: &str,
) -> Result<Option<ChangeRecord>, AuthorityError> {
    let receipt: Option<(String, String)> = db.query_row("SELECT payload_basis,outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1", [command.as_str()], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(error)?;
    let Some((basis, outcome)) = receipt else {
        return Ok(None);
    };
    let mut scope = AuthorityStore::default();
    scope.command_payloads.insert(command.clone(), basis);
    scope.command_outcomes.insert(
        command.clone(),
        serde_json::from_str(&outcome).map_err(error)?,
    );
    match scope.existing_command(command, payload)? {
        Some(CommandOutcome::Change(change)) => Ok(Some(change)),
        _ => Err(AuthorityError::DuplicateCommand(command.clone())),
    }
}

fn load_reference(
    db: &Connection,
    scope: &mut AuthorityStore,
    id: &ChangeId,
) -> Result<(), AuthorityError> {
    let Some(value) = read::project_change(db, id.as_str())? else {
        return Ok(());
    };
    let change: ChangeRecord = serde_json::from_value(value).map_err(error)?;
    scope.changes.insert(id.clone(), change);
    let pending: Option<String> = db.query_row("SELECT request_key FROM change_cleanup_progress WHERE change_id=?1 AND result_json IS NULL", [id.as_str()], |r| r.get(0)).optional().map_err(error)?;
    if let Some(key) = pending {
        let progress = serde_json::from_value(read::imported_record(db, "cleanup_progress", &key)?)
            .map_err(error)?;
        scope.cleanup_progress.insert(key, progress);
    }
    let has_accept: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM change_accept_progress WHERE change_id=?1)",
            [id.as_str()],
            |r| r.get(0),
        )
        .map_err(error)?;
    if has_accept {
        let progress = serde_json::from_value(read::imported_record_from(
            db,
            "accept_progress",
            id.as_str(),
            "authority_command_receipts",
        )?)
        .map_err(error)?;
        scope.accept_progress.insert(id.clone(), progress);
    }
    Ok(())
}

fn persist_created(
    db: &Connection,
    scope: &AuthorityStore,
    command: &CommandId,
    result: &ChangeRecord,
) -> Result<(), AuthorityError> {
    result.pin_originals(db)?;
    write::insert_project_change(db, &serde_json::to_value(result).map_err(error)?)?;
    db.execute(
        "INSERT INTO authority_command_receipts VALUES ('authority',?1,?2,'Change',?3)",
        (
            command.as_str(),
            &scope.command_payloads[command],
            serde_json::to_string(&scope.command_outcomes[command]).map_err(error)?,
        ),
    )
    .map_err(error)?;
    Ok(())
}

#[cfg(test)]
mod tests;
