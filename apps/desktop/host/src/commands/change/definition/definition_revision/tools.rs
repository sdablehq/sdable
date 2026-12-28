use super::*;
use sdable_core::openspec::OpenSpecSchema;

#[cfg(feature = "definition-command-test-support")]
thread_local! {
    static PLAN_PUBLICATION_CHECKPOINT: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const {
        std::cell::RefCell::new(None)
    };
}

#[cfg(feature = "definition-command-test-support")]
pub(crate) fn with_plan_publication_checkpoint<T>(
    checkpoint: impl FnOnce() + 'static,
    submit: impl FnOnce() -> T,
) -> T {
    let previous = PLAN_PUBLICATION_CHECKPOINT.replace(Some(Box::new(checkpoint)));
    let result = submit();
    PLAN_PUBLICATION_CHECKPOINT.set(previous);
    result
}

fn input_schema(workflow: DocumentsWorkflow) -> serde_json::Value {
    serde_json::json!({"type":"object", "additionalProperties":false, "required":["version","locale"],
    "anyOf":[{"required":["title"]},{"required":["description"]},{"required":["documents"]}],
    "properties": {
        "deferred":{"type":"boolean","description":"Present directly as a blocker while independent work continues."},
        "version":{"type":"integer","const":1}, "locale":{"type":"string","enum":["zh-CN","en-US"]},
        "title":{"type":"string","minLength":1}, "description":{"type":"string","minLength":1},
        "documents":definition_documents_schema(workflow)
    }})
}

fn revision_input(
    arguments: serde_json::Value,
    workflow: DocumentsWorkflow,
) -> Result<sdable_core::session::DefinitionRevisionInput, ErrorInput> {
    crate::commands::command_support::definition_input::validate_shape(
        &arguments,
        &input_schema(workflow),
        "",
    )?;
    let input: sdable_core::session::DefinitionRevisionInput = serde_json::from_value(arguments)
        .map_err(|error| {
            definition_validation::rejection(format!("Invalid Definition revision: {error}"))
        })?;
    if let Some(documents) = &input.documents {
        crate::commands::command_support::definition_input::validate_document_paths(
            documents,
            "documents",
        )?;
    }
    input
        .validate()
        .map_err(definition_validation::rejection_source)?;
    Ok(input)
}

pub(crate) fn append_tool(
    app: &tauri::AppHandle,
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    tools: &mut Vec<agents::DynamicTool>,
) -> Result<(), ErrorInput> {
    let id = session.change_id().ok_or("Session has no Change")?;
    let record = current(state, &session.project_id, id)?;
    let source = workspace_resolution::registered_project_source(state, &session.project_id)?;
    let schema = super::super::context_governance::revision_schema(state, &source, &record)?;
    let workflow = match &schema {
        Some(schema) => DocumentsWorkflow::from_contract(schema.materials()),
        None if record
            .definition_documents
            .as_ref()
            .is_some_and(|docs| docs.uses_files()) =>
        {
            DocumentsWorkflow::External
        }
        None => DocumentsWorkflow::Official,
    };
    let app = app.clone();
    let session = session.clone();
    let turn = turn.clone();
    let documents = match workflow {
        DocumentsWorkflow::Sdable => {
            "complete documents (proposal, design, specs and tasks, plus optional Context declarations for this Change's fixed Sdable workflow)"
        }
        DocumentsWorkflow::External => {
            "complete documents.files for this Change's fixed external workflow, each with its declared Change-relative path and full source text (proposal, design, tasks, Specs and Context declarations are not accepted in this shape)"
        }
        DocumentsWorkflow::Official => {
            "complete documents (proposal, design, specs and tasks; this Change's fixed workflow does not accept Context declarations)"
        }
    };
    let mut published_schema = input_schema(workflow);
    if let Some(schema) = schema.as_ref() {
        published_schema["properties"]["documents"] =
            super::super::command_support::definition_documents_schema_for_contract(
                schema.materials(),
            );
    }
    tools.push(agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(true), None, Some(false)),
        name: agents::SdableTool::ProposeDefinitionRevision.into(),
        description: format!("Propose a revision to this Draft, Running or Ready Change after calling sdable_get_openspec_definition_instructions. Supply at least one of title, description or {documents}; supplied title and description must be nonempty, and null is invalid. Omitted fields retain the current effective values. Read prepared Current Specs for documents; do not resend unchanged documents. The Change keeps its original workflow even when the Project default changed; validation uses that fixed identity, not the current Project selection. Title-only changes preserve Stage and definition basis. Actual description or document changes keep Draft or Running, and return Ready to Running. Host binds the prepared basis; any material change after preparation requires preparing again. Submission registers a proposal, not Human confirmation; stop writing and await dedicated confirmation."),
        input_schema: published_schema,
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| submit(&app, &session, &turn, arguments, workflow, schema.as_ref())),
    });
    Ok(())
}

fn submit(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    mut arguments: serde_json::Value,
    workflow: DocumentsWorkflow,
    schema: Option<&OpenSpecSchema>,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    let submission_fingerprint = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&arguments).map_err(ErrorInput::from)?)
    );
    let invocation = agents::current_tool_invocation()
        .ok_or("Definition proposal requires its authenticated tool invocation")?;
    if invocation.session_id != session.id.as_str() {
        return Err("Definition proposal caller differs from tool invocation".into());
    }
    let interaction_id = format!(
        "interaction:{}:{}",
        session.id.as_str(),
        invocation.invocation_id
    );
    let change_id = session.change_id().ok_or("Session has no Change")?;
    let database =
        super::super::definition_instructions::project_database_path(&state, &session.project_id)?;
    let plans =
        sdable_core::session::DefinitionPlanRepository::open(&database, &session.project_id)
            .map_err(ErrorInput::source)?;
    if let Some(saved) = plans
        .replay_revision_submission(invocation.invocation_id.as_str(), &submission_fingerprint)
        .map_err(ErrorInput::source)?
    {
        return Ok(registration_receipt(&saved, &interaction_id));
    }
    let historical = CommandId::from(format!(
        "definition-proposal:{}:{}",
        session.id.as_str(),
        invocation.invocation_id
    ));
    if state
        .change
        .authority
        .read_owned(&session.project_id, |authority| {
            Ok(authority
                .definition_revision_result(&session.project_id, change_id, &historical)?
                .is_some())
        })?
    {
        let prior = state
            .sessions
            .read_session(&session.id)?
            .interaction(&interaction_id)
            .ok_or_else(|| {
                definition_validation::rejection(
                    "The historical request fingerprint is unavailable",
                )
            })?;
        let payload: agent_runtime::capabilities::InteractionPayload =
            serde_json::from_value(prior.payload).map_err(ErrorInput::from)?;
        let agent_runtime::capabilities::InteractionPayload::DefinitionRevision(reference) =
            payload
        else {
            return Err("Tool invocation already belongs to another interaction".into());
        };
        if reference.submission_fingerprint != submission_fingerprint {
            return Err(definition_validation::rejection(
                "Definition proposal invocation payload changed",
            ));
        }
        return Ok(
            serde_json::json!({"status":"awaitingHumanConfirmation","interactionId":interaction_id,"proposalRevision":reference.proposal_revision,"planId":reference.plan_id,"versionId":reference.version_id}),
        );
    }
    let deferred = arguments
        .as_object_mut()
        .and_then(|object| object.remove("deferred"))
        .map(|value| {
            value.as_bool().ok_or_else(|| {
                definition_validation::rejection_at("deferred", "deferred must be boolean")
            })
        })
        .transpose()?
        .unwrap_or(false);
    super::super::command_support::require_bound_tool_turn(
        &state,
        session,
        turn,
        "Definition revision",
    )?;
    let change = current(&state, &session.project_id, change_id)?;
    let source = workspace_resolution::registered_project_source(&state, &session.project_id)?;
    let observed = super::super::context_governance::revision_schema(&state, &source, &change)?;
    if observed.as_ref() != schema {
        return Err(definition_validation::rejection(
            "The Change workflow changed after the tool was published; prepare again in a new Turn",
        ));
    }
    let input = revision_input(arguments, workflow)?;
    let locale = input.locale.clone();
    let preparation = {
        let sessions = state.sessions.read_session(&session.id)?;
        let preparation = sessions
            .definition_preparation_binding(turn)
            .ok_or_else(|| {
                definition_validation::rejection(
                    "Prepare Definition revision instructions in this Turn before submitting",
                )
            })?;
        sessions
            .ensure_definition_revision_preparation(&session.id, turn, &preparation)
            .map_err(definition_validation::rejection_source)?;
        preparation
    };
    let basis = preparation.revision_basis.as_ref().ok_or_else(|| {
        definition_validation::rejection(
            "Definition preparation has no revision basis; prepare again",
        )
    })?;
    basis
        .check_current(&change)
        .map_err(definition_validation::rejection_source)?;
    if input.title.is_some() {
        basis
            .check_title(&change)
            .map_err(definition_validation::rejection_source)?;
    }
    let proposal = definition_validation::revision_proposal(&preparation, input)?;
    let mut proposal = if proposal.impact(&change).documents_changed {
        let material_context = super::super::definition_materials::temporary::MaterialContext {
            on_started: None,
            project_id: &session.project_id,
            change_id: Some(&change.id),
            database_path: &database,
            owner: change.id.as_str(),
            request_id: &invocation.invocation_id,
        };
        let workspace = if change.workspace.state == sdable_core::authority::WorkspaceState::Active
        {
            Some(state.git.execute_sync(|git| {
                workspace_resolution::verified_definition_projection_workspace(
                    git, &source, &change,
                )
            })?)
        } else {
            None
        };
        state.git.execute_sync(|git| {
            definition_validation::validate_revision(
                git,
                &state.resource_dir,
                selected_node_command(&state)?.as_deref(),
                &source,
                workspace.as_ref().map(|workspace| workspace.path.as_path()),
                &change,
                &material_context,
                &locale,
                proposal,
                crate::commands::context_governance::creation_pin(
                    git,
                    &source,
                    &state.change,
                    &session.project_id,
                    Some(&change.id),
                )?
                .as_deref(),
                schema,
            )
        })?
    } else {
        proposal
    };
    proposal.capture_review_for(&change);
    let source_ref = preparation
        .source_ref
        .clone()
        .ok_or("Definition preparation has no prepared source ref")?;
    let content = sdable_core::session::RevisionPlanContent {
        intent: sdable_core::session::RevisionIntent::Revision,
        change_id: change_id.clone(),
        locale: locale.clone(),
        proposal,
    };
    state.sessions.with_session_owned(&session.id, |sessions| {
        sessions
            .ensure_definition_revision_preparation(&session.id, turn, &preparation)
            .map_err(definition_validation::rejection_source)
    })?;
    #[cfg(feature = "definition-command-test-support")]
    if let Some(checkpoint) = PLAN_PUBLICATION_CHECKPOINT.take() {
        checkpoint();
    }
    let cancellation = agents::current_tool_request();
    let version = state
        .change
        .authority
        .write_owned(&session.project_id, |repository| {
            let current = repository.change(&session.project_id, change_id)?;
            basis
                .check_current(&current)
                .map_err(definition_validation::rejection_source)?;
            if content.proposal.title.is_some() {
                basis
                    .check_title(&current)
                    .map_err(definition_validation::rejection_source)?;
            }
            plans
                .publish_revision_submission(
                    sdable_core::session::RevisionPlanSubmission {
                        request_id: invocation.invocation_id.as_str(),
                        request_digest: &submission_fingerprint,
                        content: &content,
                        material_commit: &preparation.material_commit,
                        source_ref: &source_ref,
                        source_session: Some(session.id.as_str()),
                        source_turn: Some(turn),
                    },
                    || {
                        cancellation
                            .as_ref()
                            .map_or(Ok(()), |request| request.check())
                    },
                    |_, _| {},
                )
                .map_err(ErrorInput::source)
        })?;
    let display = || -> Result<(), ErrorInput> {
        let reference = agent_runtime::capabilities::DefinitionRevisionArgs {
            proposal_revision: u64::try_from(version.sequence)
                .map_err(|_| "Definition proposal sequence is out of range")?,
            proposal_fingerprint: version.fingerprint.clone(),
            submission_fingerprint: submission_fingerprint.clone(),
            plan_id: Some(version.plan_id.clone()),
            version_id: Some(version.version_id.clone()),
        };
        state.sessions.submit_durable_interaction(
            session.id.as_str(),
            turn.as_str(),
            agent_runtime::capabilities::InteractionPayload::DefinitionRevision(reference),
            deferred,
            Some(&interaction_id),
        )?;
        let decided = plans
            .revision_plan_decision(&version.version_id)
            .map_err(ErrorInput::source)?
            .map(|(action, _)| action);
        if let Some(action) = decided {
            interaction::settle_proposal_interaction(
                &state.sessions,
                &session.project_id,
                change_id,
                u64::try_from(version.sequence).unwrap_or(u64::MAX),
                &version.fingerprint,
                &action,
            )?;
        }
        Ok(())
    };
    if let Err(error) = display() {
        report_display_failure(&state, error);
    }
    emit_change_projection_invalidation(&state, &session.project_id);
    if let Some(change) = session.change_id() {
        state.publish_change_summaries(&session.project_id, std::slice::from_ref(change));
    }
    crate::control_plane::session_realtime::publish_definition_material(
        &state,
        session,
        crate::control_plane::session_realtime::DefinitionMaterialCause::RevisionRegistration,
        Some(interaction_id.clone()),
    );
    Ok(registration_receipt(&version, &interaction_id))
}

fn registration_receipt(
    version: &sdable_core::session::RevisionPlanVersion,
    interaction_id: &str,
) -> serde_json::Value {
    serde_json::json!({"status":"awaitingHumanConfirmation","interactionId":interaction_id,
        "planId":version.plan_id,"versionId":version.version_id,
        "proposalRevision":version.sequence,"fingerprint":version.fingerprint,
        "instruction":"The exact proposal is awaiting dedicated Human confirmation. Registration does not apply it or authorize writing replacement plan files."})
}

pub(crate) fn attach_notices(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    tools: &mut [agents::DynamicTool],
) {
    let Some(change_id) = session.change_id() else {
        return;
    };
    for tool in tools {
        let handler = tool.handler.clone();
        let app = app.clone();
        let project = session.project_id.clone();
        let change = change_id.clone();
        tool.handler = Arc::new(move |arguments| {
            let result = handler(arguments);
            let state = app.state::<RegistryState>();
            let pending = match current(&state, &project, &change) {
                Ok(mut current) => {
                    if let Err(handling) = enrich_pending_revision(&state, &project, &mut current) {
                        if result.as_ref().is_ok_and(|outcome| !outcome.is_error) {
                            report_display_failure(&state, handling);
                            return result;
                        }
                        return notice_read_failure(result, handling);
                    }
                    current
                        .definition_revision
                        .filter(|revision| !revision.approved)
                }
                Err(handling) => {
                    if result.as_ref().is_ok_and(|outcome| !outcome.is_error) {
                        report_display_failure(&state, handling);
                        return result;
                    }
                    return notice_read_failure(result, handling);
                }
            };
            match (result, pending) {
                (Ok(mut result), Some(pending)) => {
                    let notice = serde_json::json!({"revision":pending.revision,"proposalPending":pending.proposal.is_some(),"approved":false,"instruction":"A Definition revision is pending. This is not permission to overwrite the frozen Definition. Read current context and use the dedicated proposal/confirmation boundary. Pending confirmation does not block Ready on the current confirmed Definition."});
                    if let Some(object) = result
                        .data
                        .as_mut()
                        .and_then(serde_json::Value::as_object_mut)
                    {
                        object.insert("pendingDefinitionRevision".into(), notice);
                    } else {
                        result.data = Some(
                            serde_json::json!({"result":result.data,"pendingDefinitionRevision":notice}),
                        );
                    }
                    Ok(result)
                }
                (Err(error), Some(pending)) => {
                    let detail = format!(
                        "{}\nDefinition revision {} is pending Human confirmation. Read current context before continuing; pending confirmation does not block Ready on the current confirmed Definition.",
                        error.as_error(),
                        pending.revision,
                    );
                    Err(error.context(detail))
                }
                (result, None) => result,
            }
        });
    }
}

fn notice_read_failure(
    result: Result<agents::ToolOutcome, ErrorInput>,
    handling: ErrorInput,
) -> Result<agents::ToolOutcome, ErrorInput> {
    match result {
        Ok(completed) => {
            let mut error = crate::response::transport_error(
                sdable_core::error::ErrorScope::named("agentToolFailed"),
                handling,
            );
            error.context["completedToolOutcome"] = serde_json::json!(completed);
            Err(error.into())
        }
        Err(primary) => Err(ErrorInput::combined(
            "Tool failed and Definition notice could not be read",
            vec![primary, handling],
        )),
    }
}

#[cfg(test)]
mod tests;
