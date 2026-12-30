use super::*;
use sdable_core::error::ErrorInput;
use tauri::Manager;

enum SessionAdmission {
    Discussion,
    Review(EvidenceReviewAdmission),
    Worker { coordinator: bool },
}

pub(super) struct EvidenceReviewAdmission {
    pub request: sdable_core::action::ready_request::ReadyRequest,
    pub input: sdable_core::evidence::review::ReviewInput,
    pub git: sdable_core::evidence::review::ReviewGitObservation,
}

pub(super) struct IntentSessionAdmission {
    pub session: sdable_core::session::AgentSession,
    pub created: bool,
    pub selection: Option<agents::intents::IntentSelection>,
}

#[derive(Clone)]
pub(super) struct FirstQueuedMessage {
    pub structured: Option<sdable_core::session::StructuredInput>,
    pub placement: Option<sdable_core::session::SessionPlacement>,
    pub turn_id: sdable_core::session::TurnId,
    pub content: String,
    pub images: Vec<String>,
    pub image_offsets: Vec<usize>,
    pub output_locale: String,
    pub permission_mode: String,
}

#[derive(Clone)]
struct FirstReplay {
    project: ProjectId,
    space: sdable_core::session::SessionSpace,
    subject: Option<sdable_core::session::SessionSubject>,
    context: Option<Vec<String>>,
    trigger: sdable_core::session::AgentTrigger,
    adapter: Option<String>,
    model: Option<String>,
    reasoning: Option<String>,
    tier: Option<String>,
    command: String,
    first: FirstQueuedMessage,
}

impl FirstReplay {
    async fn observe(
        &self,
        app: &tauri::AppHandle,
    ) -> Result<Option<IntentSessionAdmission>, ErrorInput> {
        let app = app.clone();
        let replay = self.clone();
        control_plane::blocking::run("First message replay observation", move || {
            let state = app.state::<RegistryState>();
            let sessions = state.sessions.read_scope(
                &replay.project,
                &sdable_core::session::SessionReadScope::FirstMessageAdmission {
                    command: replay.command.clone(),
                    source: None,
                },
            )?;
            Ok(replay
                .find(&sessions)?
                .map(|result| IntentSessionAdmission {
                    session: result.session,
                    created: result.created,
                    selection: None,
                }))
        })
        .await
    }

    fn find(
        &self,
        sessions: &sdable_core::session::SessionStore,
    ) -> Result<Option<sdable_core::session_controller::EnsuredSession>, ErrorInput> {
        let Some(session) = sessions.session_for_open_command(&self.command) else {
            return Ok(None);
        };
        sessions
            .verify_session_placement(&self.command, &session.id, self.first.placement.as_ref())
            .map_err(ErrorInput::source)?;
        if session.project_id != self.project
            || session.session_space != Some(self.space)
            || session.subject != self.subject
            || session.trigger != Some(self.trigger)
            || self.context.as_ref().is_some_and(|ids| {
                ids.iter()
                    .map(String::as_str)
                    .ne(session.context_change_ids.iter().map(|id| id.as_str()))
            })
            || self
                .adapter
                .as_ref()
                .is_some_and(|value| value != &session.adapter)
        {
            return Err(
                "First message identity already belongs to a different Session input".into(),
            );
        }
        let queued = sessions
            .queued_message(&session.id, &self.first.turn_id)
            .ok_or("First message identity has no matching queue record")?;
        let original = &queued.original_input;
        if !same_explicit_selection(
            original,
            self.model.as_deref(),
            self.reasoning.as_deref(),
            self.tier.as_deref(),
        ) {
            return Err(
                "First message identity already belongs to a different model selection".into(),
            );
        }
        let input = sdable_core::session::QueuedMessageInput {
            content: self.first.content.clone(),
            images: self.first.images.clone(),
            image_offsets: self.first.image_offsets.clone(),
            output_locale: self.first.output_locale.clone(),
            permission_mode: self.first.permission_mode.clone(),
            ..original.clone()
        };
        if queued.structured != self.first.structured || !queued.matches_original_input(&input)? {
            return Err("Message identity already belongs to different input".into());
        }
        Ok(Some(sdable_core::session_controller::EnsuredSession {
            session,
            created: false,
        }))
    }
}

fn same_explicit_selection(
    original: &sdable_core::session::QueuedMessageInput,
    model: Option<&str>,
    reasoning: Option<&str>,
    tier: Option<&str>,
) -> bool {
    !model.is_some_and(|value| value != original.model)
        && !(model.is_some()
            && (reasoning != original.reasoning_effort.as_deref()
                || tier != original.service_tier.as_deref()))
        && !reasoning.is_some_and(|value| Some(value) != original.reasoning_effort.as_deref())
        && !tier.is_some_and(|value| Some(value) != original.service_tier.as_deref())
}

pub(super) async fn ensure_evidence_review_session(
    state: State<'_, RegistryState>,
    admission: EvidenceReviewAdmission,
) -> Result<IntentSessionAdmission, ErrorInput> {
    let input = &admission.input;
    let read_app = state.app_handle.clone();
    let read_project = input.project_id.clone();
    let read_change = input.change_id.clone();
    let request_id = admission.request.request_id.clone();
    let review = control_plane::blocking::run("Evidence review observation", move || {
        read_app
            .state::<RegistryState>()
            .change
            .evidence_for_change(&read_project, &read_change)
            .map(|snapshot| snapshot.review_for_ready_request(&request_id).cloned())
    })
    .await?;
    if let Some(review) = review {
        if !review.input.same_semantic_input(input)
            || review.execution_id != admission.request.execution_id
        {
            return Err("Ready request already has a different review input".into());
        }
        let app = state.app_handle.clone();
        let review_session = review.session_id.clone();
        let session = control_plane::blocking::run("Committed reviewer Session read", move || {
            let state = app.state::<RegistryState>();
            state
                .sessions
                .read_session(&review_session)?
                .session(&review_session)
                .ok_or_else(|| ErrorInput::message("Committed reviewer Session is unavailable"))
        })
        .await?;
        return Ok(IntentSessionAdmission {
            session,
            created: false,
            selection: None,
        });
    }
    ensure_intent_session(
        state,
        input.project_id.as_str().into(),
        sdable_core::session::SessionSpace::Changes,
        Some(sdable_core::session::SessionSubject::Change {
            change_id: input.change_id.clone(),
        }),
        Some(Vec::new()),
        sdable_core::session::AgentTrigger::EvidenceReview,
        None,
        None,
        None,
        None,
        format!("{}:evidence-review", admission.request.request_id),
        SessionAdmission::Review(admission),
        None,
    )
    .await
}

pub(super) async fn ensure_work_round_worker_session(
    state: State<'_, RegistryState>,
    change: &sdable_core::authority::ChangeRecord,
    trigger: sdable_core::session::AgentTrigger,
    command_id: String,
    coordinator: bool,
) -> Result<IntentSessionAdmission, ErrorInput> {
    ensure_intent_session(
        state,
        change.project_id.as_str().into(),
        sdable_core::session::SessionSpace::Changes,
        Some(sdable_core::session::SessionSubject::Change {
            change_id: change.id.clone(),
        }),
        None,
        trigger,
        None,
        None,
        None,
        None,
        command_id,
        SessionAdmission::Worker { coordinator },
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn ensure_intent_agent_session(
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
    command_id: String,
) -> Result<IntentSessionAdmission, ErrorInput> {
    ensure_intent_session(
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
        command_id,
        SessionAdmission::Discussion,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn ensure_session_with_first_message(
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
    command_id: String,
    first: FirstQueuedMessage,
) -> Result<IntentSessionAdmission, ErrorInput> {
    ensure_intent_session(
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
        command_id,
        SessionAdmission::Discussion,
        Some(first),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
fn admit_prepared_intent_session(
    state: &RegistryState,
    project_id: ProjectId,
    target: Result<sdable_core::session_controller::SessionTarget, ErrorInput>,
    trigger: sdable_core::session::AgentTrigger,
    command_id: String,
    admission: SessionAdmission,
    first: Option<FirstQueuedMessage>,
    replay: Option<FirstReplay>,
    prepared: Result<
        (
            agents::intents::IntentSelection,
            crate::config_store::ConfigurationView<agents::intents::AgentIntentConfiguration>,
        ),
        ErrorInput,
    >,
) -> Result<IntentSessionAdmission, ErrorInput> {
    let review = match &admission {
        SessionAdmission::Review(review) => Some(review),
        _ => None,
    };
    let registry = if matches!(admission, SessionAdmission::Worker { coordinator: true }) {
        Some(
            state
                .execution_registry
                .lock()
                .map_err(|_| "execution registry lock poisoned")?,
        )
    } else {
        None
    };
    let scope = if let Some(first) = &first {
        sdable_core::session::SessionReadScope::FirstMessageAdmission {
            command: command_id.clone(),
            source: first
                .placement
                .as_ref()
                .map(|placement| placement.source().clone()),
        }
    } else if let Some(review) = review
        && let (Some(requester), Some(turn)) = (
            &review.request.requester_session_id,
            &review.request.requester_turn_id,
        )
    {
        sdable_core::session::SessionReadScope::ReviewAdmission {
            command: command_id.clone(),
            requester: requester.clone(),
            turn: turn.clone(),
        }
    } else {
        sdable_core::session::SessionReadScope::Admission {
            command: command_id.clone(),
            requester: review
                .as_ref()
                .and_then(|review| review.request.requester_session_id.clone()),
        }
    };
    let changed_rounds = &mut Vec::new();
    let admitted = state
        .sessions
        .with_scope_owned(&project_id, &scope, |sessions| {
            if let Some(replay) = replay.as_ref() {
                if let Some(result) = replay.find(&sessions)? {
                    return Ok(IntentSessionAdmission {
                        session: result.session,
                        created: result.created,
                        selection: None,
                    });
                }
            }
            let mut target = target?;
            let (selection, basis) = prepared?;
            target.adapter = selection.agent.clone();
            let intent_guard = state.agent_intents.verified()?;
            if intent_guard.view() != basis {
                return Err("Agent intent changed before Session binding; retry".into());
            }
            let model_selection_command = format!("{command_id}:model-selection");
            crate::commands::agent_intents::revalidate_start(state, &selection, trigger.intent())?;
            let mut next = sessions.clone();
            let ensured = sdable_core::session_controller::SessionController::new(&mut next)
                .ensure_session(target, command_id.clone())
                .map_err(ErrorInput::source)?;
            let created = ensured.created;
            if created {
                next.bind_intent(&ensured.session.id, trigger)
                    .map_err(sdable_core::error::ErrorInput::message)?;
            }
            let mut selected = if created {
                next.record_model_selection(
                    &ensured.session.id,
                    model_selection_command,
                    ensured.session.revision,
                    selection.model.clone(),
                    selection.reasoning_effort.clone(),
                    selection.service_tier.clone(),
                )
                .map_err(ErrorInput::source)?
            } else {
                ensured.session
            };
            if let Some(first) = first {
                if let Some(placement) = first.placement.as_ref() {
                    next.place_new_session(&command_id, &selected.id, placement)
                        .map_err(ErrorInput::source)?;
                }
                let snapshot = intent_guard
                    .turn_snapshot(&selected)
                    .map_err(ErrorInput::message)?;
                let stopped = state
                    .sessions
                    .first_message_stopped(&project_id, &first.turn_id);
                next.enqueue_with_blocks(
                    &selected.id,
                    first.turn_id,
                    sdable_core::session::QueuedMessageInput {
                        intent_snapshot: Some(snapshot),
                        model: selected.model.clone().unwrap_or_default(),
                        reasoning_effort: selected.reasoning_effort.clone(),
                        service_tier: selected.service_tier.clone(),
                        content: first.content,
                        images: first.images,
                        image_offsets: first.image_offsets,
                        output_locale: first.output_locale,
                        permission_mode: first.permission_mode,
                    },
                    first.structured,
                )?;
                if stopped {
                    next.pause_message_queue(&selected.id, None);
                }
                selected = next
                    .session(&selected.id)
                    .ok_or("Missing newly queued Session")?;
            }
            match &admission {
                SessionAdmission::Review(review) => {
                    state
                        .change
                        .authority
                        .write_owned(&project_id, |authority| {
                            authority.admit_evidence_review_with_git(
                                &review.request,
                                sessions,
                                &next,
                                &selected.id,
                                &review.input,
                                Some(&review.git),
                            )
                        })?;
                    sessions.adopt_committed(next)?;
                }
                SessionAdmission::Worker { coordinator } => {
                    let permission = selection
                        .managed_execution_permission
                        .ok_or("Execution Session has no resolved managed execution permission")?;
                    super::implement_change_execution::validate_managed_execution_permission(
                        state,
                        &selected.adapter,
                        permission,
                    )?;
                    let change_id = selected
                        .change_id()
                        .ok_or("Worker Session requires a Change")?;
                    *changed_rounds =
                        state
                            .change
                            .authority
                            .write_owned(&project_id, |authority| {
                                if *coordinator {
                                    super::work_round::admission::require_playing(
                                        authority.read_workflow_control(&project_id, change_id)?,
                                    )?;
                                }
                                authority.admit_work_round_worker(
                                    &project_id,
                                    sessions,
                                    &next,
                                    &selected.id,
                                    *coordinator,
                                    super::work_round::worker_binding_time(),
                                )
                            })?;
                    sessions.adopt_committed(next)?;
                }
                SessionAdmission::Discussion => sessions.persist(next)?,
            }
            drop(intent_guard);
            Ok(IntentSessionAdmission {
                session: selected,
                created,
                selection: Some(selection),
            })
        })?;
    drop(registry);
    if let Some(change_id) = admitted.session.change_id() {
        if !changed_rounds.is_empty() {
            super::work_round::publish_round_change(
                state,
                &project_id,
                change_id,
                changed_rounds,
                Some(&admitted.session.id),
            );
        } else if review.is_some() {
            emit_change_resource_projection_invalidation(state, &project_id, change_id);
            state.publish_change_summaries(&project_id, std::slice::from_ref(change_id));
        }
    }
    Ok(admitted)
}

#[allow(clippy::too_many_arguments)]
async fn ensure_intent_session(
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
    command_id: String,
    admission: SessionAdmission,
    first: Option<FirstQueuedMessage>,
) -> Result<IntentSessionAdmission, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    trigger
        .validate_scope(session_space, subject.as_ref())
        .map_err(sdable_core::error::ErrorInput::message)?;
    if first.is_none() {
        ensure_registered_project(&state, &project_id)?;
    }
    let replay = first.as_ref().map(|first| FirstReplay {
        project: project_id.clone(),
        space: session_space,
        subject: subject.clone(),
        context: context_change_ids.clone(),
        trigger,
        adapter: adapter.clone(),
        model: model.clone(),
        reasoning: reasoning_effort.clone(),
        tier: service_tier.clone(),
        command: command_id.clone(),
        first: first.clone(),
    });
    let selection = super::agent_intents::start_candidates(
        &state,
        trigger.intent(),
        adapter,
        model,
        reasoning_effort,
        service_tier,
    );
    let defer_connection = first.is_some()
        && !selection
            .as_ref()
            .is_ok_and(super::agent_intents::IntentStart::needs_connection_to_choose);
    if !defer_connection
        && let Some(replay) = replay.as_ref()
        && let Some(result) = replay.observe(&state.app_handle).await?
    {
        return Ok(result);
    }
    let change_id = subject
        .as_ref()
        .and_then(sdable_core::session::SessionSubject::change_id)
        .cloned();
    let start = if first.is_some() {
        super::command_support::begin_queued_session_start(&state, &project_id, change_id.as_ref())
            .await
    } else {
        begin_scoped_execution_start(&state, &project_id, change_id.as_ref()).await
    };
    let start = match start {
        Ok(guard) => guard,
        Err(error) => {
            if defer_connection
                && let Some(replay) = replay.as_ref()
                && let Some(result) = replay.observe(&state.app_handle).await?
            {
                return Ok(result);
            }
            return Err(error);
        }
    };
    let target_app = state.app_handle.clone();
    let target_project = project_id.clone();
    let target = control_plane::blocking::run("Intent Session target", move || {
        Ok(read_session_target(
            &target_app.state::<RegistryState>(),
            target_project,
            session_space,
            subject,
            context_change_ids,
        ))
    })
    .await?;
    let target = if defer_connection {
        target
    } else {
        Ok(target?)
    };
    let prepared = match selection {
        Ok(selection) => selection.prepare(&state, defer_connection).await,
        Err(error) => Err(error),
    };
    let prepared = if defer_connection {
        prepared
    } else {
        Ok(prepared?)
    };
    let admission_app = state.app_handle.clone();
    control_plane::blocking::run("Intent Session admission", move || {
        let _start = start;
        admit_prepared_intent_session(
            &admission_app.state::<RegistryState>(),
            project_id,
            target,
            trigger,
            command_id,
            admission,
            first,
            replay,
            prepared,
        )
    })
    .await
}

pub(super) fn read_session_target(
    state: &RegistryState,
    project_id: ProjectId,
    session_space: sdable_core::session::SessionSpace,
    mut subject: Option<sdable_core::session::SessionSubject>,
    context_change_ids: Option<Vec<String>>,
) -> Result<sdable_core::session_controller::SessionTarget, ErrorInput> {
    let change_id = subject
        .as_ref()
        .and_then(sdable_core::session::SessionSubject::change_id);
    let (created_stage, attempt_id, inherited_context_ids) = if let Some(change_id) = change_id {
        state
            .change
            .authority
            .read_owned(&project_id, |repository| {
                let authority = repository.change_snapshot(&project_id, change_id)?;
                let change = authority
                    .changes()
                    .find(|record| &record.id == change_id)
                    .ok_or_else(|| {
                        sdable_core::authority::AuthorityError::ChangeNotFound(change_id.clone())
                    })?;
                if matches!(
                    change.stage,
                    sdable_core::authority::Stage::Done | sdable_core::authority::Stage::Cancelled
                ) || authority.pending_cleanup(change_id).is_some()
                    || authority
                        .accept_progress(change_id)
                        .is_some_and(|progress| {
                            !progress.done
                                && (!progress.failed || progress.integration_effects_complete())
                        })
                {
                    return Err(
                        "Change is terminal or finalizing; no new bound Session can be created"
                            .into(),
                    );
                }
                Ok((
                    Some(change.stage),
                    change.attempt_id.clone(),
                    change.context_change_ids.clone(),
                ))
            })?
    } else {
        (None, None, Vec::new())
    };
    let context_change_ids = context_change_ids
        .map(|ids| {
            ids.into_iter()
                .map(sdable_core::authority::ChangeId::from)
                .collect()
        })
        .unwrap_or(inherited_context_ids);
    if session_space != sdable_core::session::SessionSpace::Changes
        && !context_change_ids.is_empty()
    {
        return Err("Only Changes sessions can carry Change context".into());
    }
    if context_change_ids.len() > sdable_core::session_context::CONTEXT_CHANGE_LIMIT {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "at most {} context Changes are allowed",
            sdable_core::session_context::CONTEXT_CHANGE_LIMIT
        )));
    }
    if !context_change_ids.is_empty() {
        state
            .change
            .authority
            .read_owned(&project_id, |repository| {
                repository
                    .validate_session_changes(&project_id, change_id, &context_change_ids)
                    .map_err(ErrorInput::from)
            })?;
    }
    if let Some(sdable_core::session::SessionSubject::Principle { key }) = subject.as_mut() {
        *key = state
            .change
            .behavior
            .snapshot(&project_id)?
            .applicable_to(&project_id)
            .into_iter()
            .find(|principle| principle.matches_key(key))
            .map(|principle| principle.key)
            .ok_or_else(|| ErrorInput::message("Session target Principle is unavailable"))?;
    }
    if let Some(sdable_core::session::SessionSubject::Spec { key }) = subject.as_ref() {
        let source = workspace_resolution::registered_project_source(state, &project_id)?;
        super::session_context_materials::specs::require_spec_target(&source, key)?;
    }
    Ok(sdable_core::session_controller::SessionTarget {
        project_id,
        session_space,
        subject,
        context_change_ids,
        created_stage,
        attempt_id,
        adapter: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_replay_uses_recorded_input_and_rejects_same_id_conflicts() {
        use sdable_core::session::{
            AgentIntent, AgentTrigger, IntentPromptSnapshot, QueuedMessageInput, SessionSpace,
            SessionStore, TurnId,
        };
        let project = ProjectId::from("p".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        store
            .bind_intent(&session.id, AgentTrigger::ChangesNewSession)
            .unwrap();
        let turn = TurnId::from("first".to_owned());
        store
            .enqueue_message(
                &session.id,
                turn.clone(),
                QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: Some(IntentPromptSnapshot {
                        intent: AgentIntent::Discuss,
                        configuration_revision: 1,
                        prompt: "original".into(),
                        subagent_model_preference: None,
                    }),
                    model: "old-model".into(),
                    reasoning_effort: Some("high".into()),
                    service_tier: None,
                    content: "hello".into(),
                    images: vec!["image".into()],
                    output_locale: "en-US".into(),
                    permission_mode: "requestApproval".into(),
                },
            )
            .unwrap();
        let mut request = FirstReplay {
            project,
            space: SessionSpace::Changes,
            subject: None,
            context: None,
            trigger: AgentTrigger::ChangesNewSession,
            adapter: None,
            model: None,
            reasoning: None,
            tier: None,
            command: "open".into(),
            first: FirstQueuedMessage {
                structured: None,
                placement: None,
                image_offsets: Vec::new(),
                turn_id: turn,
                content: "hello".into(),
                images: vec!["image".into()],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        };
        assert_eq!(
            request.find(&store).unwrap().unwrap().session.id,
            session.id
        );
        request.model = Some("new-model".into());
        assert!(request.find(&store).is_err());
        request.model = None;
        request.first.content = "changed".into();
        assert!(request.find(&store).is_err());
    }
    #[test]
    fn replay_retains_original_implicit_selection_and_rejects_changed_explicit_values() {
        let original = sdable_core::session::QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: None,
            model: "old-model".into(),
            reasoning_effort: Some("high".into()),
            service_tier: None,
            content: "hello".into(),
            images: vec![],
            output_locale: "en-US".into(),
            permission_mode: "requestApproval".into(),
        };
        assert!(same_explicit_selection(&original, None, None, None));
        assert!(same_explicit_selection(
            &original,
            Some("old-model"),
            Some("high"),
            None
        ));
        assert!(!same_explicit_selection(
            &original,
            Some("new-model"),
            Some("high"),
            None
        ));
        assert!(!same_explicit_selection(
            &original,
            Some("old-model"),
            None,
            None
        ));
    }
}
