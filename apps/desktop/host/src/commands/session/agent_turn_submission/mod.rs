use super::agent_turn_execution::execute_agent_message;
use super::*;
use sdable_core::error::ErrorInput;
sdable_core::module_failure!(pub(super) SubmissionFailure, "agentTurnFailed");
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TurnAdmissionOutcome {
    Admitted,
    Paused,
}
pub(super) enum AssignedTurn {
    Worker(TurnAdmission, Option<serde_json::Value>),
    Review(Option<serde_json::Value>),
    WorkerResult(super::work_round::worker_result::WorkerResultSource),
}
pub(super) struct TurnAdmission {
    pub(super) reply: tokio::sync::oneshot::Sender<TurnAdmissionOutcome>,
    pub(super) definition_revision: sdable_core::authority::Revision,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn submission_fingerprint(
    model: &str,
    reasoning_effort: Option<&str>,
    service_tier: Option<&str>,
    content: &str,
    images: &[String],
    image_offsets: &[usize],
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    edit_event_id: Option<&str>,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    human_event_kind: sdable_core::session::SessionEventKind,
    human_event_content: Option<&str>,
    human_input: Option<&agent_runtime::PredefinedHumanInput>,
) -> Result<String, ErrorInput> {
    let mut payload = serde_json::json!({
        "model": model,
        "reasoningEffort": reasoning_effort,
        "serviceTier": service_tier,
        "content": content,
        "images": images,
        "outputLocale": output_locale,
        "permissionMode": permission_mode,
        "editEventId": edit_event_id,
        "humanEventKind": human_event_kind,
        "humanEventContent": human_event_content,
    });
    if !image_offsets.is_empty() {
        payload["imageOffsets"] = serde_json::json!(image_offsets);
    }
    if let Some(source) = message_source {
        payload["messageSource"] = serde_json::json!(source);
    }
    if let Some(human) = human_input {
        payload["predefinedHumanInput"] = serde_json::to_value(human).map_err(ErrorInput::from)?;
    }
    let encoded = serde_json::to_vec(&payload).map_err(ErrorInput::from)?;
    Ok(format!("sha256:{:x}", Sha256::digest(encoded)))
}

pub(super) fn canonical_turn_id(value: String) -> Result<sdable_core::session::TurnId, ErrorInput> {
    if value.is_empty() || value.trim() != value || value.len() > 200 {
        return Err(ErrorInput::message(
            "Agent Turn ID must be a non-empty canonical value of at most 200 bytes".to_string(),
        ));
    }
    Ok(sdable_core::session::TurnId::from(value))
}

pub(super) fn visible_event_id(role: &str, turn_id: &sdable_core::session::TurnId) -> String {
    format!("{role}:{}", turn_id.as_str())
}

pub(super) fn input_message_source(
    kind: sdable_core::session::SessionEventKind,
    requested: Option<sdable_core::session::SessionMessageSource>,
) -> Option<sdable_core::session::SessionMessageSource> {
    use sdable_core::session::{SessionEventKind, SessionMessageSource};
    match kind {
        SessionEventKind::UserMessage => Some(requested.unwrap_or(SessionMessageSource::Composer)),
        SessionEventKind::HumanCommand | SessionEventKind::SystemNotice => {
            Some(requested.unwrap_or(SessionMessageSource::Sdable))
        }
        _ => None,
    }
}

fn admits_composer_image_input(
    kind: sdable_core::session::SessionEventKind,
    requested: Option<sdable_core::session::SessionMessageSource>,
) -> bool {
    kind == sdable_core::session::SessionEventKind::UserMessage
        && input_message_source(kind, requested)
            == Some(sdable_core::session::SessionMessageSource::Composer)
}

fn validate_predefined_message(
    human_event_kind: sdable_core::session::SessionEventKind,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    title: Option<&str>,
) -> Result<(), ErrorInput> {
    if let Some(title) = title {
        if title.trim().is_empty()
            || !matches!(
                input_message_source(human_event_kind, message_source),
                Some(
                    sdable_core::session::SessionMessageSource::Sdable
                        | sdable_core::session::SessionMessageSource::Delegated
                )
            )
        {
            return Err(ErrorInput::message(
                "A predefined message requires a non-empty title and Sdable source".to_string(),
            ));
        }
    } else if matches!(
        input_message_source(human_event_kind, message_source),
        Some(
            sdable_core::session::SessionMessageSource::Sdable
                | sdable_core::session::SessionMessageSource::Delegated
        )
    ) {
        return Err("A predefined message requires an explicit title".into());
    }
    Ok(())
}

fn prepare_submission_display(
    kind: sdable_core::session::SessionEventKind,
    source: Option<sdable_core::session::SessionMessageSource>,
    title: Option<String>,
    image_count: usize,
    image_offsets: Vec<usize>,
    ordinary_continuation: bool,
    human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<crate::agent_runtime::AgentInputDisplay, ErrorInput> {
    if ordinary_continuation {
        if kind != sdable_core::session::SessionEventKind::UserMessage
            || source != Some(sdable_core::session::SessionMessageSource::Sdable)
            || title.is_some()
        {
            return Err("Invalid ordinary interaction continuation display".into());
        }
    } else {
        validate_predefined_message(kind, source, title.as_deref())?;
    }
    Ok(crate::agent_runtime::AgentInputDisplay {
        kind,
        source: input_message_source(kind, source).ok_or("Agent input has no message source")?,
        display_text: title,
        image_count,
        image_offsets,
        human_input,
    })
}

fn validate_stored_turn(
    sessions: &sdable_core::session::SessionStore,
    review: Option<&(
        sdable_core::evidence::review::EvidenceReview,
        sdable_core::work_round::WorkRoundSubmission,
    )>,
    session_id: &sdable_core::session::SessionId,
    turn: sdable_core::session::AgentTurn,
) -> Result<sdable_core::session::AgentTurn, ErrorInput> {
    use sdable_core::session::{AgentIntent, AgentTrigger, AgentTurnStatus, SessionMessageSource};
    if turn.status.is_terminal() {
        return Ok(turn);
    }
    let valid = sessions.session(session_id).is_some_and(|session| {
        session.trigger == Some(AgentTrigger::EvidenceReview)
            && matches!(
                turn.status,
                AgentTurnStatus::Starting | AgentTurnStatus::Running
            )
            && turn
                .intent_snapshot
                .as_ref()
                .map(|snapshot| snapshot.intent)
                == Some(AgentIntent::Review)
            && sessions
                .message_queue(session_id)
                .ok()
                .is_some_and(|queue| {
                    queue
                        .messages
                        .iter()
                        .any(|message| message.turn_id == turn.id)
                })
            && sessions
                .anchor(session_id, &format!("user:{}", turn.id.as_str()))
                .is_some_and(|anchor| {
                    anchor.turn_id.as_ref() == Some(&turn.id)
                        && anchor.source == Some(SessionMessageSource::Composer)
                })
            && session.change_id().is_some_and(|change_id| {
                review.is_some_and(|(review, request)| {
                    review.input.project_id == session.project_id
                        && review.input.change_id == *change_id
                        && session.attempt_id.as_ref() == Some(&review.input.attempt_id)
                        && request.execution_id == review.execution_id
                })
            })
    });
    if valid {
        Ok(turn)
    } else {
        Err(ErrorInput::message(format!(
            "Agent Turn {} is already in progress",
            turn.id.as_str()
        )))
    }
}

pub(super) async fn stored_turn_result(
    state: &RegistryState,
    session_id: &sdable_core::session::SessionId,
    turn: sdable_core::session::AgentTurn,
) -> Result<AgentTurnResult, ErrorInput> {
    if turn.status.is_terminal() {
        return super::session_history_projection::turn_result(state, session_id, turn).await;
    }
    let read_app = state.app_handle.clone();
    let read_session_id = session_id.clone();
    let (sessions, review) = control_plane::blocking::run("Stored Agent Turn facts", move || {
        let state = read_app.state::<RegistryState>();
        let sessions = state.sessions.read_session(&read_session_id)?;
        let session = sessions
            .session(&read_session_id)
            .ok_or("Agent session disappeared")?;
        let review = if let Some(change) = session.change_id()
            && session.trigger == Some(sdable_core::session::AgentTrigger::EvidenceReview)
        {
            state
                .change
                .authority
                .read_owned(&session.project_id, |repo| {
                    repo.with_read_snapshot(|repo| {
                        let Some(review) =
                            repo.review_for_session(&session.project_id, change, &session.id)?
                        else {
                            return Ok(None);
                        };
                        let Some(request) = review.ready_request_id.as_deref() else {
                            return Ok(None);
                        };
                        Ok(repo
                            .ready_request_for_change(&session.project_id, change, request)?
                            .map(|request| (review, request)))
                    })
                })?
        } else {
            None
        };
        Ok((sessions, review))
    })
    .await?;
    let turn = validate_stored_turn(&sessions, review.as_ref(), session_id, turn)?;
    super::session_history_projection::turn_result(state, session_id, turn).await
}

pub(super) async fn send_agent_message_inner(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Vec<usize>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    edit_event_id: Option<String>,
    stream_alias: Option<String>,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    human_event_kind: sdable_core::session::SessionEventKind,
    human_event_content: Option<String>,

    definition_target: Option<agent_runtime::DefinitionTarget>,
    human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<AgentTurnResult, SubmissionFailure> {
    let read_app = app.clone();
    let read_session_id = sdable_core::session::SessionId::from(session_id.clone());
    let session = control_plane::blocking::run("Agent message Session read", move || {
        ensure_registered_session(&read_app.state::<RegistryState>(), &read_session_id)
    })
    .await?;
    if session.parent_session_id.is_some()
        || message_source == Some(sdable_core::session::SessionMessageSource::Delegated)
    {
        return Err("Only the parent Agent coordination entry may send to a child Session".into());
    }
    let (content, human_event_content) = if let Some(target) = definition_target {
        if !images.is_empty() || edit_event_id.is_some() {
            return Err("Plan edits accept the complete text request only".into());
        }
        let database =
            super::definition_instructions::project_database_path(&state, &session.project_id)?;
        let repository =
            sdable_core::session::DefinitionPlanRepository::open(&database, &session.project_id)
                .map_err(ErrorInput::source)?;
        repository
            .require_editable_project_plan(&target.plan_id)
            .map_err(ErrorInput::source)?;
        (
            format!(
                "Revise the Project plan with planId {}. Read that plan explicitly through the context tool and submit its complete revised review using sdable_edit_definition_plan. The user's instructions follow.\n\n{}",
                target.plan_id, content
            ),
            human_event_content.or(Some(content)),
        )
    } else {
        (content, human_event_content)
    };
    let is_review_human = session.trigger
        == Some(sdable_core::session::AgentTrigger::EvidenceReview)
        && human_event_kind == sdable_core::session::SessionEventKind::UserMessage;
    if is_review_human
        && (!images.is_empty()
            || edit_event_id.is_some()
            || human_event_content.is_some()
            || human_input.is_some()
            || message_source.is_some_and(|source| {
                source != sdable_core::session::SessionMessageSource::Composer
            }))
    {
        return Err("Reviewer continuation accepts only Human text".into());
    }
    let model = if is_review_human {
        session.model.clone().ok_or("Reviewer has no bound model")?
    } else {
        model
    };
    let reasoning_effort = if is_review_human {
        session.reasoning_effort.clone()
    } else {
        reasoning_effort
    };
    let service_tier = if is_review_human {
        session.service_tier.clone()
    } else {
        service_tier
    };
    let permission_mode = if is_review_human {
        agents::AgentPermissionMode::RequestApproval
    } else {
        permission_mode
    };
    let message_source = if is_review_human {
        Some(sdable_core::session::SessionMessageSource::Composer)
    } else {
        message_source
    };
    send_agent_message_inner_with_actor(
        app,
        state,
        session_id,
        model,
        reasoning_effort,
        service_tier,
        content,
        images,
        image_offsets,
        output_locale,
        permission_mode,
        turn_id,
        edit_event_id,
        stream_alias,
        message_source,
        human_event_kind,
        human_event_content,
        sdable_core::action::ActionActor::Human,
        None,
        human_input,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn send_agent_message_inner_with_actor(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Vec<usize>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    edit_event_id: Option<String>,
    stream_alias: Option<String>,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    human_event_kind: sdable_core::session::SessionEventKind,
    human_event_content: Option<String>,
    actor: sdable_core::action::ActionActor,
    assignment: Option<AssignedTurn>,
    human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<AgentTurnResult, SubmissionFailure> {
    Box::pin(send_agent_message_once_with_actor(
        app,
        state,
        session_id,
        model,
        reasoning_effort,
        service_tier,
        content,
        images,
        image_offsets,
        output_locale,
        permission_mode,
        turn_id,
        edit_event_id,
        stream_alias,
        message_source,
        human_event_kind,
        human_event_content,
        actor,
        assignment,
        None,
        human_input,
    ))
    .await?
    .ok_or_else(|| SubmissionFailure::from("Expected an admitted Agent Turn"))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn send_agent_message_once_with_actor(
    app: tauri::AppHandle,
    state: State<'_, RegistryState>,
    session_id: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Vec<usize>,
    output_locale: sdable_core::session_context::OutputLocale,
    permission_mode: agents::AgentPermissionMode,
    turn_id: String,
    edit_event_id: Option<String>,
    stream_alias: Option<String>,
    message_source: Option<sdable_core::session::SessionMessageSource>,
    human_event_kind: sdable_core::session::SessionEventKind,
    human_event_content: Option<String>,
    actor: sdable_core::action::ActionActor,
    assignment: Option<AssignedTurn>,
    queue_snapshot: Option<sdable_core::session::SessionStore>,
    human_input: Option<agent_runtime::PredefinedHumanInput>,
) -> Result<Option<AgentTurnResult>, SubmissionFailure> {
    let (admission, round_context, worker_source) = match assignment {
        Some(AssignedTurn::Worker(admission, context)) => (Some(admission), context, None),
        Some(AssignedTurn::Review(context)) => (None, context, None),
        Some(AssignedTurn::WorkerResult(source)) => (None, None, Some(source)),
        None => (None, None, None),
    };
    let durable_session_id = sdable_core::session::SessionId::from(session_id.clone());
    let fingerprint = submission_fingerprint(
        &model,
        reasoning_effort.as_deref(),
        service_tier.as_deref(),
        &content,
        &images,
        &image_offsets,
        output_locale,
        permission_mode,
        edit_event_id.as_deref(),
        message_source,
        human_event_kind,
        human_event_content.as_deref(),
        human_input.as_ref(),
    )?;
    let (session, ordinary_continuation, existing_turn) = {
        let app = app.clone();
        let session_id = durable_session_id.clone();
        let turn = canonical_turn_id(turn_id.clone())?;
        let turn_for_match = turn.clone();
        let fingerprint = fingerprint.clone();
        let model = model.clone();
        let reasoning_effort = reasoning_effort.clone();
        let service_tier = service_tier.clone();
        let content = content.clone();
        let images = images.clone();
        let image_offsets = image_offsets.clone();
        let human_event_content = human_event_content.clone();
        let actor = actor.clone();
        control_plane::blocking::run("Agent submission facts", move || {
            let state = app.state::<RegistryState>();
            let store = match queue_snapshot {
                Some(snapshot) => snapshot,
                None => state.sessions.read_session(&session_id)?,
            };
            let session = store
                .session(&session_id)
                .ok_or("agent session not found")?;
            let existing = store
                .turn_for_submission(&turn, &session_id, &fingerprint)
                .map_err(ErrorInput::source)?;
            let replay = existing.is_some();
            require_submission_actor(
                &store,
                &session,
                &turn,
                message_source,
                &actor,
                &model,
                reasoning_effort.as_deref(),
                service_tier.as_deref(),
                &content,
                &images,
                &image_offsets,
                output_locale,
                permission_mode,
                replay,
            )?;
            let expected_locale = serde_json::to_value(output_locale).map_err(ErrorInput::from)?;
            let expected_permission =
                serde_json::to_value(permission_mode).map_err(ErrorInput::from)?;
            let is_ordinary = store
                .interaction_continuation_for_turn(&session_id, &turn_for_match)
                .map(|item| {
                    agent_runtime::SessionController::is_ordinary_continuation(&item, &content)
                })
                .transpose()?
                .unwrap_or(false);
            let ordinary_continuation = human_event_content.is_none()
                && matches!(actor, sdable_core::action::ActionActor::Human)
                && is_ordinary
                && (store.message_queue(&session_id).ok().is_some_and(|queue| {
                    queue.messages.iter().any(|message| {
                        message.turn_id == turn_for_match
                            && message.state == sdable_core::session::QueueMessageState::Dispatching
                            && message.input.content == content
                            && message.input.images == images
                            && message.input.image_offsets == image_offsets
                            && message.input.model == model
                            && message.input.reasoning_effort == reasoning_effort
                            && message.input.service_tier == service_tier
                            && serde_json::json!(message.input.output_locale) == expected_locale
                            && serde_json::json!(message.input.permission_mode)
                                == expected_permission
                    })
                }) || replay);
            Ok((session, ordinary_continuation, existing))
        })
        .await?
    };
    let display = prepare_submission_display(
        human_event_kind,
        message_source,
        human_event_content.clone(),
        images.len(),
        image_offsets.clone(),
        ordinary_continuation,
        human_input,
    )?;
    display.validate_human_input(&content)?;
    if worker_source.is_none()
        && session.parent_session_id.is_none()
        && message_source == Some(sdable_core::session::SessionMessageSource::Delegated)
    {
        let app = app.clone();
        let session_id = durable_session_id.clone();
        let turn = sdable_core::session::TurnId::from(turn_id.clone());
        control_plane::blocking::run("Delegated parent continuation", move || {
            app.state::<RegistryState>()
                .sessions
                .read_family(&session_id)?
                .delegated_parent_continuation(&session_id, &turn)
                .map_err(ErrorInput::source)
        })
        .await?;
    }
    if let Some(turn) = existing_turn {
        let result = stored_turn_result(&state, &durable_session_id, turn).await?;
        if let Some(admission) = admission {
            let _ = admission.reply.send(TurnAdmissionOutcome::Admitted);
        }
        return Ok(Some(result));
    }
    if admits_composer_image_input(human_event_kind, message_source) {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        crate::agent_runtime::connection_capabilities::admit_image_input(
            &state.sessions,
            &metadata,
            &session.adapter,
            &model,
            &images,
        )?;
    }
    state.exit_coordinator.admit(|| {
        let registry = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        super::command_support::require_open_turn_scope(&registry, &session)
    })?;
    let (receipt_project, receipt_session) = (session.project_id.clone(), session_id.clone());
    let execution = control_plane::managed_execution::ManagedExecution::begin_turn(
        &state,
        receipt_project,
        receipt_session,
        actor,
        std::time::Duration::from_secs(30 * 60),
    )
    .await?;
    let stream_session_id = stream_alias.clone().unwrap_or_else(|| session_id.clone());
    let execution_app = app.clone();
    let execution_state = state.clone();
    let result = execution
        .execute_async(
            |execution| {
                Box::pin(async move {
                    match execute_agent_message(
                        execution,
                        execution_app,
                        execution_state,
                        session_id,
                        model,
                        reasoning_effort,
                        service_tier,
                        content,
                        images,
                        image_offsets,
                        output_locale,
                        permission_mode,
                        turn_id,
                        edit_event_id,
                        stream_alias,
                        message_source,
                        display,
                        admission,
                        round_context,
                        worker_source.as_ref(),
                    )
                    .await
                    {
                        Ok(result) => Ok(Some(result)),
                        Err(error)
                            if error
                                .find_source::<super::work_round::worker_result::ResultHandedOff>()
                                .is_some() =>
                        {
                            Ok(None)
                        }
                        Err(error) => {
                            Err(sdable_core::error::ErrorScope::named("agentTurnFailed")
                                .capture(error))
                        }
                    }
                })
            },
            |result| match result {
                Some(result) => (
                    Some(serde_json::json!({"turnId":result.turn.id})),
                    Some(result.session.revision),
                ),
                None => (Some(serde_json::json!({"outcome":"readyHandoff"})), None),
            },
        )
        .await
        .map_err(SubmissionFailure);
    if matches!(result, Ok(None)) {
        return result;
    }
    crate::control_plane::projection_events::emit_session_subject_projection_invalidation(
        &state.app_handle,
        &state.projection_invalidation_revision,
        &session,
    );
    let _ = app.emit(
        "sdable-agent-turn-finished",
        AgentTurnFinishedPayload {
            stream_session_id,
            session_id: session.id.as_str().to_string(),
        },
    );
    let publish_app = state.app_handle.clone();
    let publish_session = session.clone();
    control_plane::blocking::run("Agent Turn queue projection", move || {
        super::session_message_queue::publish_queue_state(
            &publish_app.state::<RegistryState>(),
            &publish_session,
        );
        Ok(())
    })
    .await?;
    result
}

#[allow(clippy::too_many_arguments)]
fn require_submission_actor(
    store: &sdable_core::session::SessionStore,
    session: &sdable_core::session::AgentSession,
    turn: &sdable_core::session::TurnId,
    source: Option<sdable_core::session::SessionMessageSource>,
    actor: &sdable_core::action::ActionActor,
    model: &str,
    reasoning: Option<&str>,
    tier: Option<&str>,
    content: &str,
    images: &[String],
    image_offsets: &[usize],
    locale: sdable_core::session_context::OutputLocale,
    permission: agents::AgentPermissionMode,
    replay: bool,
) -> Result<(), ErrorInput> {
    use sdable_core::{
        action::ActionActor,
        session::{QueueMessageState, SessionMessageSource},
    };

    match (&session.parent_session_id,source,actor) {
        (Some(_),Some(SessionMessageSource::Delegated),ActionActor::Agent {session_id}) if session.id.as_str()==session_id=>Ok(()),
        (None,Some(SessionMessageSource::Delegated),ActionActor::Agent {session_id}) if session.id.as_str()==session_id=>Ok(()),
        (Some(_),Some(SessionMessageSource::Sdable),ActionActor::Human) => {
            let rejected=|| sdable_core::session::SessionError::InvalidSessionTransition.with_cause("Child continuation requires the exact claimed input of a processed source interaction");
            if store.interaction_continuation_for_turn(&session.id,turn).is_none() { return Err(rejected().into()); }
            if replay { return Ok(()); }
            let queue=store.message_queue(&session.id).map_err(ErrorInput::message)?;
            let input=&queue.messages.iter().find(|message| &message.turn_id==turn && message.state==QueueMessageState::Dispatching).ok_or_else(rejected)?.input;
            if input.model!=model || input.reasoning_effort.as_deref()!=reasoning || input.service_tier.as_deref()!=tier || input.content!=content || input.images!=images || input.image_offsets!=image_offsets
                || serde_json::to_value(locale).map_err(ErrorInput::from)?!=serde_json::json!(input.output_locale)
                || serde_json::to_value(permission).map_err(ErrorInput::from)?!=serde_json::json!(input.permission_mode) { return Err(rejected().into()); }
            Ok(())
        }
        (Some(_),_,_)=>Err(sdable_core::session::SessionError::InvalidSessionTransition.with_cause("Child input requires its authenticated parent Agent or exact Human interaction continuation").into()),
        (None,Some(SessionMessageSource::Delegated),_)=>Err(sdable_core::session::SessionError::InvalidSessionTransition.with_cause("Delegated input requires its managed Agent source").into()),
        _=>Ok(()),
    }
}

#[cfg(test)]
mod tests;
