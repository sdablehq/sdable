use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{AgentSession, DefinitionPreparation, DefinitionRevisionBasis, TurnId};

fn reserve_preparation(
    state: &RegistryState,
    session: &AgentSession,
    turn: &TurnId,
    source: &std::path::Path,
    source_ref: &str,
    revision_basis: Option<DefinitionRevisionBasis>,
) -> Result<(DefinitionPreparation, Option<DefinitionPreparation>), ErrorInput> {
    let invocation = agents::current_tool_invocation()
        .ok_or("Definition preparation requires authenticated ToolInvocation")?;
    let request = &invocation.invocation_id;
    let expected = {
        let store = state.sessions.read_turn(turn)?;
        if let Some(saved) = store
            .definition_revision_preparation_reservation(&session.id, turn, request)
            .map_err(ErrorInput::source)?
        {
            if saved.preparation.revision_basis != revision_basis {
                return Err("Prepared request has a different Definition basis".into());
            }
            return Ok((saved.preparation, saved.expected));
        }
        store.completed_definition_preparation_binding(turn)
    };
    let preparation = DefinitionPreparation {
        turn_id: turn.clone(),
        request_id: Some(request.clone()),
        source_ref: Some(source_ref.to_owned()),
        material_commit: state.git.execute_sync(|git| {
            git.resolve_ref_or_unborn(source, source_ref)
                .map_err(ErrorInput::source)
        })?,
        revision_basis,
    };
    state.sessions.with_turn_owned(turn, |store| {
        let mut next = store.clone();
        let saved = next
            .reserve_definition_revision_preparation(
                &session.id,
                turn,
                preparation,
                expected.as_ref(),
            )
            .map_err(ErrorInput::source)?;
        store.persist(next)?;
        Ok((saved.preparation, saved.expected))
    })
}

pub(crate) fn project_database_path(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<PathBuf, ErrorInput> {
    let projects = state
        .project_data
        .lock()
        .map_err(|_| "Project data lock poisoned")?;
    Ok(projects
        .get(project_id)
        .filter(|project| project.is_active())
        .ok_or("Project data is not active")?
        .paths
        .database
        .clone())
}

pub(super) fn inspect(
    state: &RegistryState,
    session: &AgentSession,
    source: &std::path::Path,
    owner: &str,
    change_id: Option<&sdable_core::authority::ChangeId>,
    preparation: &DefinitionPreparation,
    name: &str,
    description: &str,
    title: &str,
    request: &str,
    schema: Option<&sdable_core::openspec::OpenSpecSchema>,
) -> Result<serde_json::Value, ErrorInput> {
    let project_id = &session.project_id;
    let node = selected_node_command(state)?;
    let database = project_database_path(state, project_id)?;
    let on_started = || {
        crate::control_plane::session_realtime::publish_definition_material(
            state,
            session,
            crate::control_plane::session_realtime::DefinitionMaterialCause::PlanPreparation,
            Some(owner.to_owned()),
        )
    };
    let context = super::definition_materials::temporary::MaterialContext {
        on_started: change_id
            .is_none()
            .then_some(&on_started as &(dyn Fn() + Send + Sync)),
        project_id,
        change_id,
        database_path: &database,
        owner,
        request_id: request,
    };
    state.git.execute_sync(|git| super::definition_materials::temporary::with_material(
        git,
        source,
        &context,
        &preparation.material_commit,
        preparation
            .source_ref
            .as_deref()
            .ok_or("Definition preparation source is missing")?,
        |_git, workspace, executor| {
            let mut value = super::definition_materials::instructions(
                executor,
                workspace,
                &state.resource_dir,
                node.as_deref(),
                name,
                description,
                title,
                crate::commands::context_governance::creation_pin(
                    _git, source, &state.change, project_id, change_id,
                )?.as_deref(),
                schema,
            )?;
            let specs = sdable_core::openspec::OpenSpecCatalog::locations(workspace)
                .map_err(ErrorInput::source)?;
            value["materialCommit"] = serde_json::json!(preparation.material_commit);
            value["currentSpecKeys"] =
                serde_json::json!(specs.iter().map(|item| &item.key).collect::<Vec<_>>());
            value["contextInstruction"] = serde_json::json!(
                "Read the prepared Current Spec contents through sdable_read_context or sdable_read_context_batch after this call. Those entries come from this exact commit. Temporary output paths are scoped to this completed preparation; do not read the execution checkout for Definition inputs or write replacement plan files yourself."
            );
            Ok(value)
        },
    ))
}

fn preparation_outcome(
    mut value: serde_json::Value,
    current: &DefinitionPreparation,
    previous: Option<&DefinitionPreparation>,
    target: &str,
    instruction: &str,
) -> agents::ToolOutcome {
    let Some(previous) = previous.filter(|previous| {
        previous.request_id != current.request_id
            && previous.revision_basis == current.revision_basis
            && previous.source_ref == current.source_ref
            && previous.material_commit != current.material_commit
    }) else {
        return value.into();
    };
    let message = format!(
        "{target} changed from {} to {}. Preparation for the new commit is complete. {instruction}",
        previous.material_commit, current.material_commit,
    );
    value["targetMaterialChanged"] = serde_json::json!({
        "destinationRef": current.source_ref,
        "previousMaterialCommit": previous.material_commit,
        "materialCommit": current.material_commit,
    });
    agents::ToolOutcome::success(message, value)
}

pub(super) fn prepare_revision_instructions(
    app: &tauri::AppHandle,
    session: &AgentSession,
    turn_id: &TurnId,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let invocation = agents::current_tool_invocation()
        .ok_or("Definition preparation requires its authenticated invocation")?;
    if invocation.session_id != session.id.as_str() {
        return Err("Definition preparation invocation Session mismatch".into());
    }
    let state = app.state::<RegistryState>();
    super::command_support::require_bound_tool_turn(
        &state,
        session,
        turn_id,
        "Definition revision preparation",
    )?;
    let change_id = session
        .change_id()
        .ok_or("Revision preparation requires a Change")?;
    let change = state
        .change
        .authority
        .read_owned(&session.project_id, |authority| {
            authority
                .change(&session.project_id, change_id)
                .map_err(ErrorInput::source)
        })?;
    let basis = DefinitionRevisionBasis::from_change(&change)
        .map_err(definition_validation::rejection_source)?;
    let source = registered_project_source(&state, &session.project_id)?;
    let schema = super::context_governance::revision_schema(&state, &source, &change)?;
    let (preparation, existing) = reserve_preparation(
        &state,
        session,
        turn_id,
        &source,
        &basis.destination_ref,
        Some(basis.clone()),
    )?;
    let description = &change.description;
    let mut value = inspect(
        &state,
        session,
        &source,
        change_id.as_str(),
        Some(change_id),
        &preparation,
        change
            .open_spec_change_name
            .as_deref()
            .ok_or("OpenSpec Change name is unavailable")?,
        description,
        &change.title,
        &invocation.invocation_id,
        schema.as_ref(),
    )?;
    value["frozenDefinition"] = serde_json::json!(change.frozen_definition);
    value["definitionDocuments"] = serde_json::json!(change.definition_documents);
    value["title"] = serde_json::json!(change.title);
    value["description"] = serde_json::json!(description);
    value["pendingDefinitionRevision"] = serde_json::json!(change.definition_revision);
    value["contextInstruction"] = serde_json::json!(format!(
        "Propose any nonempty combination of title, description and complete documents. Omitted fields retain the current effective values above. For changed documents read the prepared Current Specs through context tools; those entries come from the exact prepared commit. Do not use execution-checkout Current Specs or write replacement plan files yourself. Do not resend or generate unchanged documents. Only changed documents require OpenSpec validation. Core determines actual impact; title-only changes preserve Stage and definition basis without file projection. Any material save after preparation requires preparing again. Dedicated Human confirmation is required. When writing specs: {}",
        super::command_support::REQUIREMENT_GRANULARITY.trim_end()
    ));
    value["revisionInstruction"] = serde_json::json!(
        "The description field is the currently effective Description. An explicit revision description applies only through dedicated confirmation of this exact proposal; it is not saved beforehand. Omitted fields retain current effective values."
    );
    let outcome = preparation_outcome(
        value,
        &preparation,
        existing.as_ref(),
        &format!("Target branch {}", basis.destination_ref),
        "Read the newly prepared Current Specs if revising documents, and regenerate the proposed revision using the new preparation before submitting.",
    );
    state.sessions.with_session_owned(&session.id, |store| {
        let current = state
            .change
            .authority
            .write_owned(&session.project_id, |authority| {
                authority
                    .change(&session.project_id, change_id)
                    .map_err(ErrorInput::source)
            })?;
        basis
            .check_current(&current)
            .map_err(definition_validation::rejection_source)?;
        let mut next = store.clone();
        next.record_definition_revision_preparation(
            &session.id,
            turn_id,
            preparation,
            existing.as_ref(),
        )
        .map_err(ErrorInput::source)?;
        store.persist(next)?;
        Ok(())
    })?;
    Ok(outcome)
}

pub(super) fn prepared_spec_directory(
    state: &RegistryState,
    session: &AgentSession,
    preparation: &DefinitionPreparation,
) -> Result<
    Vec<(
        sdable_core::agent_context::MaterialSource,
        sdable_core::agent_context::DeferredMaterialVersion,
    )>,
    ErrorInput,
> {
    let source = registered_project_source(state, &session.project_id)?;
    state.git.execute_sync(|git| {
        super::definition_materials::committed_specs::directory(
            git,
            &source,
            &preparation.material_commit,
        )
    })
}

pub(super) fn read_prepared_spec(
    state: &RegistryState,
    session: &AgentSession,
    preparation: &DefinitionPreparation,
    key: &str,
) -> Result<String, ErrorInput> {
    let source = registered_project_source(state, &session.project_id)?;
    state.git.execute_sync(|git| {
        super::definition_materials::committed_specs::read_key(
            git,
            &source,
            &preparation.material_commit,
            key,
        )
    })
}

pub(super) fn context_preparation(
    state: &RegistryState,
    _session: &AgentSession,
    turn: &TurnId,
) -> Result<Option<DefinitionPreparation>, ErrorInput> {
    Ok(state
        .sessions
        .read_turn(turn)?
        .definition_preparation_binding(turn))
}
