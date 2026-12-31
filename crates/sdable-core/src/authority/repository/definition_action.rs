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
