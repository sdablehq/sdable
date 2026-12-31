use super::*;

pub(super) fn draft_creation_action_id(command_id: &str) -> String {
    format!("draft-creation:{command_id}")
}

pub(super) fn emit_creation_preview(
    app: &tauri::AppHandle,
    project: &ProjectId,
    action_id: &str,
    command_id: &str,
    confirmation_basis: &str,
    material_commit: &str,
) -> Result<(), ErrorInput> {
    let preview = sdable_core::action::definition_plan::creation_preview(
        project,
        sdable_core::action::ActionExecutionId::from(action_id.to_owned()),
        command_id,
        confirmation_basis,
        material_commit,
        control_plane::now_ms()?,
    );
    let _ = app.emit("sdable-action-execution-progress", &preview);
    Ok(())
}

pub(super) fn admit_creation_action(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeRecord,
    command_id: &str,
    action_id: &str,
    material_commit: &str,
    has_body: bool,
) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
    state.change.authority.write_owned(project, |authority| {
        authority
            .discard_provisional_definition_action(
                project,
                &sdable_core::action::ActionExecutionId::from(action_id.to_owned()),
            )
            .map_err(ErrorInput::from)
    })?;
    let action = state.change.authority.write_owned(project, |authority| {
        authority
            .admit_draft_creation_action(
                project,
                &change.id,
                command_id,
                &sdable_core::action::ActionExecutionId::from(action_id.to_owned()),
                material_commit,
                has_body,
                control_plane::now_ms()?,
            )
            .map_err(ErrorInput::from)
    })?;
    let _ = app.emit("sdable-action-execution-progress", &action);
    Ok(action)
}

pub(super) fn record_creation_failure(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    action_id: &str,
    command_id: &str,
    confirmation_basis: &str,
    material_basis: Option<&str>,
    error: &ErrorInput,
) {
    let primary =
        sdable_core::error::ErrorScope::named("defineChangeFailed").capture(error.clone());
    let diagnostic = crate::response::diagnostic("defineChangeFailed", primary.clone());
    let recorded = state.change.authority.write_owned(project, |authority| {
        authority
            .record_draft_creation_failure(
                project,
                &sdable_core::action::ActionExecutionId::from(action_id.to_owned()),
                command_id,
                material_basis,
                confirmation_basis,
                &diagnostic,
                primary.code,
                &primary.technical_detail,
                control_plane::now_ms()?,
            )
            .map_err(ErrorInput::from)
    });
    match recorded {
        Ok(action) => {
            let _ = app.emit("sdable-action-execution-progress", &action);
        }
        Err(handling) => crate::control_plane::task_supervisor::report(
            app,
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
        ),
    }
}

pub(super) fn materialize_retained_body(
    app: &tauri::AppHandle,
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeRecord,
    action_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    commit: &str,
) -> Result<(), ErrorInput> {
    let documents = change
        .definition_documents
        .clone()
        .ok_or("retained Definition body is unavailable")?;
    let (permit, database) = state.sessions.admit_project_continuation(project)?;
    let receipt_committed = state
        .change
        .authority
        .read_owned(project, |authority| {
            authority
                .definition_execution_receipt(action_id, project, &change.id)
                .map_err(ErrorInput::from)
        })?
        .is_some_and(|(_, actionable)| actionable);
    if !receipt_committed {
        let action = state.change.authority.read_owned(project, |authority| {
            authority
                .action_execution(
                    project,
                    &sdable_core::action::ActionExecutionId::from(action_id.to_owned()),
                )
                .map_err(ErrorInput::from)
        })?;
        if let Some(action) = action
            && !matches!(
                action.status,
                sdable_core::action::ActionStatus::Active
                    | sdable_core::action::ActionStatus::Completed
            )
        {
            state
                .change
                .reactivate_owned_definition_execution(project, action_id, &permit)?;
        }
    }
    let review = sdable_core::session::DefinitionReviewBundle {
        version: 1,
        locale: output_locale.key().to_owned(),
        title: Some(change.title.clone()),
        destination_ref: change.destination_ref.clone(),
        description: change.description.clone(),
        documents,
        schema_binding: None,
    };
    let _recorded = crate::commands::definition_materialization::materialize_retained_definition(
        app,
        project,
        &change.id,
        action_id,
        output_locale,
        commit,
        review,
        control_plane::change::DefinitionProgressOwner {
            project,
            permit: &permit,
        },
        &database,
    );
    Ok(())
}

pub(super) fn creation_command_projection(
    state: &RegistryState,
    project: &ProjectId,
    command_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<serde_json::Value, ErrorInput> {
    let command = sdable_core::authority::CommandId::from(command_id.to_owned());
    let action_id = draft_creation_action_id(command_id);
    let (created_change, action, definition) =
        state.change.authority.read_owned(project, |authority| {
            let created = authority
                .creation_outcome(project, &command)
                .map_err(ErrorInput::from)?;
            let action = authority
                .action_execution(
                    project,
                    &sdable_core::action::ActionExecutionId::from(action_id.clone()),
                )
                .map_err(ErrorInput::from)?;
            let definition = match &created {
                Some(change) => authority
                    .definition_execution_receipt(&action_id, project, &change.id)
                    .map_err(ErrorInput::from)?
                    .map(|(recorded, _)| {
                        serde_json::json!({
                            "status": "completed",
                            "changeRevision": recorded.revision,
                            "definitionFingerprint": recorded.definition_fingerprint,
                            "requirements": recorded.requirements,
                            "valid": true,
                            "message": crate::i18n::definition_recorded(output_locale)
                        })
                    }),
                None => None,
            };
            Ok::<_, ErrorInput>((created, action, definition))
        })?;
    let error = action
        .as_ref()
        .and_then(|action| action.result_summary.clone());
    Ok(serde_json::json!({
        "commandId": command_id,
        "createdChange": created_change,
        "action": action,
        "definition": definition,
        "error": error
    }))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn create_change(
    worker_app: tauri::AppHandle,
    project_id: String,
    title: String,
    command_id: String,
    description: Option<String>,
    spec_keys: Option<Vec<String>>,
    principle_keys: Option<Vec<String>>,
    destination_ref: Option<String>,
    context_change_ids: Option<Vec<String>>,
    initial_space: Option<String>,
    draft_originals: Option<Vec<sdable_core::authority::references::Original>>,
    restoration: Option<sdable_core::authority::FileRestoration>,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("create_change", move || {
        let state = worker_app.state::<RegistryState>();
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        let action_id = draft_creation_action_id(&command_id);
        let confirmation_basis = format!("form:{command_id}");
        let mut material: Option<String> = None;
        let outcome: Result<ChangeRecord, ErrorInput> = (|| {
            let source_path = registered_project_source(&state, &project)?;
            let (ref_name, commit) = state.git.execute_sync(|git| {
                resolve_change_ref(git, &source_path, destination_ref.clone())
            })?;
            if let Some(plan) = &restoration {
                state.git.execute_sync(|git| git.check_restoration(&source_path,&commit,plan).map_err(ErrorInput::source))?;
            }
            material = Some(commit.clone());
            emit_creation_preview(
                &worker_app,
                &project,
                &action_id,
                &command_id,
                &confirmation_basis,
                &commit,
            )?;
            let change = state.git.execute_sync(|git| {
                create_change_in_project(
                    git,
                    &state.resource_dir,
                    &state.change,
                    &project,
                    &source_path,
                    sdable_core::authority::CommandId::from(command_id.clone()),
                    sdable_core::authority::CreateChangeInput {
                        title,
                        initial_space,
                        draft_originals: draft_originals.unwrap_or_default(),
                        restoration,
                        description: description.ok_or("description is required")?,
                        spec_keys: spec_keys.unwrap_or_default(),
                        principle_keys: principle_keys.unwrap_or_default(),
                        destination_ref,
                        context_change_ids: context_change_ids
                            .unwrap_or_default()
                            .into_iter()
                            .map(sdable_core::authority::ChangeId::from)
                            .collect(),
                        ..Default::default()
                    },
                    Some((ref_name, commit)),
                )
            })?;
            admit_creation_action(
                &worker_app,
                &state,
                &project,
                &change,
                &command_id,
                &action_id,
                &change
                    .observation
                    .as_ref()
                    .map(|observation| observation.commit.clone())
                    .unwrap_or_default(),
                false,
            )?;
            state.change.authority.read_owned(&project, |repository| {
                repository
                    .change(&project, &change.id)
                    .map_err(ErrorInput::from)
            })
        })();
        let change = match outcome {
            Ok(change) => change,
            Err(error) => {
                record_creation_failure(
                    &worker_app,
                    &state,
                    &project,
                    &action_id,
                    &command_id,
                    &confirmation_basis,
                    material.as_deref(),
                    &error,
                );
                return Err(error);
            }
        };
        emit_change_projection_invalidation(&state, &project);
        state.publish_change_summaries(&project, std::slice::from_ref(&change.id));
        Ok::<_, ErrorInput>(change)
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("create_change"),
        output_locale,
        result,
    )
}

pub(super) fn get_draft_creation_command(
    state: State<'_, RegistryState>,
    project_id: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result: Result<_, ErrorInput> = (|| {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        creation_command_projection(&state, &project, &command_id, output_locale)
    })();
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("get_draft_creation_command"),
        output_locale,
        result,
    )
}
