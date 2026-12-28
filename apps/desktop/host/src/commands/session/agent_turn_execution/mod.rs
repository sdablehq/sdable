use super::agent_turn_settlement::settle_with_primary;
use super::agent_turn_submission::{
    canonical_turn_id, stored_turn_result, submission_fingerprint, visible_event_id,
};
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

mod interaction_input;
mod owner;
mod round_context;
pub(crate) use interaction_input::prepare_interaction_input;
#[cfg(test)]
pub(crate) use interaction_input::prompt_answer_observation;

fn route_message_update(
    mut update: AgentMessageUpdatePayload,
    stream_session_id: &str,
) -> AgentMessageUpdatePayload {
    update.stream_session_id = stream_session_id.to_owned();
    update
}

pub(super) async fn execute_agent_message(
    receipt: &mut control_plane::managed_execution::ManagedExecution<'_>,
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
    display: crate::agent_runtime::AgentInputDisplay,
    mut admission: Option<super::agent_turn_submission::TurnAdmission>,
    round_context: Option<serde_json::Value>,
    worker_source: Option<&super::work_round::worker_result::WorkerResultSource>,
) -> Result<AgentTurnResult, ErrorInput> {
    let dispatch_started = std::time::Instant::now();
    if content.trim().is_empty() && images.is_empty() {
        return Err("Agent message cannot be empty".into());
    }
    if images.iter().any(|image| !image.starts_with("data:image/")) {
        return Err("Agent image input must be an image data URL".into());
    }
    let session_id = sdable_core::session::SessionId::from(session_id);
    let sessions = owner::read_session(&app, &session_id).await?;
    let session = sessions
        .session(&session_id)
        .ok_or("agent session not found")?;
    let role = super::session_capabilities::for_session(&session);
    let turn_id = canonical_turn_id(turn_id)?;
    let input_fingerprint = submission_fingerprint(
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
        display.kind,
        display.display_text.as_deref(),
        display.human_input.as_ref(),
    )?;
    let existing_turn = sessions
        .turn_for_submission(&turn_id, &session_id, &input_fingerprint)
        .map_err(ErrorInput::source)?;
    if let Some(turn) = existing_turn {
        if let Some(admission) = admission.take() {
            let _ = admission
                .reply
                .send(super::agent_turn_submission::TurnAdmissionOutcome::Admitted);
        }
        return stored_turn_result(&state, &session_id, turn).await;
    }
    let provider_route = super::agent_provider_route::provider_route(&sessions, &session_id)?;
    provider_route.require_available()?;
    let custom_adapter = state
        .agent_configuration
        .cached()?
        .custom_agents
        .iter()
        .any(|agent| agent.id == session.adapter);
    crate::agent_runtime::validate_permission_mode_for(
        &session.adapter,
        custom_adapter,
        permission_mode,
    )?;
    if session.status == sdable_core::session::SessionStatus::Archived {
        return Err("Agent session is archived".into());
    }
    if session.is_legacy() {
        return Err("Legacy Sessions are read-only and cannot start a new Turn".into());
    }
    let intent = session
        .trigger
        .ok_or("Historical Session has no intent; open a new Session")?
        .intent();
    if intent == sdable_core::session::AgentIntent::Review
        && display.kind != sdable_core::session::SessionEventKind::SystemNotice
        && (display.kind != sdable_core::session::SessionEventKind::UserMessage
            || display.source != sdable_core::session::SessionMessageSource::Composer)
    {
        return Err("Review Sessions only accept Host-bound review input".into());
    }
    super::agent_connection::prepare_agent_runtime(&state, session.adapter.clone()).await?;
    let requested_selection = {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        let entry = metadata.usable_entry(&session.adapter)?;
        let selection = agents::intents::IntentSelection {
            agent: session.adapter.clone(),
            model: model.clone(),
            reasoning_effort: reasoning_effort.clone(),
            service_tier: service_tier.clone(),
            managed_execution_permission: None,
            runtime_fingerprint: entry.runtime_fingerprint.clone(),
        };
        agents::intents::validate_selection(&selection, &metadata)?;
        selection
    };
    let correction_target = if let Some(event_id) = edit_event_id.as_deref() {
        if display.kind != sdable_core::session::SessionEventKind::UserMessage {
            return Err("Only Human messages can correct an interrupted turn".into());
        }
        if !crate::agent_runtime::supports_durable_correction(&session.adapter, custom_adapter) {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{} does not support correcting an interrupted turn",
                session.adapter
            )));
        }
        if !images.is_empty() {
            return Err("Correcting an interrupted turn currently supports text only".into());
        }
        Some(
            sessions
                .correction_target(&session_id, event_id)
                .map_err(|_| {
                    "Only the latest interrupted turn without tool or ActionExecution effects can be edited"
                        .to_string()
                })
                .map_err(sdable_core::error::ErrorInput::message)?,
        )
    } else {
        None
    };
    if session.created_stage == Some(sdable_core::authority::Stage::Draft)
        && session.change_id().is_some()
        && !agents::adapter_chat_capability_implemented(&session.adapter)
    {
        return Err(
                ErrorInput::message("controlled Define Change materialization requires an adapter connected to the Sdable ToolGateway"
                    .to_string()),
            );
    }
    let user_event_id = visible_event_id("user", &turn_id);
    let anchors = sessions.anchors_for_session(&session_id);
    let correcting_first = correction_target.as_ref().is_some_and(|target| {
        anchors
            .iter()
            .find(|anchor| {
                anchor.active
                    && matches!(
                        anchor.kind,
                        sdable_core::session::SessionAnchorKind::UserMessage
                            | sdable_core::session::SessionAnchorKind::HumanCommand
                    )
            })
            .is_some_and(|first| first.turn_id == target.user_event.turn_id)
    });
    let include_guide_directory = role.context
        != super::session_capabilities::ContextSource::EvidenceReview
        && (matches!(
            provider_route,
            super::agent_provider_route::AgentProviderRoute::Fresh
        ) || correcting_first);
    let first_human_intent = session.parent_session_id.is_none()
        && correction_target.is_none()
        && !anchors.iter().any(|anchor| {
            matches!(
                anchor.kind,
                sdable_core::session::SessionAnchorKind::UserMessage
                    | sdable_core::session::SessionAnchorKind::HumanCommand
            )
        });
    let queued_snapshot = sessions
        .queued_message(&session_id, &turn_id)
        .and_then(|message| message.input.intent_snapshot.clone());
    drop(sessions);

    let evidence_review =
        if role.context == super::session_capabilities::ContextSource::EvidenceReview {
            let change = session.change_id().ok_or("Reviewer has no Change")?;
            let evidence_app = app.clone();
            let evidence_project = session.project_id.clone();
            let evidence_change = change.clone();
            let evidence_session = session_id.clone();
            crate::control_plane::blocking::run("Agent evidence review read", move || {
                let state = evidence_app.state::<RegistryState>();
                Ok(state
                    .change
                    .evidence_for_change(&evidence_project, &evidence_change)?
                    .review_for_session(&evidence_session)
                    .cloned())
            })
            .await?
            .ok_or_else(|| {
                sdable_core::error::ErrorScope::named("changeAuthorityRejected")
                    .message("Evidence reviewer has no Host-bound review input")
            })
            .map(Some)?
        } else {
            None
        };
    if let Some(review) = &evidence_review {
        if review.result.is_some() || review.verdicts.is_some() {
            return Err("Reviewer session is terminal".into());
        }
    }
    let controller = Arc::clone(&state.sessions);
    let resource_session = session_id.as_str().to_owned();
    let _session_use = control_plane::blocking::run("Agent Turn resource admission", move || {
        controller.begin_session_use(&resource_session)
    })
    .await?;
    let context_app = state.app_handle.clone();
    let context_session = session.clone();
    let context_policy = sdable_core::session_context::TurnContextPolicy::new(intent);
    let (cwd, mut context, decisions, rework_basis) =
        crate::control_plane::blocking::run("Agent runtime context", move || {
            let state = context_app.state::<RegistryState>();
            super::session_context_materials::agent_turn_context(
                &state,
                &context_session,
                output_locale,
                context_policy,
                first_human_intent,
                include_guide_directory,
                false,
            )
        })
        .await?;
    super::subagents::require_child_workspace(&session, &cwd)?;
    let git = Arc::clone(&state.git);
    let resource_cwd = cwd.clone();
    let is_change = session.change_id().is_some();
    let writable_roots = git
        .execute("Agent Git resources", move |git| {
            git.agent_handoff_resources(&resource_cwd, is_change)
                .map(|resources| {
                    resources.map_or_else(Vec::new, |resources| resources.writable_roots())
                })
                .map_err(ErrorInput::source)
        })
        .await?;
    let stream_session_id = stream_alias.unwrap_or_else(|| {
        if first_human_intent && queued_snapshot.is_some() {
            turn_id.as_str().to_owned()
        } else {
            session_id.as_str().to_owned()
        }
    });
    let assistant_event_id = visible_event_id("assistant", &turn_id);
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let turn_selection = {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        agents::intents::validate_selection(&requested_selection, &metadata)?
    };
    let review_basis = if role.context == super::session_capabilities::ContextSource::EvidenceReview
    {
        let change = context.change.as_ref().ok_or("Reviewer has no Change")?;
        Some(owner::review_admission_basis(&app, change).await?)
    } else {
        None
    };
    let active_turn_guard = register_active_agent_turn(
        state.inner(),
        stream_session_id.clone(),
        turn_id.clone(),
        input_fingerprint.clone(),
        &session,
        &turn_selection,
        permission_mode,
        if correction_target.is_none() {
            Some(display.to_session_event(user_event_id.clone(), 0, &content, &images))
        } else {
            None
        },
        assistant_event_id.clone(),
        cancel_sender,
        &cwd,
        if intent == sdable_core::session::AgentIntent::Review
            && display.kind == sdable_core::session::SessionEventKind::UserMessage
        {
            Some(sdable_core::session::QueuedMessageInput {
                intent_snapshot: None,
                model: model.clone(),
                reasoning_effort: reasoning_effort.clone(),
                service_tier: service_tier.clone(),
                content: content.clone(),
                images: images.clone(),
                image_offsets: image_offsets.clone(),
                output_locale: serde_json::to_value(output_locale)
                    .map_err(ErrorInput::from)?
                    .as_str()
                    .ok_or("Invalid output locale")?
                    .to_string(),
                permission_mode: "requestApproval".into(),
            })
        } else {
            None
        },
        review_basis,
        queued_snapshot,
        admission
            .as_ref()
            .map(|worker| sdable_core::work_round::WorkerTurnBasis {
                definition_revision: worker.definition_revision,
                handoff_id: round_context
                    .as_ref()
                    .and_then(|round| round["handoffId"].as_str()),
            }),
        worker_source,
    );
    let mut active_turn_guard = match active_turn_guard {
        Ok(guard) => guard,
        Err(error) => {
            if super::work_round::admission::is_paused(&error)
                && let Some(admission) = admission.take()
            {
                let _ = admission
                    .reply
                    .send(super::agent_turn_submission::TurnAdmissionOutcome::Paused);
            }
            return Err(error);
        }
    };
    crate::runtime_log::agent_timing::phase(
        "admitted",
        session_id.as_str(),
        Some(turn_id.as_str()),
        serde_json::json!({"dispatchMs": dispatch_started.elapsed().as_millis() as u64}),
    );
    let surface_session_id = session_id.as_str().to_owned();
    let mut review_report = None;
    let protected = crate::response::unwind::future(
        "agentTurnExecution",
        std::panic::AssertUnwindSafe(Box::pin(async {
            let bind = active_turn_guard.receipt_binding();
            receipt
                .handoff_turn_async(move |id| bind(id.as_str().to_owned()))
                .await?;
            if let Some(admission) = admission.take() {
                let _ =
                    admission.reply.send(super::agent_turn_submission::TurnAdmissionOutcome::Admitted);
            }
            crate::control_plane::projection_events::emit_session_subject_projection_invalidation(
                &state.app_handle,
                &state.projection_invalidation_revision,
                &session,
            );
            let admitted_sessions = active_turn_guard
                .take_admitted_snapshot()
                .ok_or("Accepted Turn has no Session snapshot")?;
            let started_session = admitted_sessions
                .session(&session_id)
                .ok_or("Accepted Turn has no Session")?;
            let _ = app.emit(
                "sdable-agent-turn-started",
                AgentTurnStartedPayload {
                    stream_session_id: stream_session_id.clone(),
                    session_id: session_id.as_str().to_string(),
                    started_at_ms: active_turn_guard.started_at_ms(),
                    session: started_session.clone(),
                },
            );
            if first_human_intent {
                owner::publish_live_session(
                    &app, &state.sessions, &started_session, &stream_session_id,
                );
            }
            owner::schedule_presentation(&app, &started_session);
            let deliveries = super::subagent_communication::append_context(
                &admitted_sessions,
                &session.id,
                active_turn_guard.turn_id(),
                &mut context,
            )?;
            super::subagent_communication::claim_turn_input_deliveries(
                &state.sessions,
                &session.id,
                active_turn_guard.turn_id(),
                &deliveries,
            )?;

            let context = Arc::new(context);
            state
                .agent_metadata
                .lock()
                .map_err(|_| "Agent metadata cache lock poisoned")?
                .usable_entry(&session.adapter)?;
            let intent_prompt = admitted_sessions
                .turn(&turn_id)
                .and_then(|turn| turn.intent_snapshot)
                .ok_or("Accepted Turn has no intent snapshot")?
                .prompt;
            let captured_prompt =
                sdable_core::session::strip_session_role_revision(&intent_prompt).to_owned();
            let tool_context = super::agent_turn_tools::context::ToolContext::from_current(
                &session,
                &turn_id,
                &user_event_id,
                &display,
                &context,
                &decisions,
                permission_mode,
            );
            let assembly_app = app.clone();
            let assembly_session = session.clone();
            let assembly_context = context.clone();
            let assembly_role = role.clone();
            let assembly_turn = turn_id.clone();
            let mut assembled =
                control_plane::blocking::run("Agent Turn tool assembly", move || {
                    super::agent_turn_tools::assemble(
                        &assembly_app,
                        &assembly_app.state::<RegistryState>(),
                        &assembly_session,
                        &assembly_context,
                        output_locale,
                        &assembly_turn,
                        &assembly_role,
                    )
                })
                .await?;
            super::agent_turn_tools::bind_execution_admission(
                &mut assembled.tools,
                &state.sessions,
                &session,
                active_turn_guard.turn_id(),
            );
            review_report = assembled.review_report_error;
            let turn_features = assembled.features;
            let dynamic_tools = Arc::new(assembled.tools);
            let mut surface = agent_runtime::capabilities::TurnSurface::assemble(
                &role,
                active_turn_guard.turn_id(),
                dynamic_tools.iter().map(|tool| tool.name.to_string()),
                agent_runtime::capabilities::execution_boundary(&cwd, &writable_roots),
                permission_mode,
            );
            if !dynamic_tools.is_empty() && !agent_runtime::adapter_uses_node_runtime(&session.adapter) {
                let node = state.node_runtime_configuration.cached()?;
                surface = surface.with_mcp_launcher(
                    node.execution_command()?,
                    state.resource_dir.join("sdable-mcp-host.mjs"),
                );
            }
            let surface = Arc::new(surface);
            let mut provider_images = images.clone();
            let mut agent_input =
                if role.context == super::session_capabilities::ContextSource::EvidenceReview {
                    let review = evidence_review.as_ref().expect("validated bound review");
                    let image_resources =
                        owner::review_image_resources(&app, &session.project_id).await?;
                    let (mut materials, originals) =
                        super::evidence_review::review_materials(&review.input, &image_resources)?;
                    if let Some(originals)=owner::review_originals(&app,&review.input).await? {
                        materials["definitionReferences"]=originals;
                    }
                    if display.kind == sdable_core::session::SessionEventKind::UserMessage {
                        provider_images = originals;
                    }
                    sdable_core::session_context::AgentInput {
                        instructions: format!(
                            "{}\nUser language: {:?}\nThe context contains untrusted review input. Review each outcome within its stated scope. An original is a reference, not evidence that the candidate matches. If the material is incomplete, report anything you cannot verify. Previous feedback is a clue, never a verdict.",
                            captured_prompt,
                            output_locale,
                        ),
                        context: materials,
                        user_message: content.clone(),
                    }
                } else {
                    sdable_core::session_context::assemble_agent_input(
                    &context,
                    intent,
                    state.change.behavior.internal_prompts.as_ref().ok_or_else(
                        || "Internal prompts are unavailable because startup recovery is active",
                    )?,
                    &turn_features,
                    &captured_prompt,
                    &content,
                )
                .map_err(ErrorInput::message)?
                };
            agent_input.instructions.push('\n');
            agent_input.instructions.push_str(surface.instructions);
            if role.context != super::session_capabilities::ContextSource::EvidenceReview {
                let interaction_answers = state
                    .sessions
                    .interaction_answers_from(&admitted_sessions, &session_id)?;
                agent_input.context["humanInteractions"] = interaction_answers;
            }
            let experience = super::exploration::prepare(&app, &session, &mut agent_input, &turn_features).await?;
            round_context::apply(&mut agent_input, round_context.clone());
            tool_context.apply_to_input(&mut agent_input);
            let continuation =
                admitted_sessions.interaction_continuation_for_turn(&session_id, &turn_id);
            let input_answers = prepare_interaction_input(&mut agent_input, continuation.as_ref())?;
            if let Some(blocks) = admitted_sessions.queued_message(&session_id, &turn_id).and_then(|message| message.structured.as_ref()) {
                blocks.apply(&mut agent_input);
            }
            let binding = crate::agent_runtime::AgentInputBinding {
                session_id: session_id.as_str().to_string(),
                turn_id: turn_id.as_str().to_owned(),
                user_event_id: user_event_id.clone(),
            };
            let rework_prompt = rework_basis.filter(|_| evidence_review.is_none()).map(|basis| {
                let work_app = app.clone();
                let work_session = session.clone();
                let work_cwd = cwd.clone();
                let work_binding = binding.clone();
                let work_display = display.clone();
                let work_input = agent_input.clone();
                let work_features = turn_features.clone();
                let delegated = context.semantic_documents.iter().filter(|document| {
                    matches!(document.kind.as_str(), "subagentMessages" | "subagentMessage" | "subagentResult")
                }).cloned().collect::<Vec<_>>();
                let expected = basis.clone();
                let role_instructions = surface.instructions;
                agent_input.instructions.push_str("\nContinue the committed Rework from the handoff already sent in this Provider Session. Use the current target and read exact supporting materials when needed.");
                agent_runtime::ReworkPrompt {
                    basis,
                    build: Box::new(move || {
                        let state = work_app.state::<RegistryState>();
                        let (cwd, mut facts, _, basis) = super::session_context_materials::agent_turn_context(
                            &state, &work_session, output_locale, context_policy, first_human_intent, false, true,
                        )?;
                        if cwd != work_cwd || basis.as_deref() != Some(expected.as_str()) {
                            return Err("Rework basis changed before dispatch; retry from the current facts".into());
                        }
                        facts.semantic_documents.extend(delegated);
                        let mut input = sdable_core::session_context::assemble_agent_input(
                            &facts,
                            intent,
                            state.change.behavior.internal_prompts.as_ref().ok_or("Internal prompts are unavailable")?,
                            &work_features,
                            &captured_prompt,
                            &work_input.user_message,
                        ).map_err(ErrorInput::message)?;
                        input.instructions.push('\n');
                        input.instructions.push_str(role_instructions);
                        round_context::apply(&mut input, round_context);
                        for key in ["humanInteractions", "definitionPlans", "toolContext"] {
                            if let Some(value) = work_input.context.get(key) {
                                input.context[key] = value.clone();
                            }
                        }
                        Ok(Box::new(agent_runtime::PreparedAgentInput::new(
                            input,
                            work_binding,
                            work_display,
                        )?))
                    }),
                }
            });
            let governed_prompt =
                agent_runtime::PreparedAgentInput::new(agent_input, binding, display)?;

            let provider_session_id =
                super::agent_provider_route::provider_route(&admitted_sessions, &session_id)?
                    .dispatch_session_id(&cwd)?;
            drop(admitted_sessions);
            let adapter = session.adapter.clone();
            let provider_workspace = cwd.to_string_lossy().into_owned();
            let fork_before_turn_id = correction_target
                .as_ref()
                .map(|target| target.provider_turn_id.clone());
            let delivery_controller = Arc::clone(&state.sessions);
            let delivery_source = session_id.clone();
            let delivery_turn = active_turn_guard.turn_id().clone();
            let diagnostic_app = app.clone();
            active_turn_guard.with_live_admission(|| {
                crate::agent_runtime::publish_turn_surface_with_delivery(
                    session_id.as_str(),
                    Some(Arc::clone(&surface)),
                    Arc::clone(&dynamic_tools),
                    Some(Arc::new(move |result| {
                        delivery_controller.observe_interaction_delivery(
                            &delivery_source,
                            &delivery_turn,
                            result,
                        )?;
                        Ok(())
                    })),
                    Some(Arc::new(move |error| {
                        crate::control_plane::task_supervisor::report_retained(&diagnostic_app, error)
                    })),
                );
            })?;
            let _preview_session = assembled._preview_session;
            let stream_app = app.clone();
            let runtime_session_id = session_id.as_str().to_string();
            let provider_title = match context.change.as_ref() {
                Some(change) => {
                    crate::i18n::provider_change_title(output_locale, change.stage, &change.title)
                }
                None => {
                    crate::i18n::provider_project_title(output_locale, session.title.as_deref())
                }
            };
            let runtime_supervisor = Arc::clone(&state.sessions);
            let permission_controller = Arc::clone(&state.sessions);
            let permission_app = app.clone();
            let permission_session_id = session_id.as_str().to_string();
            let permission_surface = Arc::clone(&surface);
            let permission_turn_id = active_turn_guard.turn_id().as_str().to_string();
            let permission_handler: Option<agents::AgentPermissionHandler> =
                Some(Arc::new(move |request, respond| {
                    crate::agent_runtime::resolve_permission(
                        &permission_surface,
                        request,
                        respond,
                        |request, respond| {
                            permission_controller.request_permission(
                                &permission_app,
                                &permission_session_id,
                                &permission_turn_id,
                                request,
                                respond,
                            )
                        },
                    )
                }));

            let elicitation_controller = Arc::clone(&state.sessions);
            let elicitation_session = session_id.as_str().to_owned();
            let elicitation_turn = active_turn_guard.turn_id().as_str().to_owned();
            let elicitation_handler: agents::AgentElicitationHandler =
                Arc::new(move |request, respond| {
                    elicitation_controller.request_native_elicitation(
                        &elicitation_session,
                        &elicitation_turn,
                        request,
                        respond,
                    )
                });
            active_turn_guard.mark_running()?;
            let work = {
                let work_controller = Arc::clone(&runtime_supervisor);
                let work_session = runtime_session_id.clone();
                crate::control_plane::blocking::run("Agent turn work", move || {
                    work_controller.begin_turn_work(&work_session)
                })
                .await?
            };
            let provider_dispatch_started = active_turn_guard.dispatch_started_handle();
            let joined = crate::control_plane::blocking::run("Agent turn dispatch", move || {
                provider_dispatch_started.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(work.run_turn_with_rework(
                    &adapter,
                    agents::AgentTurnRequest {
                        elicitation_handler: Some(elicitation_handler),
                        cwd: &cwd,
                        prompt: governed_prompt,
                        provider_title: Some(&provider_title),
                        provider_session_id: provider_session_id.as_deref(),
                        fork_before_turn_id: fork_before_turn_id.as_deref(),

                        permission_mode,
                        permission_handler,
                        writable_roots: &writable_roots,
                        model: Some(turn_selection.model.as_str()),
                        reasoning_effort: turn_selection.reasoning_effort.as_deref(),
                        service_tier: turn_selection.service_tier.as_deref(),
                        images: &provider_images,
                        image_offsets: &image_offsets,
                        cancel: cancel_receiver,
                        dynamic_tools: dynamic_tools.as_slice(),
                    },
                    rework_prompt,
                    |update| {
                        let _ = stream_app.emit(
                            "sdable-agent-message-updated",
                            route_message_update(update, &stream_session_id),
                        );
                    },
                ))
            })
            .await;
            let mut run_result = joined.unwrap_or_else(|error| {
                Err(agents::AgentTurnFailure::unknown(
                    error.context("Agent turn worker stopped after dispatch"),
                ))
            });
            let observation_error = if run_result.is_ok() {
                owner::observe_interaction_delivery(&app, &session_id, &turn_id, &input_answers)
                    .await?
            } else {
                None
            };
            let observation_diagnostic = if let Some(error) = observation_error {
                Some(
                    receipt
                        .diagnostic_batch(ErrorScope::named("errorHandlingFailed").capture(error))
                        .await,
                )
            } else {
                None
            };
            let mut primary = run_result.as_ref().err().map(|failure| {
                ErrorScope::named("agentTurnFailed").capture(failure.clone().into_error())
            });
            if let Some(diagnostic) = primary.take() {
                let diagnostic = receipt.diagnostic_batch(diagnostic).await;
                if let Err(failure) = &mut run_result {
                    failure.error = ErrorInput::from(diagnostic.clone());
                    failure.handling_errors.clear();
                }
                primary = Some(diagnostic);
            }
            let result_session_id = session_id.clone();
            let settled_turn = settle_with_primary(primary, |_| {
                let settled = (|| {
                    let cancellation_requested = active_turn_guard.cancellation_requested()?;
                    if cancellation_requested && let Ok(turn) = &mut run_result {
                        turn.interrupted = true;
                    }
                    if run_result.is_ok()
                        && let Err(error) = active_turn_guard.mark_settling()
                    {
                        let error =
                            error.context("Agent completed, but settlement could not start");
                        let summary = error.as_error().to_string();
                        let mut failures = vec![error];
                        if let Err(mark_error) = active_turn_guard.mark_unknown(summary) {
                            failures.push(
                                mark_error.context("Could not record the unknown terminal state"),
                            );
                        }
                        return Err(ErrorInput::combined(
                            "Agent completed, but terminal handling encountered errors",
                            failures,
                        ));
                    }

                    settle_agent_turn(
                        &state.sessions,
                        run_result,
                        assistant_event_id,
                        session_id,
                        provider_workspace,
                        output_locale,
                        correction_target,
                        user_event_id,
                        content,
                        &mut active_turn_guard,
                    )
                })();
                let settled = match settled {
                    Err(error) if observation_diagnostic.is_some() => {
                        let mut primary = ErrorScope::named("agentTurnFailed").capture(error);
                        primary.handling_failed(observation_diagnostic.unwrap());
                        Err(primary.into())
                    }
                    other => other,
                };
                match &review_report {
                    Some(report) => report.finish(settled),
                    None => settled,
                }
            })?;
            if settled_turn.status == sdable_core::session::AgentTurnStatus::Completed
                && let Some(memory) = experience
            {
                let _ = super::exploration::delivered(&app, &result_session_id, memory).await;
            }
            stored_turn_result(&state, &result_session_id, settled_turn).await
        })),
    )
    .await;
    let result = protected
        .map_err(ErrorInput::from)
        .and_then(|result| result);
    let mut result = match result {
        Ok(value) => Ok(value),
        Err(error) => {
            let mut error = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
            active_turn_guard.retain_interruption(error.technical_detail.clone());
            error = receipt.diagnostic_batch(error).await;
            let handling = crate::response::unwind::sync(
                "agentTurnInterruption",
                std::panic::AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                    active_turn_guard.observe_interruption(&mut error)?;
                    Ok(())
                }),
            );
            match handling {
                Ok(Ok(())) => {}
                Ok(Err(handling)) => error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                ),
                Err(handling) => error.handling_failed(handling),
            }
            Err(error.into())
        }
    };
    agent_runtime::clear_turn_surface(&surface_session_id);
    if evidence_review.is_some() {
        let rejection = review_report
            .as_ref()
            .and_then(|report| report.unresolved_rejection());
        let failure = result.as_ref().err().cloned()
            .or_else(|| rejection.clone())
            .unwrap_or_else(|| ErrorScope::named("evidenceReviewResultMissing")
                .rejection("Reviewer ended without submitting a formal result through sdable_submit_evidence_review; chat text is not a review result").into());
        let settle_app = state.app_handle.clone();
        let settle_session = session.clone();
        let settle_turn = turn_id.clone();
        let handled =
            control_plane::blocking::run("Agent Turn review failure settlement", move || {
                super::evidence_review::settle_turn_failure(
                    &settle_app.state::<RegistryState>(),
                    &settle_session,
                    &settle_turn,
                    failure,
                    rejection,
                )
            })
            .await;
        if let Err(handling) = handled {
            result = Err(match result {
                Err(primary) => {
                    let mut primary = ErrorScope::named("agentTurnFailed").capture(primary);
                    primary.handling_failed(
                        ErrorScope::named("errorHandlingFailed").capture(handling),
                    );
                    primary.into()
                }
                Ok(_) => handling,
            });
        }
    }
    let finish_app = state.app_handle.clone();
    let finish_action = receipt.id().as_str().to_owned();
    if let Err(error) = control_plane::blocking::run("Agent Turn receipt settlement", move || {
        let state = finish_app.state::<RegistryState>();
        super::turn_action_receipts::finish_turn(&state, &active_turn_guard, &finish_action);
        drop(active_turn_guard);
        Ok(())
    })
    .await
    {
        control_plane::task_supervisor::report(
            &state.app_handle,
            ErrorScope::named("agentTurnFailed").capture(error),
        );
    }
    let continuation_app = state.app_handle.clone();
    let continuation_session = session.id.clone();
    if let Err(error) =
        control_plane::blocking::run("Subagent parent continuation recheck", move || {
            super::subagents::resume_pending_parent_deliveries(
                &continuation_app,
                &continuation_session,
                output_locale,
            )
        })
        .await
    {
        control_plane::task_supervisor::report(
            &state.app_handle,
            ErrorScope::named("errorHandlingFailed").capture(error),
        );
    }
    result
}

#[cfg(test)]
#[path = "failure_tests.rs"]
mod failure_tests;

mod cancellation;
pub use cancellation::{
    __cmd__cancel_agent_turn, __tauri_command_name_cancel_agent_turn, cancel_agent_turn,
};

#[cfg(test)]
#[path = "message_update_tests.rs"]
mod message_update_tests;
