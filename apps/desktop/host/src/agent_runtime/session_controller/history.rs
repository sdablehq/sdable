use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionMessagePart;

#[derive(Default)]
pub(super) struct HistoryCache {
    sessions: Mutex<BTreeMap<String, Arc<SessionHistory>>>,
}

#[derive(Default)]
struct SessionHistory {
    state: Mutex<HistoryState>,
    changed: std::sync::Condvar,
    local_reader: Mutex<()>,
}

impl SessionHistory {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HistoryState>, ErrorInput> {
        self.state
            .lock()
            .map_err(|_| "Agent history cache lock poisoned".into())
    }
}

struct HistoryState {
    local_checked: bool,
    earlier: usize,
    // A recovered native page can still have a continuation beyond the local prefix.
    after_local: Option<String>,
    local_ids: BTreeSet<String>,
    checkpoint: Option<(String, Instant, usize)>,
    provider_session_id: Option<String>,
    workspace: Option<String>,
    generation: u64,
    messages: Arc<Vec<SessionEvent>>,
    message_revisions: BTreeMap<String, u64>,
    part_revisions: BTreeMap<(String, String), u64>,
    steering_boundaries: BTreeMap<String, crate::AgentSteeringBoundary>,
    unverified_input_position_ids: BTreeSet<String>,
    matched_input_turn_ids: BTreeSet<String>,
    context_preparation: Option<crate::AgentMessageContextPreparation>,
    internal_retry: Option<crate::AgentMessageInternalRetry>,
    status: crate::AgentHistoryStatus,
    error: Option<crate::response::AppResponse>,
    attempted: bool,
    loading: bool,
    native_windows: BTreeMap<String, native_pages::NativeWindow>,
    native_loading: BTreeSet<String>,
    native_failures: BTreeMap<String, ErrorInput>,
    turn_active: bool,
    last_used: Option<Instant>,
}

impl Default for HistoryState {
    fn default() -> Self {
        Self {
            local_checked: false,
            earlier: 0,
            after_local: None,
            local_ids: BTreeSet::new(),
            checkpoint: None,
            provider_session_id: None,
            workspace: None,
            generation: 1,
            messages: Arc::new(Vec::new()),
            message_revisions: BTreeMap::new(),
            part_revisions: BTreeMap::new(),
            steering_boundaries: BTreeMap::new(),
            unverified_input_position_ids: BTreeSet::new(),
            matched_input_turn_ids: BTreeSet::new(),
            context_preparation: None,
            internal_retry: None,
            status: crate::AgentHistoryStatus::NotStarted,
            error: None,
            attempted: false,
            loading: false,
            native_windows: BTreeMap::new(),
            native_loading: BTreeSet::new(),
            native_failures: BTreeMap::new(),
            turn_active: false,
            last_used: None,
        }
    }
}

impl HistoryCache {
    fn session(&self, session_id: &str) -> Result<Arc<SessionHistory>, ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Agent history cache lock poisoned")?;
        if let Some(session) = sessions.get(session_id) {
            return Ok(Arc::clone(session));
        }
        Ok(Arc::clone(
            sessions.entry(session_id.to_owned()).or_default(),
        ))
    }

    pub(super) fn cached_read(&self, session_id: &str, retry: bool) -> Result<bool, ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        Ok(!state.loading && (state.turn_active || state.attempted && !retry))
    }

    pub(super) fn needs_provider_read(
        &self,
        session_id: &str,
        cursor: Option<&str>,
        retry: bool,
    ) -> Result<bool, ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        if state.turn_active {
            return Ok(false);
        }
        if state.loading {
            return Ok(true);
        }
        if cursor.is_some_and(|cursor| page::is_local_cursor(&state, cursor)) {
            return Ok(false);
        }
        if !retry {
            if cursor.is_none() && state.attempted {
                return Ok(false);
            }
            let request_key = native_pages::key(cursor);
            if state.native_windows.contains_key(&request_key)
                || state.native_failures.contains_key(&request_key)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn with_idle<T>(
        &self,
        session_id: &str,
        inspect: impl FnOnce(Option<Instant>) -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        if state.loading || state.turn_active {
            return Ok(None);
        }
        inspect(state.last_used).map(Some)
    }

    fn clear_preparation(state: &mut HistoryState, event_id: Option<&str>) {
        if state
            .context_preparation
            .as_ref()
            .is_some_and(|hint| event_id.is_none_or(|event_id| hint.event_id == event_id))
        {
            let hint = state
                .context_preparation
                .take()
                .expect("checked current hint");
            let revision = *state.message_revisions.get(&hint.event_id).unwrap_or(&0);
            let part_ids: Vec<String> = state
                .messages
                .iter()
                .find(|event| event.event_id == hint.event_id)
                .map(|event| event.parts.iter().map(|part| part.id.clone()).collect())
                .unwrap_or_default();
            for part_id in part_ids {
                state
                    .part_revisions
                    .entry((hint.event_id.clone(), part_id))
                    .or_insert(revision);
            }
            *state.message_revisions.entry(hint.event_id).or_default() += 1;
        }
    }

    fn clear_internal_retry(state: &mut HistoryState, event_id: Option<&str>) {
        if state
            .internal_retry
            .as_ref()
            .is_some_and(|hint| event_id.is_none_or(|event_id| hint.event_id == event_id))
        {
            let hint = state
                .internal_retry
                .take()
                .expect("checked current retry hint");
            *state.message_revisions.entry(hint.event_id).or_default() += 1;
        }
    }

    fn bind(state: &mut HistoryState, provider_session_id: &str, workspace: &str) {
        if state
            .provider_session_id
            .as_deref()
            .is_some_and(|id| id != provider_session_id)
            || state
                .workspace
                .as_deref()
                .is_some_and(|path| path != workspace)
        {
            Arc::make_mut(&mut state.messages).clear();
            state.earlier = 0;
            state.after_local = None;
            state.local_ids.clear();
            state.local_checked = false;
            state.message_revisions.clear();
            state.part_revisions.clear();
            state.steering_boundaries.clear();
            state.unverified_input_position_ids.clear();
            state.matched_input_turn_ids.clear();
            state.native_windows.clear();
            state.native_loading.clear();
            state.loading = false;
            state.native_failures.clear();
            state.context_preparation = None;
            state.internal_retry = None;
            state.generation += 1;
            state.attempted = false;
            state.status = crate::AgentHistoryStatus::NotStarted;
            state.error = None;
        }
        state.provider_session_id = Some(provider_session_id.to_owned());
        state.workspace = Some(workspace.to_owned());
    }

    pub(super) fn try_begin_load(
        &self,
        session_id: &str,
        provider_session_id: &str,
        workspace: &str,
        retry: bool,
        joined_in_flight: bool,
    ) -> Result<Option<bool>, ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        if state.loading {
            return Ok(None);
        }
        if state.turn_active {
            return Ok(Some(false));
        }
        Self::bind(state, provider_session_id, workspace);
        if joined_in_flight || state.attempted && !retry {
            return Ok(Some(false));
        }
        state.loading = true;
        Ok(Some(true))
    }

    fn wait_for_load(
        &self,
        session_id: &str,
        deadline: std::time::Instant,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut state = session.lock()?;
        while state.loading {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err("Agent history read is still in progress".into());
            }
            let (next, _) = session
                .changed
                .wait_timeout(state, remaining)
                .map_err(|_| "Agent history cache lock poisoned")?;
            state = next;
        }
        Ok(())
    }

    pub(super) fn enter_turn(&self, session_id: &str) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut state = session.lock()?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            if !state.loading {
                if state.turn_active {
                    return Err("Agent Session already has an active Turn".into());
                }
                Self::clear_preparation(&mut state, None);
                state.turn_active = true;
                return Ok(());
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err("Agent history read has not finished; retry the Turn".into());
            }
            let (next, _) = session
                .changed
                .wait_timeout(state, remaining)
                .map_err(|_| "Agent history cache lock poisoned")?;
            state = next;
        }
    }

    pub(super) fn leave_turn(&self, session_id: &str) {
        if let Ok(session) = self.session(session_id)
            && let Ok(mut state) = session.lock()
        {
            Self::clear_preparation(&mut state, None);
            Self::clear_internal_retry(&mut state, None);
            state.turn_active = false;
            state.checkpoint = None;
            session.changed.notify_all();
        }
    }

    pub(super) fn finish_load(
        &self,
        session_id: &str,
        result: Result<Vec<SessionEvent>, (String, bool)>,
    ) -> Result<(), ErrorInput> {
        self.finish_load_with_verified_ids(session_id, result, &BTreeSet::new())
    }

    pub(super) fn finish_load_with_verified_ids(
        &self,
        session_id: &str,
        result: Result<Vec<SessionEvent>, (String, bool)>,
        verified_event_ids: &BTreeSet<String>,
    ) -> Result<(), ErrorInput> {
        self.finish_load_with_diagnostic(
            session_id,
            result,
            verified_event_ids,
            BTreeMap::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            None,
        )
    }

    #[cfg(test)]
    pub(super) fn finish_projected_load(
        &self,
        session_id: &str,
        projected: crate::agent_runtime::input_replay::ProjectedHistory,
    ) -> Result<(), ErrorInput> {
        self.finish_load_with_diagnostic(
            session_id,
            Ok(projected.messages),
            &projected.verified_event_ids,
            projected.steering_boundaries,
            projected.unverified_input_position_ids,
            projected.matched_input_turn_ids,
            None,
        )
    }

    pub(super) fn finish_load_with_error(
        &self,
        session_id: &str,
        error: ErrorInput,
        retryable: bool,
    ) -> Result<(), ErrorInput> {
        let reason = error.as_error().to_string();
        let mut error = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("list_agent_events"),
            error,
        );
        crate::runtime_log::host_diagnostics::record(&mut error);
        let diagnostic = crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::EnUs,
            error,
        );
        self.finish_load_with_diagnostic(
            session_id,
            Err((reason, retryable)),
            &BTreeSet::new(),
            BTreeMap::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            Some(diagnostic),
        )
    }

    fn finish_load_with_diagnostic(
        &self,
        session_id: &str,
        result: Result<Vec<SessionEvent>, (String, bool)>,
        verified_event_ids: &BTreeSet<String>,
        steering_boundaries: BTreeMap<String, crate::AgentSteeringBoundary>,
        unverified_input_position_ids: BTreeSet<String>,
        matched_input_turn_ids: BTreeSet<String>,
        diagnostic: Option<crate::response::AppResponse>,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        Self::clear_preparation(state, None);
        Self::clear_internal_retry(state, None);
        match result {
            Ok(mut messages) => {
                state.generation += 1;
                state.unverified_input_position_ids.clear();
                state.matched_input_turn_ids = matched_input_turn_ids;
                let mut renamed = BTreeMap::new();
                for (index, message) in messages.iter_mut().enumerate() {
                    let unverified = unverified_input_position_ids.contains(&message.event_id);
                    message.sequence = index as u64;
                    if message.provider_turn_id.is_none()
                        && !verified_event_ids.contains(&message.event_id)
                    {
                        let previous = std::mem::replace(
                            &mut message.event_id,
                            format!("provider-history:{}:{index}", state.generation),
                        );
                        renamed.insert(previous, message.event_id.clone());
                    }
                    if unverified {
                        state
                            .unverified_input_position_ids
                            .insert(message.event_id.clone());
                    }
                }
                state.steering_boundaries = steering_boundaries
                    .into_iter()
                    .map(|(user_event_id, mut boundary)| {
                        let user_event_id = renamed
                            .get(&user_event_id)
                            .cloned()
                            .unwrap_or(user_event_id);
                        boundary.user_event_id = user_event_id.clone();
                        boundary.assistant_event_id = renamed
                            .get(&boundary.assistant_event_id)
                            .cloned()
                            .unwrap_or_else(|| boundary.assistant_event_id.clone());
                        (user_event_id, boundary)
                    })
                    .collect();
                state.messages = Arc::new(messages);
                state.message_revisions = state
                    .messages
                    .iter()
                    .map(|message| (message.event_id.clone(), 0))
                    .collect();
                state.part_revisions.clear();
                state.status = crate::AgentHistoryStatus::Loaded;
                state.error = None;
            }
            Err((reason, retryable)) => {
                state.status = crate::AgentHistoryStatus::Unavailable {
                    reason: reason.clone(),
                    retryable,
                };
                state.error = diagnostic.or_else(|| {
                    Some(crate::response::AppResponse::failure(
                        sdable_core::session_context::OutputLocale::EnUs,
                        sdable_core::error::ErrorScope::named("list_agent_events").message(reason),
                    ))
                });
            }
        }
        state.attempted = true;
        if state.loading {
            state.last_used = Some(Instant::now());
        }
        state.loading = false;
        session.changed.notify_all();
        Ok(())
    }

    pub(super) fn set_resume_only(&self, session_id: &str) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        state.status = crate::AgentHistoryStatus::ResumeOnly;
        state.error = None;
        state.attempted = true;
        if state.loading {
            state.last_used = Some(Instant::now());
        }
        state.loading = false;
        session.changed.notify_all();
        Ok(())
    }

    pub(super) fn bind_live(
        &self,
        session_id: &str,
        provider_session_id: &str,
        workspace: &str,
        new_session: bool,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        Self::bind(state, provider_session_id, workspace);
        if new_session {
            state.status = crate::AgentHistoryStatus::Loaded;
            state.attempted = true;
        }
        Ok(())
    }

    pub(super) fn append_input(
        &self,
        session_id: &str,
        event: SessionEvent,
    ) -> Result<(), ErrorInput> {
        self.append_visible_input(session_id, event, None)
    }

    #[cfg(test)]
    fn append_input_at(
        &self,
        session_id: &str,
        event: SessionEvent,
        assistant_event_id: Option<&str>,
    ) -> Result<(), ErrorInput> {
        let boundary = assistant_event_id
            .map(|assistant| {
                self.steering_snapshot(session_id, &event.event_id, assistant)
                    .map(|(boundary, _)| boundary)
            })
            .transpose()?;
        self.append_visible_input(session_id, event, boundary)
    }

    fn append_visible_input(
        &self,
        session_id: &str,
        mut event: SessionEvent,
        boundary: Option<crate::AgentSteeringBoundary>,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        if state.local_checked {
            state.attempted = true;
            if matches!(state.status, crate::AgentHistoryStatus::NotStarted) {
                state.status = crate::AgentHistoryStatus::Loaded;
            }
        }
        native_pages::include_live_event(state, &event.event_id);
        state.local_ids.insert(event.event_id.clone());
        if let Some(existing) = Arc::make_mut(&mut state.messages)
            .iter_mut()
            .find(|item| item.event_id == event.event_id)
        {
            event.sequence = existing.sequence;
            let part_ids: Vec<String> = event.parts.iter().map(|part| part.id.clone()).collect();
            if *existing != event {
                *existing = event;
                let revision = {
                    let revision = state
                        .message_revisions
                        .entry(existing.event_id.clone())
                        .or_default();
                    *revision += 1;
                    *revision
                };
                for part_id in part_ids {
                    state
                        .part_revisions
                        .insert((existing.event_id.clone(), part_id), revision);
                }
            }
        } else {
            if let Some(boundary) = boundary {
                state
                    .steering_boundaries
                    .insert(event.event_id.clone(), boundary);
            }
            event.sequence = (state.earlier + state.messages.len()) as u64;
            state.message_revisions.insert(event.event_id.clone(), 0);
            Arc::make_mut(&mut state.messages).push(event);
        }
        Ok(())
    }

    pub(super) fn messages(
        &self,
        session_id: &str,
    ) -> Result<(Vec<SessionEvent>, crate::AgentHistoryStatus), ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        Ok(((*state.messages).clone(), state.status.clone()))
    }

    pub(super) fn message_count(&self, session_id: &str) -> Result<usize, ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        Ok(state.earlier + state.messages.len())
    }

    pub(super) fn set_final_assistant(
        &self,
        session_id: &str,
        event_id: &str,
        content: String,
        parts: Vec<SessionMessagePart>,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        Self::clear_preparation(state, Some(event_id));
        Self::clear_internal_retry(state, Some(event_id));
        state.local_ids.insert(event_id.to_owned());
        if let Some(event) = Arc::make_mut(&mut state.messages)
            .iter_mut()
            .find(|event| event.event_id == event_id)
        {
            if event.content != content || event.parts != parts {
                event.content = content;
                event.parts = parts;
                let revision = {
                    let revision = state
                        .message_revisions
                        .entry(event_id.to_owned())
                        .or_default();
                    *revision += 1;
                    *revision
                };
                for part in &event.parts {
                    state
                        .part_revisions
                        .insert((event_id.to_owned(), part.id.clone()), revision);
                }
            }
        } else {
            state.message_revisions.insert(event_id.to_owned(), 0);
            let sequence = (state.earlier + state.messages.len()) as u64;
            Arc::make_mut(&mut state.messages).push(SessionEvent {
                provider_duration_ms: None,
                provider_turns: Vec::new(),
                images: Vec::new(),
                image_offsets: Vec::new(),
                source: None,
                event_id: event_id.to_owned(),
                sequence,
                kind: SessionEventKind::AssistantMessage,
                content,
                parts,
                provider_turn_id: None,
                interrupted: false,
                replaces_event_id: None,
            });
        }
        Ok(())
    }

    pub(super) fn replace_corrected_turn(
        &self,
        session_id: &str,
        old_user_id: &str,
        old_assistant_id: &str,
        corrected_user: SessionEvent,
        assistant_id: &str,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        let assistant = state
            .messages
            .iter()
            .find(|event| event.event_id == assistant_id)
            .cloned();
        Arc::make_mut(&mut state.messages).retain(|event| {
            event.event_id != old_user_id
                && event.event_id != old_assistant_id
                && event.event_id != assistant_id
        });
        state.steering_boundaries.retain(|user_id, boundary| {
            user_id != old_user_id && boundary.assistant_event_id != old_assistant_id
        });
        state.unverified_input_position_ids.remove(old_user_id);
        state.local_ids.remove(old_user_id);
        state.local_ids.remove(old_assistant_id);
        state.local_ids.insert(corrected_user.event_id.clone());
        let messages = Arc::make_mut(&mut state.messages);
        messages.push(corrected_user);
        if let Some(mut assistant) = assistant {
            assistant.replaces_event_id = Some(old_assistant_id.to_owned());
            messages.push(assistant);
        }
        state.context_preparation = None;
        state.internal_retry = None;
        state.generation += 1;
        for (index, event) in messages.iter_mut().enumerate() {
            event.sequence = (state.earlier + index) as u64;
        }
        state.message_revisions = messages
            .iter()
            .map(|message| (message.event_id.clone(), 0))
            .collect();
        state.part_revisions.clear();
        state.native_windows.clear();
        state.after_local = None;
        state.native_failures.clear();
        state.native_loading.clear();
        state.loading = false;
        state.attempted = true;
        state.error = None;
        state.status = crate::AgentHistoryStatus::Loaded;
        session.changed.notify_all();
        Ok(())
    }

    pub(super) fn finish_assistant(
        &self,
        session_id: &str,
        event_id: &str,
        interrupted: bool,
        provider_turn_id: Option<String>,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        Self::clear_preparation(state, Some(event_id));
        Self::clear_internal_retry(state, Some(event_id));
        if let Some(event) = Arc::make_mut(&mut state.messages)
            .iter_mut()
            .find(|event| event.event_id == event_id)
        {
            let mut changed = event.provider_turn_id != provider_turn_id;
            event.provider_turn_id = provider_turn_id;
            changed |= settle_parts(event, interrupted);
            if changed {
                let revision = *state.message_revisions.get(event_id).unwrap_or(&0);
                for part in &event.parts {
                    state
                        .part_revisions
                        .entry((event_id.to_owned(), part.id.clone()))
                        .or_insert(revision);
                }
                *state
                    .message_revisions
                    .entry(event_id.to_owned())
                    .or_default() += 1;
            }
        }
        Ok(())
    }
}

pub(super) fn settle_parts(event: &mut SessionEvent, interrupted: bool) -> bool {
    let mut changed = event.interrupted != interrupted;
    event.interrupted = interrupted;
    for part in &mut event.parts {
        if part.status == SessionMessagePartStatus::Running {
            changed = true;
            part.status = if interrupted
                || part.kind == SessionMessagePartKind::ToolCall
                || part.activity_kind
                    == Some(sdable_core::session::SessionActivityKind::ContextCompaction)
            {
                SessionMessagePartStatus::Incomplete
            } else {
                SessionMessagePartStatus::Complete
            };
        }
    }

    changed
}

mod access;
mod display;
mod local;
mod stream;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod context_preparation_tests;

#[cfg(test)]
mod internal_retry_tests;

#[cfg(test)]
mod retained_diagnostics_tests;

#[cfg(test)]
mod item_completion_tests;
#[cfg(test)]
mod reasoning_completion_tests;

#[cfg(test)]
mod steering_tests;

#[cfg(test)]
mod input_match_tests;

#[cfg(test)]
mod concurrency_tests;

mod page;

mod exact_turn;
mod native_pages;

mod native_commit;
