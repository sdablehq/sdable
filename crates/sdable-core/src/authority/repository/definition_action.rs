use super::*;
use crate::{action::*, error::ErrorInput, session::AgentSession, work_storage::RecordSelection};
impl AuthorityRepository {
    pub fn prepare_confirmed_definition_action(
        &mut self,
        session: &AgentSession,
        change: &ChangeId,
        command: &crate::session::DefinitionSaveCommand,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        if command.session_id != session.id
            || command.change_id.as_ref() != Some(change)
            || command.proposal.session_id != session.id
            || command.proposal.material_commit.as_deref()
                != Some(command.basis.workspace_head.as_str())
        {
            return Err(AuthorityError::ProjectMismatch.into());
        }
        self.admit_confirmed_action(
            &session.project_id,
            Some(&session.id),
            change,
            &command.command_id,
            &command.action_execution_id,
            &command.proposal.event_id,
            &command.basis.workspace_head,
            at,
        )
    }

    pub fn prepare_project_plan_action(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command: &crate::session::ProjectPlanConfirmation,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        if command.change_id.as_ref() != Some(change) {
            return Err(AuthorityError::ProjectMismatch.into());
        }
        let basis = command.basis().map_err(ErrorInput::source)?;
        self.admit_confirmed_action(
            project,
            None,
            change,
            &command.command_id,
            &command.action_id(),
            &command.version.version_id,
            &basis.workspace_head,
            at,
        )
    }

    pub fn admit_project_plan_creation_action(
        &mut self,
        project: &ProjectId,
        command: &crate::session::ProjectPlanConfirmation,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        let action_id = command.action_id();
        let basis = command.basis().map_err(ErrorInput::source)?;
        let material = basis.workspace_head;
        let review_id = command.version.version_id.clone();
        let command_id = command.command_id.clone();
        let change = command
            .change_id
            .clone()
            .ok_or("Definition creation requires its Draft identity")?;
        self.edit_domains(
            project,
            &RecordSelection::Action(action_id.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(existing) = actions.execution(&action_id).cloned() {
                    let identity_matches = existing.kind == ActionKey::DefineChange
                        && &existing.project_id == project
                        && existing.source_command_id.as_deref() == Some(command_id.as_str())
                        && existing.confirmation_basis.as_deref() == Some(review_id.as_str())
                        && existing.material_basis.as_deref() == Some(material.as_str())
                        && existing.change_id.as_ref() == Some(&change);
                    if !identity_matches {
                        return Err(ErrorInput::from(ActionStoreError::InvalidExecution(
                            "Definition creation Action identity changed".into(),
                        )));
                    }
                    return Ok(existing);
                }
                let mut action = new_definition(
                    project,
                    None,
                    Some(&change),
                    action_id,
                    Some(material),
                    Some(review_id),
                    at,
                )?;
                action.source_command_id = Some(command_id);
                if command.version.review.is_legacy_standalone() {
                    for step in &mut action.steps {
                        step.status = match step.key.as_str() {
                            "prepareWorkspace" | "writeDocuments" => ActionStepStatus::Skipped,
                            _ => ActionStepStatus::Completed,
                        };
                        step.started_at_ms = Some(at);
                        step.finished_at_ms = Some(at);
                    }
                    action.complete();
                    action.updated_at_ms = at;
                    return actions.put(action).map_err(ErrorInput::from);
                }
                if let Some(step) = action
                    .steps
                    .iter_mut()
                    .find(|step| step.key == "createDraft")
                {
                    step.status = ActionStepStatus::Completed;
                    step.started_at_ms = Some(at);
                    step.finished_at_ms = Some(at);
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }

    pub fn admit_draft_creation_action(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        source_command: &str,
        action_id: &ActionExecutionId,
        material_basis: &str,
        has_body: bool,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(existing) = actions.execution(action_id).cloned() {
                    let identity_matches = existing.kind == ActionKey::DefineChange
                        && &existing.project_id == project
                        && existing.source_command_id.as_deref() == Some(source_command)
                        && existing.material_basis.as_deref() == Some(material_basis)
                        && existing.change_id.as_ref() == Some(change);
                    if !identity_matches {
                        return Err(ErrorInput::from(ActionStoreError::InvalidExecution(
                            "Draft creation Action identity changed".into(),
                        )));
                    }
                    return Ok(existing);
                }
                let mut action = new_definition(
                    project,
                    None,
                    Some(change),
                    action_id.clone(),
                    Some(material_basis.to_owned()),
                    Some(source_command.to_owned()),
                    at,
                )?;
                action.source_command_id = Some(source_command.to_owned());
                for step in &mut action.steps {
                    match step.key.as_str() {
                        "createDraft" | "recordDescription" => {
                            step.status = ActionStepStatus::Completed;
                            step.started_at_ms = Some(at);
                            step.finished_at_ms = Some(at);
                        }
                        "prepareWorkspace"
                        | "writeDocuments"
                        | "validate"
                        | "projectRequirements"
                        | "finish"
                            if !has_body =>
                        {
                            step.status = ActionStepStatus::Skipped;
                            step.detail = Some("No retained Definition body".into());
                            step.started_at_ms = Some(at);
                            step.finished_at_ms = Some(at);
                        }
                        _ => {}
                    }
                }
                if !has_body {
                    action.complete();
                    action.updated_at_ms = at;
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_draft_creation_failure(
        &mut self,
        project: &ProjectId,
        action_id: &ActionExecutionId,
        source_command: &str,
        material_basis: Option<&str>,
        confirmation_basis: &str,
        diagnostic: &serde_json::Value,
        error_code: crate::action::ErrorCode,
        detail: &str,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(action_id.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(existing) = actions.execution(action_id) {
                    if existing.change_id.is_some()
                        || matches!(
                            existing.status,
                            ActionStatus::Completed | ActionStatus::Failed
                        )
                    {
                        return Ok(existing.clone());
                    }
                }
                let mut action = new_definition(
                    project,
                    None,
                    None,
                    action_id.clone(),
                    material_basis.map(str::to_owned),
                    Some(confirmation_basis.to_owned()),
                    at,
                )?;
                action.source_command_id = Some(source_command.to_owned());
                action.status = ActionStatus::Failed;
                action.error_code = Some(error_code);
                action.blocker = Some("actionExecution.failed".into());
                action.result_reason = Some(detail.to_owned());
                action.result_summary = Some(diagnostic.clone());
                action.updated_at_ms = at;
                if let Some(step) = action
                    .steps
                    .iter_mut()
                    .find(|step| step.key == "createDraft")
                {
                    step.status = ActionStepStatus::Failed;
                    step.started_at_ms = Some(at);
                    step.finished_at_ms = Some(at);
                    step.detail = Some(detail.to_owned());
                    step.diagnostic = Some(diagnostic.clone());
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }

    pub fn record_project_plan_creation_failure(
        &mut self,
        project: &ProjectId,
        command: &crate::session::ProjectPlanConfirmation,
        diagnostic: &serde_json::Value,
        error_code: crate::action::ErrorCode,
        detail: &str,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        let action_id = command.action_id();
        let basis = command.basis().map_err(ErrorInput::source)?;
        let material = basis.workspace_head;
        let review_id = command.version.version_id.clone();
        let command_id = command.command_id.clone();
        self.edit_domains(
            project,
            &RecordSelection::Action(action_id.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(existing) = actions.execution(&action_id) {
                    if existing.change_id.is_some() {
                        return Ok(existing.clone());
                    }
                }
                let mut action = new_definition(
                    project,
                    None,
                    None,
                    action_id,
                    Some(material),
                    Some(review_id),
                    at,
                )?;
                action.source_command_id = Some(command_id);
                action.status = ActionStatus::Failed;
                action.error_code = Some(error_code);
                action.blocker = Some("actionExecution.failed".into());
                action.result_reason = Some(detail.to_owned());
                action.result_summary = Some(diagnostic.clone());
                action.updated_at_ms = at;
                if let Some(step) = action
                    .steps
                    .iter_mut()
                    .find(|step| step.key == "createDraft")
                {
                    step.status = ActionStepStatus::Failed;
                    step.started_at_ms = Some(at);
                    step.finished_at_ms = Some(at);
                    step.detail = Some(detail.to_owned());
                    step.diagnostic = Some(diagnostic.clone());
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }

    pub fn discard_provisional_definition_action(
        &mut self,
        project: &ProjectId,
        id: &ActionExecutionId,
    ) -> Result<(), ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Action(id.clone()),
            |actions: &mut crate::action::ActionStore| {
                if actions
                    .execution(id)
                    .is_some_and(|action| action.change_id.is_none())
                {
                    actions.remove(id);
                }
                Ok(())
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn admit_confirmed_action(
        &mut self,
        project: &ProjectId,
        session: Option<&crate::session::SessionId>,
        change: &ChangeId,
        command_id: &str,
        action_id: &ActionExecutionId,
        review_id: &str,
        material: &str,
        at: u64,
    ) -> Result<ActionExecution, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |actions: &mut crate::action::ActionStore| {
                if let Some(existing) = actions.execution(action_id).cloned() {
                    let identity_matches = existing.kind == ActionKey::DefineChange
                        && (existing.session_id.as_ref() == session
                            || (session.is_none()
                                && action_id.as_str().starts_with("definition-save:")))
                        && existing.confirmation_basis.as_deref() == Some(review_id)
                        && existing.material_basis.as_deref() == Some(material)
                        && existing.change_id.as_ref() == Some(change);
                    if !identity_matches {
                        return Err(ErrorInput::from(ActionStoreError::InvalidExecution(
                            "Definition save Action identity changed".into(),
                        )));
                    }
                    if existing.source_command_id.as_deref() == Some(command_id) {
                        return Ok(existing);
                    }
                    return Err(ErrorInput::from(ActionStoreError::InvalidExecution(
                        "Definition save Action command changed".into(),
                    )));
                }
                let mut action = new_definition(
                    project,
                    session,
                    Some(change),
                    action_id.clone(),
                    Some(material.to_owned()),
                    Some(review_id.to_owned()),
                    at,
                )?;
                action.actor = ActionActor::Human;
                action.source_command_id = Some(command_id.to_owned());
                if let Some(step) = action.steps.first_mut() {
                    step.status = ActionStepStatus::Active;
                }
                actions.put(action).map_err(ErrorInput::from)
            },
        )
    }
}
fn new_definition(
    project: &ProjectId,
    session: Option<&crate::session::SessionId>,
    change: Option<&ChangeId>,
    id: ActionExecutionId,
    material_basis: Option<String>,
    confirmation_basis: Option<String>,
    now: u64,
) -> Result<ActionExecution, ErrorInput> {
    Ok(crate::action::definition_plan::initial_execution(
        project,
        session,
        change,
        id,
        material_basis,
        confirmation_basis,
        now,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_creation_action_records_only_the_applicable_checks() {
        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("draft-creation-progress".to_owned());
        let mut repository = crate::authority_storage::AuthorityRepository::create_project(
            &directory.path().join("authority.sqlite3"),
            &project,
        )
        .unwrap();
        let change = repository
            .create_change(
                &project,
                crate::authority::CommandId::from("create".to_owned()),
                crate::authority::CreateChangeInput {
                    title: "Draft".into(),
                    description: "Description".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let action_id = ActionExecutionId::from("draft-creation:create".to_owned());
        let described = repository
            .admit_draft_creation_action(
                &project, &change.id, "create", &action_id, "commit", false, 5,
            )
            .unwrap();
        assert_eq!(described.status, ActionStatus::Completed);
        assert_eq!(described.change_id.as_ref(), Some(&change.id));
        assert!(
            described
                .steps
                .iter()
                .filter(|step| {
                    matches!(
                        step.key.as_str(),
                        "prepareWorkspace"
                            | "writeDocuments"
                            | "validate"
                            | "projectRequirements"
                            | "finish"
                    )
                })
                .all(|step| step.status == ActionStepStatus::Skipped),
            "a Draft without a retained body must not fabricate document work"
        );
        assert_eq!(
            described
                .steps
                .iter()
                .find(|step| step.key == "createDraft")
                .unwrap()
                .status,
            ActionStepStatus::Completed
        );

        let with_body = ActionExecutionId::from("draft-creation:with-body".to_owned());
        let retained = repository
            .admit_draft_creation_action(
                &project,
                &change.id,
                "with-body",
                &with_body,
                "commit",
                true,
                6,
            )
            .unwrap();
        assert_eq!(retained.status, ActionStatus::Active);
        assert!(
            retained
                .steps
                .iter()
                .filter(|step| {
                    matches!(
                        step.key.as_str(),
                        "prepareWorkspace"
                            | "writeDocuments"
                            | "validate"
                            | "projectRequirements"
                            | "finish"
                    )
                })
                .all(|step| step.status == ActionStepStatus::Pending),
            "a retained body must leave its real save steps pending"
        );

        let failed_id = ActionExecutionId::from("draft-creation:failed".to_owned());
        let diagnostic = serde_json::json!({
            "code": crate::action::ErrorCode::DEFINE_CHANGE_FAILED.get(),
            "message": "source revision is stale",
            "data": {"technicalDetail": "source revision is stale"}
        });
        let failed = repository
            .record_draft_creation_failure(
                &project,
                &failed_id,
                "failed",
                None,
                "cancelled:failed",
                &diagnostic,
                crate::action::ErrorCode::DEFINE_CHANGE_FAILED,
                "source revision is stale",
                7,
            )
            .unwrap();
        assert_eq!(failed.status, ActionStatus::Failed);
        assert!(failed.change_id.is_none());
        assert_eq!(
            repository
                .record_draft_creation_failure(
                    &project,
                    &failed_id,
                    "failed",
                    None,
                    "cancelled:failed",
                    &diagnostic,
                    crate::action::ErrorCode::DEFINE_CHANGE_FAILED,
                    "source revision is stale",
                    8,
                )
                .unwrap()
                .status,
            ActionStatus::Failed,
            "a repeated pre-Draft failure keeps one terminal execution"
        );
    }

    #[test]
    fn new_definition_retains_serial_materialization_and_historical_unknowns() {
        use crate::action::startup::transition;
        let project = ProjectId::from("definition-plan".to_owned());
        let mut sessions = crate::session::SessionStore::default();
        let session = sessions
            .open_global_session(
                &project,
                crate::session::SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        let mut action = new_definition(
            &project,
            Some(&session.id),
            Some(&ChangeId::from("change".to_owned())),
            ActionExecutionId::from("definition-save:command".to_owned()),
            None,
            None,
            1,
        )
        .unwrap();
        assert!(
            transition(
                &mut action.steps,
                "writeSpecs",
                ActionStepStatus::Active,
                2,
                None
            )
            .is_err()
        );
        for (index, key) in ActionDefinition::registered(ActionKey::DefineChange)
            .steps
            .iter()
            .enumerate()
        {
            let at = 2 + 2 * index as u64;
            transition(&mut action.steps, key, ActionStepStatus::Active, at, None).unwrap();
            transition(
                &mut action.steps,
                key,
                ActionStepStatus::Completed,
                at + 1,
                None,
            )
            .unwrap();
        }
        action.complete();
        action.validate().unwrap();
        let mut store = ActionStore::default();
        action = store.put(action).unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("actions.json");
        std::fs::write(&path, serde_json::to_vec(&store).unwrap()).unwrap();
        assert_eq!(
            ActionStore::load(&path).unwrap().execution(&action.id),
            Some(&action)
        );
        for step in &mut action.steps {
            step.depends_on = None;
        }
        action = store.put(action).unwrap();
        std::fs::write(&path, serde_json::to_vec(&store).unwrap()).unwrap();
        assert_eq!(
            ActionStore::load(&path).unwrap().execution(&action.id),
            Some(&action)
        );
    }

    #[test]
    fn creation_failure_is_durable_by_command_and_success_replaces_it_under_change_ownership() {
        let dir = tempfile::tempdir().unwrap();
        let project = ProjectId::from("creation-progress".to_owned());
        let mut repo = crate::authority_storage::AuthorityRepository::create_project(
            &dir.path().join("authority.sqlite3"),
            &project,
        )
        .unwrap();
        let change = repo
            .create_change(
                &project,
                crate::authority::CommandId::from("create".to_owned()),
                crate::authority::CreateChangeInput {
                    title: "Plan".into(),
                    description: "Description".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let review: crate::session::DefinitionReviewBundle =
            serde_json::from_value(serde_json::json!({
                "version": 1,
                "locale": "zh-CN",
                "description": "Description",
                "documents": {"proposal": "p", "specs": [], "design": "d", "tasks": "t"}
            }))
            .unwrap();
        let mut command = crate::session::ProjectPlanConfirmation {
            command_id: "definition-save:plan".into(),
            version: crate::session::ProjectPlanVersion {
                version_id: "version".into(),
                plan_id: "plan".into(),
                sequence: 1,
                fingerprint: "fingerprint".into(),
                schema_binding: None,
                review,
                material_commit: Some("material".into()),
                source_ref: Some("HEAD".into()),
                verified: true,
            },
            action_execution_id: "project-plan-save:definition-save:plan".to_owned().into(),
            change_id: None,
            last_error: None,
        };
        let diagnostic = serde_json::json!({
            "code": 40007,
            "message": "Draft creation failed",
            "data": {"technicalDetail": "Draft creation failed"}
        });
        let failed = repo
            .record_project_plan_creation_failure(
                &project,
                &command,
                &diagnostic,
                crate::action::ErrorCode::DEFINE_CHANGE_FAILED,
                "Draft creation failed",
                5,
            )
            .unwrap();
        assert_eq!(failed.status, ActionStatus::Failed);
        assert!(failed.change_id.is_none());
        assert_eq!(
            failed
                .steps
                .iter()
                .find(|step| step.key == "createDraft")
                .unwrap()
                .status,
            ActionStepStatus::Failed
        );
        assert!(
            repo.action_execution(&project, &failed.id)
                .unwrap()
                .is_some(),
            "a failed creation remains readable by its original command"
        );
        repo.discard_provisional_definition_action(&project, &failed.id)
            .unwrap();
        assert!(
            repo.action_execution(&project, &failed.id)
                .unwrap()
                .is_none()
        );
        command.change_id = Some(change.id.clone());
        let durable = repo
            .admit_project_plan_creation_action(&project, &command, 9)
            .unwrap();
        assert_eq!(durable.change_id.as_ref(), Some(&change.id));
        assert_eq!(
            durable
                .steps
                .iter()
                .find(|step| step.key == "createDraft")
                .unwrap()
                .status,
            ActionStepStatus::Completed
        );
        assert!(
            repo.actions_for_change(&project, &change.id)
                .unwrap()
                .execution(&durable.id)
                .is_some()
        );
    }
}
