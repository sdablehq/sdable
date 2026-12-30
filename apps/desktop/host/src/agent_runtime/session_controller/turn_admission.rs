use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{TurnBeginCommand, TurnLifecycleCommand};

impl SessionController {
    pub(in crate::agent_runtime) fn warmup_if_idle<T>(
        &self,
        adapter: &str,
        action: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let turns = match self.active_turns.try_lock() {
            Ok(turns) => turns,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(_) => return Err("active turn lock poisoned".into()),
        };
        if turns.values().any(|turn| turn.adapter == adapter) {
            return Ok(None);
        }
        action().map(Some)
    }

    pub fn register_turn(
        self: &Arc<Self>,
        key: String,
        project_id: ProjectId,
        session_id: SessionId,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
        permission_mode: Option<String>,
        turn_id: sdable_core::session::TurnId,
        input_fingerprint: String,
        event_id: String,
        cancel: mpsc::Sender<()>,
    ) -> Result<SessionTurnGuard, ErrorInput> {
        self.register_turn_with_human_event(
            key,
            project_id,
            session_id,
            model,
            reasoning_effort,
            service_tier,
            permission_mode,
            turn_id,
            input_fingerprint,
            event_id,
            None,
            None,
            cancel,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_turn_with_human_event(
        self: &Arc<Self>,
        key: String,
        project_id: ProjectId,
        session_id: SessionId,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
        permission_mode: Option<String>,
        turn_id: sdable_core::session::TurnId,
        input_fingerprint: String,
        event_id: String,
        human_event: Option<SessionEvent>,
        intent_snapshot: Option<sdable_core::session::IntentPromptSnapshot>,
        cancel: mpsc::Sender<()>,
    ) -> Result<SessionTurnGuard, ErrorInput> {
        self.register_turn_with_review_event(
            key,
            project_id,
            session_id,
            model,
            reasoning_effort,
            service_tier,
            permission_mode,
            turn_id,
            input_fingerprint,
            event_id,
            human_event,
            intent_snapshot,
            cancel,
            || Ok(()),
            None,
            None,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn register_turn_with_review_event(
        self: &Arc<Self>,
        key: String,
        project_id: ProjectId,
        session_id: SessionId,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
        permission_mode: Option<String>,
        turn_id: sdable_core::session::TurnId,
        input_fingerprint: String,
        event_id: String,
        human_event: Option<SessionEvent>,
        intent_snapshot: Option<sdable_core::session::IntentPromptSnapshot>,
        cancel: mpsc::Sender<()>,
        require_admission: impl FnOnce() -> Result<(), ErrorInput>,
        review: Option<(
            sdable_core::session::QueuedMessageInput,
            &mut dyn FnMut(
                &sdable_core::session::SessionStore,
                &sdable_core::session::SessionStore,
            ) -> Result<(), ErrorInput>,
        )>,
        automatic_commit: Option<
            &mut dyn FnMut(
                &sdable_core::session::SessionStore,
                &sdable_core::session::SessionStore,
            ) -> Result<(), ErrorInput>,
        >,
        capture_snapshot: bool,
    ) -> Result<SessionTurnGuard, ErrorInput> {
        self.enter_history_turn(session_id.as_str())?;
        if let Err(error) = require_admission() {
            self.leave_history_turn(session_id.as_str());
            return Err(error);
        }
        let mut turns = match self.active_turns.lock() {
            Ok(turns) => turns,
            Err(poisoned) => {
                drop(poisoned);
                self.leave_history_turn(session_id.as_str());
                return Err("Session Controller turn lock poisoned".into());
            }
        };
        if turns.contains_key(&key) || turns.values().any(|turn| turn.session_id == session_id) {
            drop(turns);
            self.leave_history_turn(session_id.as_str());
            return Err("This Agent session already has an active turn".into());
        }
        let mut started_at_ms = now_ms();
        let mut admitted_adapter = None;
        let mut prepare = |store: &mut sdable_core::session::SessionStore| {
            let source = store.session(&session_id).ok_or_else(|| {
                sdable_core::session::SessionError::SessionNotFound(session_id.clone())
            })?;
            if source.project_id != project_id {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            self.runtime.warmup.cancel(&source.adapter);
            admitted_adapter = Some(source.adapter.clone());
            let accepted = self.turn_authority.apply(
                store,
                TurnLifecycleCommand::Begin(TurnBeginCommand {
                    turn_id: turn_id.clone(),
                    session_id: session_id.clone(),
                    model: model.clone(),
                    reasoning_effort: reasoning_effort.clone(),
                    service_tier: service_tier.clone(),
                    permission_mode: permission_mode.clone(),
                    input_fingerprint: input_fingerprint.clone(),
                    event_id: event_id.clone(),
                    started_at_ms,
                }),
            )?;
            started_at_ms = accepted.started_at_ms;
            if let Some(snapshot) = intent_snapshot.clone() {
                store
                    .bind_turn_intent(&turn_id, snapshot)
                    .map_err(|_| sdable_core::session::SessionError::InvalidSessionTransition)?;
            }
            if let Some(event) = human_event.as_ref() {
                let kind = match event.kind {
                    SessionEventKind::UserMessage => {
                        sdable_core::session::SessionAnchorKind::UserMessage
                    }
                    SessionEventKind::HumanCommand | SessionEventKind::SystemNotice => {
                        sdable_core::session::SessionAnchorKind::HumanCommand
                    }
                    _ => return Err(sdable_core::session::SessionError::InvalidSessionTransition),
                };
                let session_title = (source.trigger
                    == Some(sdable_core::session::AgentTrigger::RefinePlan)
                    && event.source == Some(sdable_core::session::SessionMessageSource::Sdable))
                .then(|| {
                    event
                        .parts
                        .iter()
                        .find(|part| part.id == format!("{}:human", event.event_id))
                })
                .flatten()
                .map(|part| format!("{} | {}", event.content, part.text));
                store.admit_human_anchor(
                    &session_id,
                    &turn_id,
                    &event.event_id,
                    kind,
                    event
                        .source
                        .unwrap_or(sdable_core::session::SessionMessageSource::Sdable),
                    session_title.as_deref().unwrap_or(&event.content),
                )?;
                store.stage_visible_message(
                    &session_id,
                    sdable_core::session::HistoryEntry::new(event.clone()),
                )?;
            }
            if key == turn_id.as_str() && self.first_message_stopped(&project_id, &turn_id) {
                self.turn_authority.apply(
                    store,
                    TurnLifecycleCommand::Cancelling {
                        turn_id: turn_id.clone(),
                    },
                )?;
            }
            Ok(())
        };
        let admission = if let Some((input, commit)) = review {
            self.with_scope_owned(
                &project_id,
                &sdable_core::session::SessionReadScope::Project,
                |sessions| {
                    let mut next = (*sessions).clone();
                    next.enqueue_review_continuation(&session_id, turn_id.clone(), input)?;
                    if next
                        .claim_queued_message(&session_id)?
                        .is_none_or(|message| message.turn_id != turn_id)
                    {
                        return Err("Reviewer has another pending or unsettled message".into());
                    }
                    prepare(&mut next).map_err(ErrorInput::source)?;
                    commit(sessions, &next)?;
                    sessions.adopt_committed(next)?;
                    Ok((
                        sessions.continuation()?,
                        capture_snapshot.then(|| (**sessions).clone()),
                    ))
                },
            )
        } else {
            self.with_family_owned(&session_id, |guard| {
                let mut next = guard.clone();
                prepare(&mut next).map_err(ErrorInput::source)?;
                if let Some(commit) = automatic_commit {
                    commit(guard, &next)?;
                    guard.adopt_committed(next)?;
                } else {
                    guard.persist(next)?;
                }
                Ok((
                    guard.continuation()?,
                    capture_snapshot.then(|| (**guard).clone()),
                ))
            })
        };
        let (continuation, admitted_snapshot) = match admission {
            Ok(admission) => admission,
            Err(error) => {
                drop(turns);
                self.leave_history_turn(session_id.as_str());
                return Err(error);
            }
        };
        if let Some(event) = human_event {
            if let Err(error) = self.history.append_input(session_id.as_str(), event) {
                drop(turns);
                self.leave_history_turn(session_id.as_str());
                return Err(error);
            }
        }
        let history_session_id = session_id.as_str().to_owned();
        let worker_count = Arc::new(AtomicUsize::new(0));
        turns.insert(
            key.clone(),
            ActiveSessionTurn {
                project_id: project_id.clone(),
                adapter: admitted_adapter.expect("accepted Turn has a Session adapter"),
                continuation: continuation.clone(),
                session_id,
                event_id,
                turn_id: turn_id.clone(),
                cancel: TurnCancellation {
                    sender: cancel,
                    revoked: Arc::new(AtomicBool::new(false)),
                },
                workspace: None,
                worker_count: Arc::clone(&worker_count),
            },
        );
        Ok(SessionTurnGuard {
            admitted_snapshot,
            controller: Arc::clone(self),
            key,
            session_id: history_session_id,
            project_id,
            continuation,
            turn_id,
            started_at_ms,
            terminal: false,
            interruption_reason: None,
            dispatch_started: Arc::new(AtomicBool::new(false)),
            worker_count,
        })
    }
}

#[cfg(test)]
mod tests;
