use super::command_support::load_owned_definition_runtime;
use super::*;
use sdable_core::error::ErrorInput;

pub(super) type DefinitionInput = sdable_core::session::DefinitionReviewBundle;

fn validate_confirmed_definition_with_owner(
    state: &RegistryState,
    action_execution_id: &str,
    input: &DefinitionInput,
    owner: Option<control_plane::change::DefinitionProgressOwner<'_>>,
) -> Result<sdable_core::session::DefinitionConfirmationBasis, ErrorInput> {
    let action_execution = {
        let action_id =
            sdable_core::action::ActionExecutionId::from(action_execution_id.to_string());
        let action_executions = match owner {
            Some(owner) => state.change.persisted_action_snapshot_with_continuation(
                owner.project,
                &ActionReadScope::Execution(action_id),
                owner.permit,
            )?,
            None => {
                let project = state.change.action_project(&action_id)?;
                state
                    .change
                    .action_snapshot(&project, &ActionReadScope::Execution(action_id))?
            }
        };
        action_executions
            .execution(&sdable_core::action::ActionExecutionId::from(
                action_execution_id.to_string(),
            ))
            .cloned()
            .ok_or_else(|| "Definition ActionExecution is unavailable")?
    };
    let proposal_event_id = action_execution
        .confirmation_basis
        .ok_or_else(|| {
            "Definition must be presented in Chat and explicitly confirmed before materialization"
                .to_string()
        })
        .map_err(sdable_core::error::ErrorInput::message)?;
    if let Some(command_id) = action_execution.source_command_id.as_deref() {
        let project = &action_execution.project_id;
        let database = match owner {
            Some(owner) => state
                .sessions
                .store_path_continuation(project, owner.permit)?,
            None => state.sessions.store_path(project)?,
        };
        let repository = sdable_core::session::DefinitionPlanRepository::open(&database, project)
            .map_err(ErrorInput::source)?;
        if let Some(command) = repository
            .project_plan_confirmation(command_id)
            .map_err(ErrorInput::source)?
        {
            if command.action_id().as_str() != action_execution_id
                || command.change_id != action_execution.change_id
                || command.version.version_id != proposal_event_id
                || command.version.review != *input
                || command.version.material_commit.as_deref()
                    != action_execution.material_basis.as_deref()
            {
                return Err(
                    "Definition save differs from the exact Project plan confirmation".into(),
                );
            }
            return command.basis().map_err(ErrorInput::source);
        }
    }
    Err("Definition requires its Project plan confirmation command".into())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreatePrincipleInput {
    title: String,
    content: String,
}

pub(super) fn create_principle_from_chat(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, ErrorInput> {
    let input: CreatePrincipleInput = agents::decode_tool_arguments(arguments, "Principle")?;
    let state = app.state::<RegistryState>();
    ensure_registered_project(&state, project_id)?;
    let principle = state.change.behavior.create_principle(
        project_id,
        "project",
        PrincipleApplication::Optional,
        input.title,
        input.content,
    )?;
    serde_json::to_value(principle).map_err(ErrorInput::from)
}
pub(super) fn execute_definition_step<T>(
    app: &tauri::AppHandle,
    id: &str,
    key: &str,
    owner: control_plane::change::DefinitionProgressOwner<'_>,
    execute: impl FnOnce() -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    app.state::<RegistryState>()
        .change
        .run_definition_step_with_owner(
            id,
            key,
            execute,
            |receipt| {
                let _ = app.emit("sdable-action-execution-progress", receipt);
            },
            Some(owner),
        )
}
mod progress;
mod retained;
use progress::SaveSteps;
pub(crate) use retained::materialize_retained_definition;

pub(super) fn fail_definition(
    app: &tauri::AppHandle,
    action_execution_id: &str,
    error: &mut ErrorInput,
    owner: control_plane::change::DefinitionProgressOwner<'_>,
) {
    let validation_failure = error.is_rejection();
    let mut primary =
        sdable_core::error::ErrorScope::named("defineChangeFailed").capture(error.clone());
    let recording = app
        .state::<RegistryState>()
        .change
        .fail_owned_definition_execution(
            owner.project,
            action_execution_id,
            owner.permit,
            validation_failure,
            &primary,
        )
        .map(|receipt| {
            let _ = app.emit("sdable-action-execution-progress", &receipt);
        });
    if let Err(handling) = recording {
        primary.handling_failed(
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
        );
    }
    *error = primary.into();
}
pub(super) fn definition_materialization_receipt(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    definition_materialization_receipt_inner(
        state,
        project_id,
        change_id,
        action_execution_id,
        output_locale,
        None,
    )
}
pub(super) fn definition_materialization_receipt_owned(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    permit: &control_plane::project_handle::ProjectContinuation,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    definition_materialization_receipt_inner(
        state,
        project_id,
        change_id,
        action_execution_id,
        output_locale,
        Some(permit),
    )
}
fn definition_materialization_receipt_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    permit: Option<&control_plane::project_handle::ProjectContinuation>,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    let recorded = match permit {
        Some(permit) => {
            state
                .change
                .authority
                .read_owned_continuation(project_id, permit, |authority| {
                    authority
                        .definition_execution_receipt(action_execution_id, project_id, change_id)
                        .map_err(ErrorInput::from)
                })?
        }
        None => state.change.authority.read_owned(project_id, |authority| {
            authority
                .definition_execution_receipt(action_execution_id, project_id, change_id)
                .map_err(ErrorInput::from)
        })?,
    };
    let Some((recorded, _actionable)) = recorded else {
        return Ok(None);
    };
    let fingerprint = recorded
        .definition_fingerprint
        .ok_or_else(|| "Definition command receipt has no fingerprint")?;
    Ok(Some(serde_json::json!({
        "status": "completed",
        "actionExecutionId": action_execution_id,
        "changeRevision": recorded.revision,
        "definitionFingerprint": fingerprint,
        "requirements": recorded.requirements,
        "valid": true,
        "message": crate::i18n::definition_recorded(output_locale)
    })))
}
pub(super) fn safe_capability(value: &str) -> Result<&str, ErrorInput> {
    let value = value.trim();
    if !sdable_core::action::definition_plan::valid_capability_path(value) {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "invalid capability path: {value}"
        )));
    }
    Ok(value)
}
pub(super) fn safe_context(value: &str) -> Result<&str, ErrorInput> {
    let value = value.trim();
    if !sdable_core::openspec::valid_context_id(value) {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "invalid Context id: {value}"
        )));
    }
    Ok(value)
}
pub(super) fn set_skip_specs(
    change_root: &std::path::Path,
    skip_specs: bool,
) -> Result<(), ErrorInput> {
    let path = change_root.join(".openspec.yaml");
    let contents = std::fs::read_to_string(&path).map_err(ErrorInput::from)?;
    std::fs::write(path, metadata_with_skip_specs(&contents, skip_specs)).map_err(ErrorInput::from)
}

pub(super) fn metadata_with_skip_specs(contents: &str, skip_specs: bool) -> String {
    let mut lines = contents
        .lines()
        .filter(|line| !line.trim_start().starts_with("skip_specs:"))
        .map(str::to_string)
        .collect::<Vec<_>>();
    if skip_specs {
        lines.push("skip_specs: true".to_string());
    }
    let mut next = lines.join("\n");
    next.push('\n');
    next
}
pub(super) struct DefinitionSaveBasis {
    pub base_head: String,
    pub expected_revision: u64,
    predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn save_definition(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    input: &DefinitionInput,
    committed_receipt: Option<serde_json::Value>,
    basis: DefinitionSaveBasis,
    owner: control_plane::change::DefinitionProgressOwner<'_>,
    database: &std::path::Path,
) -> Result<serde_json::Value, ErrorInput> {
    let mut result: Result<_, ErrorInput> = (|| {
        let state = app.state::<RegistryState>();
        if let Some(receipt) = committed_receipt {
            crate::commands::turn_action_receipts::finish_definition(
                &state,
                project_id,
                change_id,
                action_execution_id,
                owner.permit,
            );
            return Ok(receipt);
        }
        let runtime = load_owned_definition_runtime(&state, project_id, change_id, owner.permit)?;
        require_change_capability(
            "Materialize Definition",
            runtime.capabilities.materialize_definition,
        )?;
        let (source_path, resource_dir, selected_node, change) = {
            let registry = state.registry.lock()?;
            let project = registry
                .projects()
                .iter()
                .find(|project| &project.id == project_id)
                .ok_or_else(|| "project is not registered")?;
            (
                project.source_path.clone(),
                state.resource_dir.clone(),
                selected_node_command(&state)?,
                runtime.change,
            )
        };
        execute_definition_step(app, action_execution_id, "recordDescription", owner, || {
            input
                .validate_description(&change.description)
                .map_err(ErrorInput::message)
        })?;
        let base_ref = change
            .destination_ref
            .clone()
            .or_else(|| change.workspace.base_ref.clone())
            .unwrap_or_else(|| "HEAD".to_string());
        let change_name = change
            .open_spec_change_name
            .as_deref()
            .ok_or("OpenSpec Change name is unavailable")?;
        let steps = SaveSteps::new(app, action_execution_id, owner)?;
        let material_context = super::definition_materials::temporary::MaterialContext {
            on_started: None,
            project_id,
            change_id: Some(change_id),
            database_path: database,
            owner: change_id.as_str(),
            request_id: action_execution_id,
        };
        let validated = state.git.execute_sync(|git| {
            super::definition_materials::temporary::with_material_and_steps(
                git,
                &source_path,
                &material_context,
                &basis.base_head,
                &base_ref,
                &steps,
                |_git, workspace, executor| {
                    if let Some(binding) = input.schema_binding.as_ref() {
                        let resolution = sdable_core::openspec::select_project_schema(
                            executor,
                            workspace,
                            &resource_dir,
                            selected_node.as_deref(),
                            &binding.schema,
                        )
                        .map_err(ErrorInput::source)?;
                        if !binding.matches(&resolution) {
                            return Err(sdable_core::error::ErrorInput::message(
                                "The Plan's saved workflow identity no longer matches its material; prepare and confirm a new Plan",
                            ));
                        }
                    }
                    if let Some(ancestors) = basis.predecessors {
                        super::predecessor_sync::compose_member_baseline(
                            &super::predecessor_sync::BaselineInputs {
                                git: _git,
                                source: &source_path,
                                database,
                                project: project_id,
                                resources: &resource_dir,
                                node: selected_node.as_deref(),
                            },
                            ancestors,
                            workspace,
                            executor,
                        )?;
                    }
                    super::definition_materials::validate_with_steps(
                        executor,
                        workspace,
                        &resource_dir,
                        selected_node.as_deref(),
                        change_name,
                        &change.title,
                        input,
                        &steps,
                        crate::commands::context_governance::creation_pin(
                            _git,
                            &source_path,
                            &state.change,
                            project_id,
                            Some(change_id),
                        )?
                        .as_deref(),
                    )
                },
            )
        })?;
        if let Some(digest) = validated.governance_binding_digest.as_deref() {
            super::context_governance::bind_definition_action_digest(
                &state,
                project_id,
                change_id,
                action_execution_id,
                digest,
                Some(owner.permit),
            )?;
        }
        let documents = validated.documents;
        let spec_impacts = validated.spec_impacts;
        let requirements = validated.requirements;
        let fingerprint = sdable_core::authority::definition_documents_fingerprint(&documents);
        {
            let runtime =
                load_owned_definition_runtime(&state, project_id, change_id, owner.permit)?;
            require_change_capability(
                "Record Definition",
                runtime.capabilities.materialize_definition,
            )?;
            state.change.authority.write_owned_continuation(
                project_id,
                owner.permit,
                |authority| {
                    let mut next = authority
                        .begin_change(
                            project_id,
                            change_id,
                            &[
                                sdable_core::authority::CommandId::from(format!(
                                    "materialize-definition:{action_execution_id}"
                                )),
                                sdable_core::authority::CommandId::from(format!(
                                    "confirm-description:{action_execution_id}"
                                )),
                            ],
                            &[],
                        )
                        .map_err(ErrorInput::from)?;
                    if next
                        .definition_execution_receipt(action_execution_id, project_id, change_id)
                        .is_none()
                    {
                        next.record_definition(
                            project_id,
                            change_id,
                            sdable_core::authority::CommandId::from(format!(
                                "materialize-definition:{action_execution_id}"
                            )),
                            basis.expected_revision,
                            base_ref.to_string(),
                            basis.base_head.clone(),
                            fingerprint.clone(),
                            documents,
                            spec_impacts,
                            requirements,
                        )
                        .map_err(ErrorInput::from)?;
                    }
                    next.commit().map_err(ErrorInput::from)?;
                    Ok(())
                },
            )?;
            emit_change_resource_projection_invalidation(&state, project_id, change_id);
            state.publish_change_summaries(project_id, std::slice::from_ref(change_id));
            crate::commands::orchestration::wake_candidates(&state, project_id);
            crate::control_plane::session_realtime::publish_change_definition_material(
                &state,
                project_id,
                change_id,
                crate::control_plane::session_realtime::DefinitionMaterialCause::Materialization,
                Some(action_execution_id.to_owned()),
            );
        }
        crate::commands::turn_action_receipts::finish_definition(
            &state,
            project_id,
            change_id,
            action_execution_id,
            owner.permit,
        );
        let receipt = definition_materialization_receipt_owned(
            &state,
            project_id,
            change_id,
            action_execution_id,
            output_locale,
            owner.permit,
        )?
        .ok_or_else(|| {
            "Definition command receipt is unavailable after authority commit".to_string()
        })
        .map_err(sdable_core::error::ErrorInput::message)?;
        Ok(receipt)
    })();
    if let Err(error) = &mut result {
        fail_definition(app, action_execution_id, error, owner);
    }
    result
}

pub(super) fn materialize_change_definition(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    arguments: serde_json::Value,
    predecessors: Option<sdable_core::initiative_plan::InitiativePlanAncestors>,
    owner: control_plane::change::DefinitionProgressOwner<'_>,
    database: &std::path::Path,
) -> Result<serde_json::Value, ErrorInput> {
    let prepared: Result<_, ErrorInput> = (|| {
        let input: DefinitionInput = serde_json::from_value(arguments).map_err(|error| {
            let detail = format!("invalid Change definition: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        let expected_locale = match output_locale {
            sdable_core::session_context::OutputLocale::EnUs => "en-US",
            sdable_core::session_context::OutputLocale::ZhCn => "zh-CN",
        };
        if input.locale != expected_locale {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Definition review locale {} differs from session locale {expected_locale}",
                input.locale
            )));
        }
        sdable_core::session::validate_definition_review_for_binding(&input)
            .map_err(sdable_core::error::ErrorInput::message)?;
        if input.description.trim().is_empty() {
            return Err("confirmed description is required".into());
        }
        if !input.documents.uses_files()
            && (input.documents.proposal.trim().is_empty()
                || input.documents.design.trim().is_empty()
                || input.documents.tasks.trim().is_empty())
        {
            return Err("confirmed proposal, design, and tasks are required".into());
        }
        let file_specs = input.documents.file_spec_documents();
        for spec in input.documents.specs.iter().chain(file_specs.iter()) {
            safe_capability(&spec.capability)?;
        }
        let state = app.state::<RegistryState>();
        let committed_receipt = definition_materialization_receipt_owned(
            &state,
            project_id,
            change_id,
            action_execution_id,
            output_locale,
            owner.permit,
        )?;
        let confirmed_basis = validate_confirmed_definition_with_owner(
            &state,
            action_execution_id,
            &input,
            Some(owner),
        )?;
        let definition_read_head = {
            let id = sdable_core::action::ActionExecutionId::from(action_execution_id.to_string());
            state
                .change
                .persisted_action_snapshot_with_continuation(
                    project_id,
                    &ActionReadScope::Execution(id.clone()),
                    owner.permit,
                )?
                .execution(&id)
                .and_then(|execution| execution.material_basis.clone())
                .ok_or_else(|| "Definition ActionExecution has no exact material commit")?
        };
        Ok((
            input,
            committed_receipt,
            DefinitionSaveBasis {
                base_head: definition_read_head,
                expected_revision: confirmed_basis.change_revision,
                predecessors,
            },
        ))
    })();
    match prepared {
        Ok((input, committed_receipt, basis)) => save_definition(
            app,
            project_id,
            change_id,
            action_execution_id,
            output_locale,
            &input,
            committed_receipt,
            basis,
            owner,
            database,
        ),
        Err(mut error) => {
            fail_definition(app, action_execution_id, &mut error, owner);
            Err(error)
        }
    }
}
