use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use tauri::Manager;

fn require_direct_message_entry(
    session: &sdable_core::session::AgentSession,
    source: Option<sdable_core::session::SessionMessageSource>,
) -> Result<(), ErrorInput> {
    use sdable_core::session::{AgentTrigger, SessionMessageSource};
    if session.trigger != Some(AgentTrigger::EvidenceReview)
        && matches!(source, None | Some(SessionMessageSource::Composer))
    {
        return Err(ErrorScope::named("send_agent_message")
            .message("Ordinary messages must use enqueue_session_message")
            .into());
    }
    Ok(())
}

fn first_message_receipt(
    sessions: &agent_runtime::SessionController,
    session: sdable_core::session::AgentSession,
) -> Result<serde_json::Value, ErrorInput> {
    let event_count = sessions.history_message_count(session.id.as_str())?;
    Ok(serde_json::json!({"session": session, "eventCount": event_count}))
}

fn require_exact_review_material_basis(
    requested_basis: &str,
    actual_basis: String,
) -> Result<String, ErrorInput> {
    crate::git::GitMaterialError::check_material_basis(
        requested_basis,
        &actual_basis,
        "Review material changed before Candidate or Ready formation",
    )
    .map_err(ErrorInput::source)?;
    Ok(actual_basis)
}

mod verification;
pub(super) use verification::{verify_candidate_blocking, verify_candidate_result};

pub(super) fn seal_candidate_result(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    attempt_id: String,
    candidate_basis: String,
    review_session_id: sdable_core::session::SessionId,
    request: &sdable_core::action::ready_request::ReadyRequest,
    command_id: String,
    handoff: &crate::git::GitHandoffBasis,
) -> Result<sdable_core::candidate::CandidateRecord, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let source_path = registered_project_source(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
    let runtime = load_bound_running_runtime(&state, &project_id, &change_id)?;
    require_change_capability("Seal Candidate", runtime.capabilities.request_ready)?;
    let change = runtime.change;
    let attempt = runtime
        .attempt
        .filter(|attempt| {
            attempt.id == attempt_id && attempt.state == sdable_core::authority::AttemptState::Bound
        })
        .ok_or_else(|| "attempt is not bound to this Change")?;
    if attempt.workspace_id.as_ref() != change.workspace.id.as_ref() {
        return Err("attempt is not bound to the Change Workspace".into());
    }
    let worktree_path = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source_path, &change))?
        .path;
    let requirement_keys = change.requirement_keys;
    let actual_basis = attempt_verification_basis(
        &state,
        &project_id,
        &attempt_id,
        state.git.execute_sync(|git| {
            git.material_fingerprint(&worktree_path)
                .map_err(ErrorInput::source)
        })?,
    )?;
    let material_fingerprint = require_exact_review_material_basis(&candidate_basis, actual_basis)?;
    let current = load_bound_running_runtime(&state, &project_id, &change_id)?;
    let current_request = state
        .change
        .action_receipts(&project_id, &request.execution_id)?
        .submission_by_id(&request.request_id)
        .ok_or("Original Ready request is unavailable")?;
    let destination_ref = current
        .change
        .frozen_definition
        .as_ref()
        .map(|definition| definition.destination_ref.clone())
        .ok_or("Running Change has no frozen Definition")?;
    let current_head = state.git.execute_sync(|git| {
        git.resolve_ref_or_unborn(&source_path, &destination_ref)
            .map_err(ErrorInput::source)
    })?;
    let facts = crate::git::HandoffFacts {
        command_id: Some(format!(
            "{}:seal:{}",
            current_request.execution_id.as_str(),
            current_request.request_id
        )),
        session_id: current_request.requester_session_id.clone(),
        turn_id: current_request.requester_turn_id.clone(),
        attempt_id: current.attempt.as_ref().map(|attempt| attempt.id.clone()),
        expected_head: Some(current_head),
        revision: Some(current.change.revision),
        workspace: Some(worktree_path.clone()),
        definition_revision: current
            .change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.revision),
        definition_fingerprint: current
            .change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.semantic_fingerprint.clone()),
    };
    handoff.verify(&facts).map_err(ErrorInput::source)?;
    let node_basis = if requirement_keys.is_empty() {
        String::new()
    } else {
        node_execution_basis_blocking(&state)?.digest
    };
    let mut review_input =
        state
            .change
            .request_review_input(&project_id, &change_id, &material_fingerprint)?;
    review_input.commit_message = request.commit_message.clone();
    state.change.seal_candidate(
        &project_id,
        &change_id,
        &attempt_id,
        candidate_basis,
        requirement_keys,
        &review_session_id,
        &review_input,
        request,
        material_fingerprint,
        &node_basis,
        command_id,
    )
}

pub(super) fn form_ready_result(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    attempt_id: String,
    candidate_basis: String,
    expected_revision: u64,
    candidate_id: sdable_core::candidate::CandidateId,
    request_id: String,
    command_id: String,
) -> Result<serde_json::Value, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let source_path = registered_project_source(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
    let runtime = load_bound_running_runtime(&state, &project_id, &change_id)?;
    require_change_capability("Form Ready", runtime.capabilities.request_ready)?;
    let change = runtime.change;
    let attempt = runtime
        .attempt
        .filter(|attempt| {
            attempt.id == attempt_id && attempt.state == sdable_core::authority::AttemptState::Bound
        })
        .ok_or_else(|| "attempt is not bound to this Change")?;
    if attempt.workspace_id.as_ref() != change.workspace.id.as_ref() {
        return Err("attempt is not bound to the Change Workspace".into());
    }
    let worktree_path = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source_path, &change))?
        .path;
    let actual_basis = attempt_verification_basis(
        &state,
        &project_id,
        &attempt_id,
        state.git.execute_sync(|git| {
            git.material_fingerprint(&worktree_path)
                .map_err(ErrorInput::source)
        })?,
    )?;
    let material_fingerprint = require_exact_review_material_basis(&candidate_basis, actual_basis)?;
    let candidates = state
        .change
        .candidates_for_change(&project_id, &change_id)?;
    let selected = candidates
        .candidate(&candidate_id)
        .ok_or("Selected Candidate is unavailable")?;
    if !selected.sealed
        || selected.project_id != project_id
        || selected.change_id != change_id
        || selected.attempt_id != attempt_id
        || selected.candidate_basis != material_fingerprint
        || selected.material_fingerprint != material_fingerprint
    {
        return Err("Selected Candidate does not match the current reviewed material".into());
    }
    drop(candidates);
    let mut current_input =
        state
            .change
            .request_review_input(&project_id, &change_id, &material_fingerprint)?;
    let request = state
        .change
        .authority
        .read_owned(&project_id, |repo| {
            Ok(repo.ready_request_for_change(&project_id, &change_id, &request_id)?)
        })?
        .ok_or("Ready request is unavailable")?;
    current_input.commit_message = request.commit_message.clone();
    let (execution, result) = state
        .change
        .authority
        .write_owned(&project_id, |authority| {
            authority.form_ready(
                &project_id,
                &change_id,
                sdable_core::authority::CommandId::from(command_id),
                expected_revision,
                attempt_id,
                candidate_basis,
                &candidate_id,
                &request_id,
                &current_input,
            )?;
            let request = authority
                .ready_request_for_change(&project_id, &change_id, &request_id)?
                .ok_or("Committed Ready request is unavailable")?;
            let execution = authority
                .action_receipts(&project_id, &request.execution_id)?
                .execution(&request.execution_id)
                .ok_or("Committed ImplementChange execution is unavailable")?
                .clone();
            let result = request
                .result
                .clone()
                .ok_or("Committed Ready request result is unavailable")?;
            Ok::<_, ErrorInput>((execution, result))
        })?;
    let _ = state
        .app_handle
        .emit("sdable-action-execution-progress", execution);
    if let Some(round_id) = request.round_id.as_ref() {
        super::work_round::publish_round_change(
            &state,
            &project_id,
            &change_id,
            std::slice::from_ref(round_id),
            None,
        );
    }
    emit_change_resource_projection_invalidation(&state, &project_id, &change_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    Ok(result)
}

#[tauri::command(async, root = "crate")]
pub async fn list_agent_sessions(
    app: tauri::AppHandle,
    project_id: String,
    session_id: Option<String>,
) -> Result<Vec<sdable_core::session::AgentSession>, crate::response::CommandError> {
    crate::command_error_scope!("list_agent_sessions", async {
        crate::control_plane::blocking::run("list_agent_sessions", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            use sdable_core::session::SessionReadScope;
            let scope = session_id.map_or(SessionReadScope::Index, |id| {
                SessionReadScope::Identity(id.into())
            });
            let sessions = state.sessions.read_scope(&project_id, &scope)?;
            Ok::<_, ErrorInput>(sessions.sessions_for_project(&project_id))
        })
        .await
    })
}

#[derive(serde::Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActionExecutionScope {
    Action { action_id: String },
    Session { session_id: String },
    Command { command_id: String },
}

#[tauri::command(async, root = "crate")]
pub async fn list_action_executions(
    app: tauri::AppHandle,
    project_id: String,
    scope: ActionExecutionScope,
) -> Result<Vec<sdable_core::action::ActionExecution>, crate::response::CommandError> {
    crate::command_error_scope!("list_action_executions", async {
        crate::control_plane::blocking::run("list_action_executions", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let mut executions = match scope {
                ActionExecutionScope::Action { action_id } => state
                    .change
                    .action_snapshot(&project_id, &ActionReadScope::Execution(action_id.into()))?
                    .executions_for_project(&project_id),
                ActionExecutionScope::Session { session_id } => state
                    .change
                    .action_snapshot(&project_id, &ActionReadScope::Session(session_id.into()))?
                    .executions_for_project(&project_id),
                ActionExecutionScope::Command { command_id } => {
                    state
                        .change
                        .authority
                        .read_owned(&project_id, |repository| {
                            repository
                                .actions_for_command(&project_id, &command_id)
                                .map_err(ErrorInput::from)
                        })?
                }
            };
            for action in &mut executions {
                control_plane::project_domain_action(&state, action)?;
            }
            Ok::<_, ErrorInput>(executions)
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn send_agent_message(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Option<Vec<usize>>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    message_title: Option<String>,

    definition_target: Option<agent_runtime::DefinitionTarget>,
    message_human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<crate::response::AppResponse, crate::response::CommandError> {
    crate::command_error_scope!("send_agent_message", async {
        if message_human_input
            .as_ref()
            .is_some_and(|input| input.task_bytes.is_none())
        {
            return Err(ErrorInput::message(
                "A submitted Human direction must be part of the request body",
            )
            .into());
        }
        let session = ensure_registered_session(
            &state,
            &sdable_core::session::SessionId::from(session_id.clone()),
        )?;
        require_direct_message_entry(&session, message_source)?;
        // Keep the full turn future out of Tauri's nested command futures.
        let result = Box::pin(send_agent_message_inner(
            app,
            state,
            session_id,
            model,
            reasoning_effort,
            service_tier,
            content,
            images,
            image_offsets.unwrap_or_default(),
            output_locale,
            permission_mode,
            turn_id,
            None,
            None,
            message_source,
            sdable_core::session::SessionEventKind::UserMessage,
            message_title,
            definition_target,
            message_human_input,
        ))
        .await;
        Ok(crate::response::AppResponse::from_scoped_result(
            sdable_core::error::ErrorScope::named("send_agent_message"),
            output_locale,
            result,
        ))
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn start_and_send_agent_message_inner(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    project_id: String,
    session_space: sdable_core::session::SessionSpace,
    subject: Option<sdable_core::session::SessionSubject>,
    context_change_ids: Option<Vec<String>>,
    trigger: sdable_core::session::AgentTrigger,
    adapter: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Vec<usize>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    message_title: Option<String>,
    message_human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<AgentTurnResult, agent_turn_submission::SubmissionFailure> {
    super::agent_intents::require_human_trigger(trigger)?;
    let turn_model = model.clone();
    let turn_reasoning_effort = reasoning_effort.clone();
    let turn_service_tier = service_tier.clone();
    let ensured = ensure_intent_agent_session(
        state.clone(),
        project_id,
        session_space,
        subject,
        context_change_ids,
        trigger,
        adapter,
        model,
        reasoning_effort,
        service_tier,
        format!("{turn_id}:open"),
    )
    .await?;
    let session = ensured.session;
    let session_created = ensured.created;
    let input_model = turn_model
        .or_else(|| session.model.clone())
        .unwrap_or_default();
    let input_reasoning_effort = turn_reasoning_effort.or_else(|| session.reasoning_effort.clone());
    let input_service_tier = turn_service_tier.or_else(|| session.service_tier.clone());
    match send_agent_message_inner(
        app,
        state.clone(),
        session.id.as_str().to_string(),
        input_model,
        input_reasoning_effort,
        input_service_tier,
        content,
        images,
        image_offsets,
        output_locale,
        permission_mode,
        turn_id.clone(),
        None,
        Some(turn_id.clone()),
        message_source,
        sdable_core::session::SessionEventKind::UserMessage,
        message_title,
        None,
        message_human_input,
    )
    .await
    {
        Ok(result) => Ok(result),
        Err(mut error) => {
            let read_app = state.app_handle.clone();
            let project = session.project_id.clone();
            let session_id = session.id.clone();
            let established = control_plane::blocking::run(
                "Agent first-message establishment observation",
                move || {
                    read_app
                        .state::<RegistryState>()
                        .sessions
                        .read(&project)
                        .map(|store| {
                            store.anchors_for_session(&session_id).iter().any(|anchor| {
                                matches!(
                                    anchor.kind,
                                    sdable_core::session::SessionAnchorKind::UserMessage
                                        | sdable_core::session::SessionAnchorKind::HumanCommand
                                )
                            })
                        })
                },
            )
            .await
            .map_err(|_| {
                error.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed")
                        .message("session store lock poisoned"),
                );
                agent_turn_submission::SubmissionFailure(error.0.clone())
            })?;
            if established {
                return Err(error);
            }
            if !session_created {
                return Err(error);
            }
            let rollback_app = state.app_handle.clone();
            let rollback_project = session.project_id.clone();
            let rollback_session = session.id.clone();
            let rollback_turn = turn_id.clone();
            let rollback =
                control_plane::blocking::run("Agent first-message rollback", move || {
                    let state = rollback_app.state::<RegistryState>();
                    state.sessions.with_scope_owned(
                        &rollback_project,
                        &sdable_core::session::SessionReadScope::Project,
                        |sessions| {
                            let mut next = sessions.clone();
                            let current = next
                                .session(&rollback_session)
                                .ok_or_else(|| "new Agent session disappeared before rollback")?;
                            next.delete_session(
                                &rollback_session,
                                format!("{rollback_turn}:rollback"),
                                current.revision,
                            )
                            .map_err(ErrorInput::source)?;
                            sessions.persist(next)
                        },
                    )?;
                    state.sessions.drop_session(rollback_session.as_str());
                    Ok::<(), ErrorInput>(())
                })
                .await;
            if let Err(handling) = rollback {
                error.0.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
            }
            Err(error)
        }
    }
}

#[tauri::command(root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn start_and_send_agent_message(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    project_id: String,
    placement: Option<sdable_core::session::SessionPlacement>,
    structured: Option<sdable_core::session::StructuredInput>,
    session_space: sdable_core::session::SessionSpace,
    subject: Option<sdable_core::session::SessionSubject>,
    context_change_ids: Option<Vec<String>>,
    trigger: sdable_core::session::AgentTrigger,
    adapter: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Option<Vec<usize>>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    message_title: Option<String>,
    message_human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<crate::response::AppResponse, crate::response::CommandError> {
    Box::pin(async move {
        crate::command_error_scope!("start_and_send_agent_message", async {
            let _first_message = state.sessions.begin_first_message(
                ProjectId::from(project_id.clone()),
                super::agent_turn_submission::canonical_turn_id(turn_id.clone())?,
            );
            if structured.is_some() && message_source.is_some_and(|source| source != sdable_core::session::SessionMessageSource::Composer) {
                return Err(ErrorInput::message("Structured inputs require a user message").into());
            }
            if message_human_input.as_ref().is_some_and(|input| input.task_bytes.is_none()) {
                return Err(ErrorInput::message("A submitted Human direction must be part of the request body").into());
            }
            if message_source.is_none()
                || message_source == Some(sdable_core::session::SessionMessageSource::Composer)
            {
                let result = async {
                    if message_human_input.is_some() {
                        return Err(ErrorInput::message("Human input metadata requires an Sdable preset"));
                    }
                    super::agent_intents::require_human_trigger(trigger)?;
                    let turn = super::agent_turn_submission::canonical_turn_id(turn_id.clone())?;
                    let locale = serde_json::to_value(output_locale)
                        .map_err(ErrorInput::from)?
                        .as_str()
                        .ok_or("Invalid output locale")?
                        .to_owned();
                    let permission = serde_json::to_value(permission_mode)
                        .map_err(ErrorInput::from)?
                        .as_str()
                        .ok_or("Invalid permission mode")?
                        .to_owned();
                    let enqueue_started = std::time::Instant::now();
                    let ensured = super::intent_agent_session::ensure_session_with_first_message(
                        state.clone(),
                        project_id,
                        session_space,
                        subject,
                        context_change_ids,
                        trigger,
                        adapter,
                        model,
                        reasoning_effort,
                        service_tier,
                        format!("{turn_id}:open"),
                        super::intent_agent_session::FirstQueuedMessage {
                            placement: placement.clone(),
                            structured,
                            turn_id: turn,
                            content,
                            images,
                            image_offsets: image_offsets.clone().unwrap_or_default(),
                            output_locale: locale,
                            permission_mode: permission,
                        },
                    )
                    .await?;
                    if ensured.created {
                        if let Some(placement) = placement {
                            super::exploration::publish_placement(&app, &ensured.session, placement);
                        }
                        crate::runtime_log::agent_timing::phase(
                            "enqueued",
                            ensured.session.id.as_str(),
                            Some(&turn_id),
                            serde_json::json!({"admissionMs": enqueue_started.elapsed().as_millis() as u64}),
                        );
                    }
                    super::session_message_queue::schedule_notification(
                        &app,
                        ensured.session.id.clone(),
                    );
                    super::session_message_queue::kick(app, ensured.session.id.clone());
                    first_message_receipt(&state.sessions, ensured.session)
                }
                .await;
                return Ok(crate::response::AppResponse::from_scoped_result(
                    sdable_core::error::ErrorScope::named("start_and_send_agent_message"),
                    output_locale,
                    result,
                ));
            }
            if placement.is_some() {
                return Err(ErrorInput::message("Session placement requires a queued first message").into());
            }
            let result = start_and_send_agent_message_inner(
                app,
                state,
                project_id,
                session_space,
                subject,
                context_change_ids,
                trigger,
                adapter,
                model,
                reasoning_effort,
                service_tier,
                content,
                images,
                image_offsets.unwrap_or_default(),
                output_locale,
                permission_mode,
                turn_id,
                message_source,
                message_title,
                message_human_input,
            )
            .await;
            Ok(crate::response::AppResponse::from_scoped_result(
                sdable_core::error::ErrorScope::named("start_and_send_agent_message"),
                output_locale,
                result,
            ))
        })
    })
    .await
}

#[tauri::command(root = "crate")]
pub async fn edit_interrupted_agent_message(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    event_id: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
) -> Result<crate::response::AppResponse, crate::response::CommandError> {
    crate::command_error_scope!("edit_interrupted_agent_message", async {
        let result = Box::pin(send_agent_message_inner(
            app,
            state,
            session_id,
            model,
            reasoning_effort,
            service_tier,
            content,
            Vec::new(),
            Vec::new(),
            output_locale,
            permission_mode,
            turn_id,
            Some(event_id),
            None,
            None,
            sdable_core::session::SessionEventKind::UserMessage,
            None,
            None,
            None,
        ))
        .await;
        Ok(crate::response::AppResponse::from_scoped_result(
            sdable_core::error::ErrorScope::named("edit_interrupted_agent_message"),
            output_locale,
            result,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_entry_rejects_ordinary_input_and_preserves_dedicated_consumers() {
        use sdable_core::session::{
            AgentTrigger, SessionMessageSource, SessionSpace, SessionStore,
        };
        let mut store = SessionStore::default();
        let mut session = store
            .open_global_session(
                &ProjectId::from("direct-entry".to_owned()),
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        assert!(require_direct_message_entry(&session, None).is_err());
        assert!(
            require_direct_message_entry(&session, Some(SessionMessageSource::Composer)).is_err()
        );
        assert!(require_direct_message_entry(&session, Some(SessionMessageSource::Sdable)).is_ok());
        session.trigger = Some(AgentTrigger::EvidenceReview);
        assert!(
            require_direct_message_entry(&session, Some(SessionMessageSource::Composer)).is_ok()
        );
    }

    #[test]
    fn first_message_receipt_retry_reads_current_session_history_count() {
        use sdable_core::session::{SessionEvent, SessionEventKind, SessionSpace, SessionStore};
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &ProjectId::from("receipt-project".to_owned()),
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        let controller = agent_runtime::SessionController::new();
        let event = |id: &str| SessionEvent {
            image_offsets: Vec::new(),
            provider_duration_ms: None,
            images: vec![],
            source: None,
            event_id: id.into(),
            sequence: 0,
            kind: SessionEventKind::UserMessage,
            content: id.into(),
            parts: vec![],
            provider_turn_id: None,
            provider_turns: Vec::new(),
            interrupted: false,
            replaces_event_id: None,
        };
        controller
            .append_history_input(session.id.as_str(), event("first"))
            .unwrap();
        let first = first_message_receipt(&controller, session.clone()).unwrap();
        assert_eq!(first["eventCount"], 1);
        controller
            .append_history_input(session.id.as_str(), event("later"))
            .unwrap();
        let replay = first_message_receipt(&controller, session.clone()).unwrap();
        assert_eq!(replay["eventCount"], 2);
        assert_eq!(replay["session"]["id"], first["session"]["id"]);
    }

    #[test]
    fn action_execution_scope_requires_an_explicit_identity() {
        let action: ActionExecutionScope = serde_json::from_value(serde_json::json!({
            "kind": "action", "actionId": "action:one"
        }))
        .unwrap();
        assert!(
            matches!(action, ActionExecutionScope::Action { action_id } if action_id == "action:one")
        );
        let session: ActionExecutionScope = serde_json::from_value(serde_json::json!({
            "kind": "session", "sessionId": "session:one"
        }))
        .unwrap();
        assert!(
            matches!(session, ActionExecutionScope::Session { session_id } if session_id == "session:one")
        );
        let command: ActionExecutionScope = serde_json::from_value(serde_json::json!({
            "kind": "command", "commandId": "command:one"
        }))
        .unwrap();
        assert!(
            matches!(command, ActionExecutionScope::Command { command_id } if command_id == "command:one")
        );
        assert!(
            serde_json::from_value::<ActionExecutionScope>(serde_json::json!({"kind":"command"}))
                .is_err()
        );
        assert!(serde_json::from_value::<ActionExecutionScope>(serde_json::json!({})).is_err());
        assert!(
            serde_json::from_value::<ActionExecutionScope>(serde_json::json!({"kind":"project"}))
                .is_err()
        );
    }

    #[test]
    fn material_drift_between_review_and_seal_rejects_the_requested_basis() {
        let workspace = tempfile::tempdir().unwrap();
        assert!(
            std::process::Command::new("git")
                .arg("init")
                .arg("-q")
                .arg(workspace.path())
                .status()
                .unwrap()
                .success()
        );
        let source = workspace.path().join("result.rs");
        std::fs::write(&source, "pub fn result() -> bool { true }\n").unwrap();
        let reviewed = crate::git::test_session()
            .material_fingerprint(workspace.path())
            .unwrap();
        require_exact_review_material_basis(&reviewed, reviewed.clone()).unwrap();

        std::fs::write(&source, "pub fn result() -> bool { false }\n").unwrap();
        let actual = crate::git::test_session()
            .material_fingerprint(workspace.path())
            .unwrap();
        assert_ne!(actual, reviewed);
        let error = require_exact_review_material_basis(&reviewed, actual).unwrap_err();
        assert!(crate::git::GitMaterialError::material_change(&error).is_some());
    }
}
