use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::{
    ProjectId,
    action::{commit::*, *},
};

impl ChangeController {
    pub(crate) fn project_integration_action_id(
        command: &str,
    ) -> Result<ActionExecutionId, ErrorInput> {
        if command.trim().is_empty() {
            return Err("Preview integration command is required".into());
        }
        Ok(ActionExecutionId::from(format!(
            "integrate-preview:{command}"
        )))
    }

    pub(crate) fn resume_project_files_request(
        &self,
        project: &ProjectId,
        command: &str,
        service: &str,
        revision: &str,
    ) -> Result<bool, ErrorInput> {
        let id = Self::project_integration_action_id(command)?;
        let actions = self.action_snapshot(project, &ActionReadScope::Execution(id.clone()))?;
        let pending = actions
            .pending_commits()
            .into_iter()
            .find(|commit| commit.execution.id == id);
        let stored = actions.execution(&id).cloned();
        for action in stored
            .iter()
            .chain(pending.iter().map(|commit| &commit.execution))
        {
            if action.kind != ActionKey::IntegratePreview
                || &action.project_id != project
                || action.change_id.is_some()
                || action.source_command_id.as_deref() != Some(command)
                || action.configuration_basis.as_deref() != Some(service)
                || action.material_basis.as_deref() != Some(revision)
            {
                return Err("Preview integration command belongs to a different request".into());
            }
        }
        let correlated = self.authority.read_owned(project, |authority| {
            authority
                .actions_for_command(project, command)
                .map_err(ErrorInput::from)
        })?;
        if correlated.iter().any(|action| action.id != id) {
            return Err("Preview integration command belongs to a different operation".into());
        }
        if pending.is_none() && stored.is_none() {
            let legacy_id = ActionExecutionId::from(format!(
                "integrate-preview:{}:{}:{}",
                project.as_str(),
                service,
                revision
            ));
            if legacy_id == id {
                return Ok(false);
            }
            let legacy =
                self.action_snapshot(project, &ActionReadScope::Execution(legacy_id.clone()))?;
            let legacy_pending = legacy
                .pending_commits()
                .into_iter()
                .find(|commit| commit.execution.id == legacy_id);
            let legacy_stored = legacy.execution(&legacy_id).cloned();
            for action in legacy_stored
                .iter()
                .chain(legacy_pending.iter().map(|commit| &commit.execution))
            {
                if action.kind != ActionKey::IntegratePreview
                    || &action.project_id != project
                    || action.change_id.is_some()
                    || action
                        .source_command_id
                        .as_deref()
                        .is_some_and(|value| value != command)
                    || action
                        .configuration_basis
                        .as_deref()
                        .is_some_and(|value| value != service)
                    || action.material_basis.as_deref() != Some(revision)
                {
                    return Err("Legacy preview integration belongs to a different request".into());
                }
            }
            if legacy_pending.is_some() || legacy_stored.is_some() {
                return self.resume_project_files(project, &legacy_id);
            }
            return Ok(false);
        }
        self.resume_project_files(project, &id)
    }

    pub(crate) fn observe_project_files(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
    ) -> Result<(ActionExecution, bool, Option<ErrorInput>), ErrorInput> {
        let actions = self.action_snapshot(project, &ActionReadScope::Execution(id.clone()))?;
        let action = actions
            .execution(id)
            .cloned()
            .ok_or("Action is unavailable in this Project")?;
        let Some(commit) = actions
            .pending_commits()
            .into_iter()
            .find(|commit| &commit.execution.id == id)
        else {
            return Ok((action, false, None));
        };
        let ActionPostcondition::ProjectFiles { files } = &commit.postcondition else {
            return Err("Action identity is not project integration".into());
        };
        let error = files.iter().find_map(|file| check_file(file).err());
        Ok((action, true, error))
    }

    pub(crate) fn resume_project_files(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
    ) -> Result<bool, ErrorInput> {
        let scope = ActionReadScope::Execution(id.clone());
        let actions = self.action_snapshot(project, &scope)?;
        let pending = actions
            .pending_commits()
            .into_iter()
            .find(|commit| &commit.execution.id == id);
        if let Some(commit) = pending {
            let ActionPostcondition::ProjectFiles { files } = &commit.postcondition else {
                return Err("Action identity is not project integration".into());
            };
            self.authority.write_owned(project, |authority| {
                authority.begin_project_files_commit(project, id, crate::control_plane::now_ms()?)
            })?;
            if let Err(error) = apply_files(files) {
                let mut error = sdable_core::error::ErrorScope::named("previewIntegrationCommit")
                    .capture(error);
                let diagnostic = serde_json::json!(crate::response::AppResponse::failure(
                    sdable_core::session_context::OutputLocale::EnUs,
                    error.clone()
                ));
                let recorded = self.authority.write_owned(project, |authority| {
                    authority.record_project_files_failure(
                        project,
                        id,
                        crate::control_plane::now_ms()?,
                        error.code,
                        diagnostic,
                    )
                });
                if let Err(handling) = recorded {
                    error.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .capture(handling),
                    );
                }
                return Err(ErrorInput::source(error));
            }
            self.authority.write_owned(project, |authority| {
                authority
                    .finish_action_commit(project, id)
                    .map_err(ErrorInput::from)
            })?;
            return Ok(true);
        }
        Ok(actions.execution(id).is_some_and(|action| {
            action.kind == ActionKey::IntegratePreview && action.status == ActionStatus::Completed
        }))
    }
    pub(crate) fn apply_project_files(
        &self,
        project: ProjectId,
        command: String,
        service: String,
        revision: String,
        files: Vec<ProjectFileChange>,
    ) -> Result<(), ErrorInput> {
        let id = Self::project_integration_action_id(&command)?;
        if self.resume_project_files_request(&project, &command, &service, &revision)? {
            return Ok(());
        }
        let now = crate::control_plane::now_ms()?;
        let execution = ActionExecution {
            id: id.clone(),
            project_id: project.clone(),
            change_id: None,
            attempt_id: None,
            session_id: None,
            kind: ActionKey::IntegratePreview,
            domain: ActionDomain::Preview,
            actor: ActionActor::Human,
            title: "Integrate Preview".into(),
            presentation: ActionPresentation::Dialog,
            status: ActionStatus::Completed,
            started_at_ms: now,
            updated_at_ms: now,
            deadline_at_ms: now,
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: Some(revision.clone()),
            configuration_basis: Some(service.clone()),
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: Some(command.clone()),
            confirmation_basis: None,
            steps: ActionDefinition::registered(ActionKey::IntegratePreview)
                .steps
                .iter()
                .map(|key| ActionStep {
                    key: (*key).into(),
                    depends_on: Some(Vec::new()),
                    status: ActionStepStatus::Completed,
                    ..Default::default()
                })
                .collect(),
            outputs: vec![],
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: None,
            projection_revision: None,
            revision: 0,
        };
        self.authority.write_owned(&project, |authority| {
            authority
                .prepare_action_commit(ActionCommit {
                    execution,
                    postcondition: ActionPostcondition::ProjectFiles { files },
                })
                .map_err(ErrorInput::from)
        })?;
        self.resume_project_files_request(&project, &command, &service, &revision)?;
        Ok(())
    }
}
fn apply_files(files: &[ProjectFileChange]) -> Result<(), ErrorInput> {
    for file in files {
        check_file(file)?;
    }
    for file in files {
        if check_file(file)? {
            continue;
        }
        let parent = file.path.parent().ok_or("Integration path has no parent")?;
        std::fs::create_dir_all(parent).map_err(ErrorInput::from)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(ErrorInput::from)?;
        use std::io::Write;
        temporary
            .write_all(file.after.as_bytes())
            .map_err(ErrorInput::from)?;
        if let Ok(metadata) = std::fs::metadata(&file.path) {
            temporary
                .as_file()
                .set_permissions(metadata.permissions())
                .map_err(ErrorInput::from)?;
        }
        temporary.as_file().sync_all().map_err(ErrorInput::from)?;
        if check_file(file)? {
            continue;
        }
        temporary.persist(&file.path).map_err(ErrorInput::source)?;
    }
    Ok(())
}
fn check_file(file: &ProjectFileChange) -> Result<bool, ErrorInput> {
    let current = match std::fs::read_to_string(&file.path) {
        Ok(value) => Some(value),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(ErrorInput::from(e)),
    };
    if current.as_ref() == Some(&file.after) {
        return Ok(true);
    }
    if current != file.before {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Integration file changed; inspect again before recovery: {}",
            file.path.display()
        )));
    }
    Ok(false)
}
