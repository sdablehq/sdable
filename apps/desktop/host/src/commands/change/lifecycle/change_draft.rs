use super::*;
use sdable_core::error::ErrorInput;

#[path = "change_draft/cleanup.rs"]
mod cleanup;
#[path = "change_draft/creation.rs"]
mod creation;
pub(crate) use cleanup::{delete_change_result, schedule_retained_workspace_cleanup};
use creation::{
    admit_creation_action, draft_creation_action_id, emit_creation_preview,
    materialize_retained_body, record_creation_failure,
};

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn create_change(
    worker_app: tauri::AppHandle,
    project_id: String,
    title: String,
    command_id: String,
    description: Option<String>,
    spec_keys: Option<Vec<String>>,
    principle_keys: Option<Vec<String>>,
    destination_ref: Option<String>,
    context_change_ids: Option<Vec<String>>,
    delivery: Option<sdable_core::authority::delivery::DeliveryDefinition>,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    creation::create_change(
        worker_app,
        project_id,
        title,
        command_id,
        description,
        spec_keys,
        principle_keys,
        destination_ref,
        context_change_ids,
        delivery,
        output_locale,
    )
    .await
}

#[tauri::command(root = "crate")]
pub fn get_draft_creation_command(
    state: State<'_, RegistryState>,
    project_id: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    creation::get_draft_creation_command(state, project_id, command_id, output_locale)
}

pub(super) fn resolve_change_ref(
    git: &crate::git::GitSession,
    source_path: &std::path::Path,
    requested: Option<String>,
) -> Result<(String, String), ErrorInput> {
    let observation = git.observe(source_path).map_err(ErrorInput::source)?;
    let ref_name = requested
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or(observation.branch)
        .or(observation.head)
        .ok_or_else(|| "Change requires a resolvable Git branch or commit")?;
    let commit = git
        .resolve_ref_or_unborn(source_path, &ref_name)
        .map_err(ErrorInput::source)?;
    Ok((ref_name, commit))
}

pub(super) fn check_draft_workflow(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    commit: &str,
) -> Result<bool, ErrorInput> {
    use sdable_core::openspec::{
        OpenSpecRuntimeError, parse_project_schema, require_available_workflow,
        select_committed_project_config,
    };
    let config_paths: Vec<String> = sdable_core::openspec::project_config_relative_paths()
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    let files = git
        .read_selected_commit_files(source, commit, &config_paths)
        .map_err(ErrorInput::source)?;
    if let Some((path, bytes)) = select_committed_project_config(&files)
        && let Some(schema) = parse_project_schema(bytes, path)
            .map_err(OpenSpecRuntimeError::into_definition_error)?
    {
        require_available_workflow(&schema).map_err(OpenSpecRuntimeError::into_definition_error)?;
        if schema == sdable_core::openspec::SDABLE_SCHEMA_NAME {
            let shadow = format!("openspec/schemas/{schema}/schema.yaml");
            if !git
                .read_selected_commit_files(source, commit, &[shadow])
                .map_err(ErrorInput::source)?
                .is_empty()
            {
                return Err(ErrorInput::source(
                    sdable_core::openspec::OpenSpecRuntimeError::Governance(format!(
                        "OpenSpec schema {schema} must resolve from package, not project"
                    )),
                ));
            }
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn retain_formal_pin(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    resources: &std::path::Path,
    formal: bool,
) -> Result<Option<String>, ErrorInput> {
    if !formal {
        return Ok(None);
    }
    let pin = sdable_core::openspec::formal_package_pin(resources).map_err(ErrorInput::source)?;
    git.retain_governance_pin(source, &pin)
        .map(Some)
        .map_err(ErrorInput::source)
}

pub(crate) fn create_change_result(
    state: &RegistryState,
    project_id: String,
    title: String,
    command_id: String,
    description: Option<String>,
    spec_keys: Option<Vec<String>>,
    principle_keys: Option<Vec<String>>,
    destination_ref: Option<String>,
    context_change_ids: Option<Vec<String>>,
) -> Result<ChangeRecord, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(state, &project_id)?;
    let registry = state.registry.lock()?;
    let source_path = registry
        .projects()
        .iter()
        .find(|project| project.id == project_id)
        .map(|project| project.source_path.clone())
        .ok_or_else(|| "project is not registered")?;
    drop(registry);
    let change = state.git.execute_sync(|git| {
        create_change_in_project(
            git,
            &state.resource_dir,
            &state.change,
            &project_id,
            &source_path,
            sdable_core::authority::CommandId::from(command_id),
            sdable_core::authority::CreateChangeInput {
                title,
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
            None,
        )
    })?;
    emit_change_projection_invalidation(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change.id));
    Ok(change)
}

pub(crate) enum DraftSource<'a> {
    Fields(Box<sdable_core::authority::CreateChangeInput>),
    Retained {
        source: &'a sdable_core::authority::ChangeId,
        expected_revision: u64,
    },
}

pub(crate) fn create_draft_in_project(
    git: &crate::git::GitSession,
    resources: &std::path::Path,
    change: &crate::control_plane::change::ChangeController,
    project_id: &ProjectId,
    source_path: &std::path::Path,
    command_id: sdable_core::authority::CommandId,
    source: DraftSource<'_>,
    observation: Option<(String, String)>,
    on_resolved: impl FnOnce(&str, &str) -> Result<(), ErrorInput>,
) -> Result<ChangeRecord, ErrorInput> {
    if let DraftSource::Retained {
        source: source_id,
        expected_revision,
    } = &source
        && let Some(change) = change.authority.read_owned(project_id, |authority| {
            authority
                .cancelled_plan_draft_receipt(
                    project_id,
                    source_id,
                    *expected_revision,
                    &command_id,
                )
                .map_err(ErrorInput::from)
        })?
    {
        return Ok(change);
    }
    let requested = match &source {
        DraftSource::Fields(input) => input.destination_ref.clone(),
        DraftSource::Retained { .. } => None,
    };
    let (change_ref, observation_commit) = match observation {
        Some(observed) => observed,
        None => resolve_change_ref(git, source_path, requested)?,
    };
    on_resolved(&change_ref, &observation_commit)?;
    let replay = matches!(&source, DraftSource::Fields(_))
        && change.authority.read_owned(project_id, |authority| {
            authority
                .creation_command_receipt(project_id, &command_id)
                .map(|receipt| receipt.is_some())
                .map_err(ErrorInput::from)
        })?;
    let pin = if replay {
        None
    } else {
        let formal = check_draft_workflow(git, source_path, &observation_commit)?;
        retain_formal_pin(git, source_path, resources, formal)?
    };
    match source {
        DraftSource::Retained {
            source: source_id,
            expected_revision,
        } => change.authority.write_owned(project_id, |repository| {
            repository
                .create_draft_from_cancelled_plan_with_pin(
                    project_id,
                    source_id,
                    expected_revision,
                    command_id,
                    sdable_core::authority::DraftGitObservation {
                        ref_name: change_ref,
                        commit: observation_commit,
                    },
                    pin.as_deref(),
                )
                .map_err(ErrorInput::from)
        }),
        DraftSource::Fields(mut input) => {
            input.title = input.title.trim().to_string();
            if input.title.is_empty() {
                return Err(agents::tool_rejection("change title cannot be empty"));
            }
            input.description = input.description.trim().to_string();
            input.principle_keys = change
                .behavior
                .snapshot(project_id)?
                .selected_optional_keys(project_id, &input.principle_keys)
                .map_err(sdable_core::error::ErrorInput::message)?;
            input.destination_ref = Some(change_ref.clone());
            change.authority.write_owned(project_id, |repository| {
                repository
                    .create_change_observed_with_pin(
                        project_id,
                        command_id,
                        *input,
                        change_ref,
                        observation_commit,
                        pin.as_deref(),
                    )
                    .map_err(ErrorInput::from)
            })
        }
    }
}

pub(crate) fn create_change_in_project(
    git: &crate::git::GitSession,
    resources: &std::path::Path,
    change: &crate::control_plane::change::ChangeController,
    project_id: &ProjectId,
    source_path: &std::path::Path,
    command_id: sdable_core::authority::CommandId,
    input: sdable_core::authority::CreateChangeInput,
    observation: Option<(String, String)>,
) -> Result<ChangeRecord, ErrorInput> {
    create_draft_in_project(
        git,
        resources,
        change,
        project_id,
        source_path,
        command_id,
        DraftSource::Fields(Box::new(input)),
        observation,
        |_, _| Ok(()),
    )
}

fn create_draft_from_plan_in_project(
    git: &crate::git::GitSession,
    resources: &std::path::Path,
    changes: &crate::control_plane::change::ChangeController,
    project: &ProjectId,
    source: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    command: sdable_core::authority::CommandId,
    project_source: impl FnOnce() -> Result<std::path::PathBuf, ErrorInput>,
    on_resolved: impl FnOnce(&str, &str) -> Result<(), ErrorInput>,
) -> Result<ChangeRecord, ErrorInput> {
    create_draft_in_project(
        git,
        resources,
        changes,
        project,
        &project_source()?,
        command,
        DraftSource::Retained {
            source,
            expected_revision,
        },
        None,
        on_resolved,
    )
}

#[tauri::command(async, root = "crate")]
pub async fn create_draft_from_cancelled_plan(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = control_plane::blocking::run("create_draft_from_cancelled_plan", move || {
        let state = app.state::<RegistryState>();
        let project = ProjectId::from(project_id);
        let source = sdable_core::authority::ChangeId::from(change_id);
        ensure_registered_project(&state, &project)?;
        let action_id = draft_creation_action_id(&command_id);
        let confirmation_basis = format!("cancelled:{command_id}");
        let mut material: Option<String> = None;
        let outcome: Result<ChangeRecord, ErrorInput> = (|| {
            let change = state.git.execute_sync(|git| {
                create_draft_from_plan_in_project(
                    git,
                    &state.resource_dir,
                    &state.change,
                    &project,
                    &source,
                    expected_revision,
                    command_id.clone().into(),
                    || registered_project_source(&state, &project),
                    |_, commit| {
                        material = Some(commit.to_owned());
                        emit_creation_preview(
                            &app,
                            &project,
                            &action_id,
                            &command_id,
                            &confirmation_basis,
                            commit,
                        )
                    },
                )
            })?;
            let observation = change
                .observation
                .clone()
                .ok_or("Cancelled Draft creation has no fixed Git observation")?;
            let has_body = change.definition_documents.is_some();
            admit_creation_action(
                &app,
                &state,
                &project,
                &change,
                &command_id,
                &action_id,
                &observation.commit,
                has_body,
            )?;
            if has_body {
                materialize_retained_body(
                    &app,
                    &state,
                    &project,
                    &change,
                    &action_id,
                    output_locale,
                    &observation.commit,
                )?;
            }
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
                    &app,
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

#[tauri::command(async, root = "crate")]
pub async fn set_change_context_changes(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    context_change_ids: Vec<String>,
    expected_revision: u64,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("set_change_context_changes", move || {
        let state = app.state::<RegistryState>();
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        ensure_registered_project(&state, &project_id)?;
        let change = state
            .change
            .authority
            .write_owned(&project_id, |authority| {
                let mut next = authority
                    .begin_change(
                        &project_id,
                        &change_id,
                        &[sdable_core::authority::CommandId::from(command_id.clone())],
                        &context_change_ids
                            .iter()
                            .cloned()
                            .map(sdable_core::authority::ChangeId::from)
                            .collect::<Vec<_>>(),
                    )
                    .map_err(ErrorInput::from)?;
                let change = next
                    .set_context_changes(
                        &project_id,
                        &change_id,
                        sdable_core::authority::CommandId::from(command_id),
                        expected_revision,
                        context_change_ids
                            .into_iter()
                            .map(sdable_core::authority::ChangeId::from)
                            .collect(),
                    )
                    .map_err(ErrorInput::from)?;
                next.commit().map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(change)
            })?;
        emit_change_projection_invalidation(&state, &project_id);
        state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
        Ok::<_, ErrorInput>(change)
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("set_change_context_changes"),
        output_locale,
        result,
    )
}
pub(super) fn update_change_draft_result(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    title: String,
    description: Option<String>,
    spec_keys: Option<Vec<String>>,
    principle_keys: Option<Vec<String>>,
    destination_ref: Option<String>,
    delivery: Option<sdable_core::authority::delivery::DeliveryDefinition>,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let source_path = registered_project_source(&state, &project_id)?;
    let (change_ref, observation_commit) = state
        .git
        .execute_sync(|git| resolve_change_ref(git, &source_path, destination_ref))?;
    if let Some(d) = delivery.as_ref() {
        state.git.execute_sync(|git| {
            validate_delivery_basis(git, &source_path, &observation_commit, d)
        })?;
    }
    let principle_keys = state
        .change
        .behavior
        .snapshot(&project_id)?
        .selected_optional_keys(&project_id, &principle_keys.unwrap_or_default())
        .map_err(sdable_core::error::ErrorInput::message)?;
    let runtime = load_change_runtime(&state, &project_id, &change_id)?;
    require_change_capability("Edit Draft", runtime.capabilities.edit_draft)?;
    let previous = runtime.change;
    let change = state
        .change
        .authority
        .write_owned(&project_id, |authority| {
            let mut next = authority
                .begin_change(
                    &project_id,
                    &change_id,
                    &[sdable_core::authority::CommandId::from(command_id.clone())],
                    &[],
                )
                .map_err(ErrorInput::from)?;
            let refresh_observation = previous.destination_ref.as_deref()
                != Some(change_ref.as_str())
                || previous.observation.is_none();
            let change = next
                .update_draft_definition(
                    &project_id,
                    &change_id,
                    sdable_core::authority::CommandId::from(command_id),
                    expected_revision,
                    title,
                    description.ok_or("description is required")?,
                    spec_keys.unwrap_or_default(),
                    Vec::new(),
                    principle_keys,
                    Some(change_ref.clone()),
                    delivery,
                )
                .map_err(ErrorInput::from)?;
            let change = if refresh_observation {
                next.set_draft_observation(&project_id, &change.id, change_ref, observation_commit)
                    .map_err(ErrorInput::from)?
            } else {
                change
            };
            next.commit().map_err(ErrorInput::from)?;
            Ok::<_, ErrorInput>(change)
        })?;
    emit_change_resource_projection_invalidation(&state, &project_id, &change.id);
    crate::commands::orchestration::wake_candidates(&state, &project_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change.id));
    Ok(change)
}
#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn update_change_draft(
    worker_app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    title: String,
    description: Option<String>,
    spec_keys: Option<Vec<String>>,
    principle_keys: Option<Vec<String>>,
    destination_ref: Option<String>,
    delivery: Option<sdable_core::authority::delivery::DeliveryDefinition>,
    expected_revision: u64,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("update_change_draft", move || {
        let state = worker_app.state::<RegistryState>();
        update_change_draft_result(
            state,
            project_id,
            change_id,
            title,
            description,
            spec_keys,
            principle_keys,
            destination_ref,
            delivery,
            expected_revision,
            command_id,
        )
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("update_change_draft"),
        output_locale,
        result,
    )
}
#[tauri::command(async, root = "crate")]
pub async fn add_visual_result_requirement(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    content: String,
    expected_revision: u64,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("add_visual_result_requirement", move || {
        let state = app.state::<RegistryState>();
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        ensure_registered_project(&state, &project_id)?;
        let runtime = load_change_runtime(&state, &project_id, &change_id)?;
        require_change_capability("Add Draft Requirement", runtime.capabilities.edit_draft)?;
        let change = state
            .change
            .authority
            .write_owned(&project_id, |authority| {
                let mut next = authority
                    .begin_change(
                        &project_id,
                        &change_id,
                        &[sdable_core::authority::CommandId::from(command_id.clone())],
                        &[],
                    )
                    .map_err(ErrorInput::from)?;
                let change = next
                    .add_draft_requirement(
                        &project_id,
                        &change_id,
                        sdable_core::authority::CommandId::from(command_id),
                        expected_revision,
                        sdable_core::authority::RequirementDefinition {
                            kind: sdable_core::authority::RequirementKind::VisualResult,
                            spec: String::new(),
                            operation: sdable_core::authority::RequirementOperation::Added,
                            content,
                            scenarios: Vec::new(),
                        },
                    )
                    .map_err(ErrorInput::from)?;
                next.commit().map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(change)
            })?;
        emit_change_projection_invalidation(&state, &project_id);
        Ok::<_, ErrorInput>(change)
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("add_visual_result_requirement"),
        output_locale,
        result,
    )
}
#[tauri::command(async, root = "crate")]
pub async fn remove_change_requirement(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    requirement_id: String,
    expected_revision: u64,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("remove_change_requirement", move || {
        let state = app.state::<RegistryState>();
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        let requirement_id = sdable_core::authority::RequirementId::from(requirement_id);
        ensure_registered_project(&state, &project_id)?;
        let runtime = load_change_runtime(&state, &project_id, &change_id)?;
        require_change_capability("Remove Draft Requirement", runtime.capabilities.edit_draft)?;
        let change = state
            .change
            .authority
            .write_owned(&project_id, |authority| {
                let mut next = authority
                    .begin_change(
                        &project_id,
                        &change_id,
                        &[sdable_core::authority::CommandId::from(command_id.clone())],
                        &[],
                    )
                    .map_err(ErrorInput::from)?;
                let change = next
                    .remove_draft_requirement(
                        &project_id,
                        &change_id,
                        sdable_core::authority::CommandId::from(command_id),
                        expected_revision,
                        &requirement_id,
                    )
                    .map_err(ErrorInput::from)?;
                next.commit().map_err(ErrorInput::from)?;
                Ok::<_, ErrorInput>(change)
            })?;
        emit_change_projection_invalidation(&state, &project_id);
        state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
        Ok::<_, ErrorInput>(change)
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("remove_change_requirement"),
        output_locale,
        result,
    )
}
#[tauri::command(async, root = "crate")]
pub async fn delete_change(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = delete_change_result(app, project_id, change_id, expected_revision, false).await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("delete_change"),
        output_locale,
        result,
    )
}
#[tauri::command(async, root = "crate")]
pub async fn remove_change(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_revision: u64,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = delete_change_result(app, project_id, change_id, expected_revision, true).await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("remove_change"),
        output_locale,
        result,
    )
}
pub(super) fn rework_change_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    let change = commit_rework_inner(state, project_id, change_id, expected_revision, command_id)?;
    publish_committed_rework(state, project_id, change_id);
    Ok(change)
}

pub(super) fn commit_rework_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    expected_revision: u64,
    command_id: String,
) -> Result<ChangeRecord, ErrorInput> {
    ensure_registered_project(state, project_id)?;
    let runtime = load_change_runtime(state, project_id, change_id)?;
    if runtime.change.stage == sdable_core::authority::Stage::Ready {
        require_change_capability("Rework", runtime.capabilities.rework)?;
    }
    state
        .change
        .authority
        .write_owned(project_id, |repository| {
            repository
                .commit_rework(
                    project_id,
                    change_id,
                    sdable_core::authority::CommandId::from(command_id),
                    expected_revision,
                )
                .map_err(ErrorInput::from)
        })
}

pub(super) fn publish_committed_rework(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) {
    emit_change_projection_invalidation(state, project_id);
    state.publish_change_summaries(project_id, std::slice::from_ref(change_id));
    crate::commands::work_round::observation::wake(state, project_id, Some(change_id.clone()));
}

#[cfg(test)]
#[path = "change_draft/tests.rs"]
mod tests;

pub(crate) fn requires_definition_documents(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    commit: &str,
) -> Result<bool, ErrorInput> {
    let paths: Vec<_> = sdable_core::openspec::project_config_relative_paths()
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    Ok(!git
        .read_selected_commit_files(source, commit, &paths)
        .map_err(ErrorInput::source)?
        .is_empty())
}

pub(super) fn validate_delivery_basis(
    git: &crate::git::GitSession,
    source: &std::path::Path,
    commit: &str,
    definition: &sdable_core::authority::delivery::DeliveryDefinition,
) -> Result<(), ErrorInput> {
    definition.validate().map_err(ErrorInput::source)?;
    if let Some(sdable_core::authority::delivery::SpecRevision::Markdown {
        path, original, ..
    }) = &definition.revision
    {
        let files = git
            .read_selected_commit_files(source, commit, std::slice::from_ref(path))
            .map_err(ErrorInput::source)?;
        if files.get(std::path::Path::new(path)).map(|s| s.as_slice()) != Some(original.as_bytes())
        {
            return Err("The selected Markdown document changed. Read the committed version before confirming.".into());
        }
    }
    Ok(())
}

#[tauri::command(async, root = "crate")]
pub async fn read_delivery_markdown(
    app: tauri::AppHandle,
    project_id: String,
    destination_ref: Option<String>,
    path: String,
) -> Result<String, crate::response::CommandError> {
    crate::command_error_scope!("read_delivery_markdown", async {
        control_plane::blocking::run("read_delivery_markdown", move || {
            if !sdable_core::authority::delivery::valid_markdown_path(&path) {
                return Err("Expected a project-relative Markdown path".into());
            }
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let source = registered_project_source(&state, &project)?;
            state.git.execute_sync(|git| {
                let (_, commit) = resolve_change_ref(git, &source, destination_ref)?;
                let mut files = git
                    .read_selected_commit_files(&source, &commit, std::slice::from_ref(&path))
                    .map_err(ErrorInput::source)?;
                let bytes = files
                    .remove(std::path::Path::new(&path))
                    .ok_or("No committed Markdown file at this path")?;
                if bytes.len() > 768 * 1024 {
                    return Err("Document too large to include in a revision".into());
                }
                let text = String::from_utf8(bytes).map_err(ErrorInput::source)?;
                if text.trim().is_empty() || text.contains('\0') {
                    return Err("Expected non-empty Markdown".into());
                }
                Ok(text)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn delivery_discussion(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    revision: u64,
    source: Option<String>,
    enabled: Option<bool>,
) -> Result<Option<serde_json::Value>, crate::response::CommandError> {
    crate::command_error_scope!("delivery_discussion", async {
        control_plane::blocking::run("delivery_discussion", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            ensure_registered_project(&state, &project)?;
            match (source, enabled) {
                (Some(source), Some(enabled)) => {
                    state.change.authority.write_owned(&project, |repo| {
                        repo.set_discussion_option(&project, &change, revision, &source, enabled)?;
                        repo.discussion_option(&project, &change, revision)
                    })
                }
                (None, None) => state.change.authority.read_owned(&project, |repo| {
                    repo.discussion_option(&project, &change, revision)
                }),
                _ => Err("Expected a discussion source and a decision together".into()),
            }
        })
        .await
    })
}
