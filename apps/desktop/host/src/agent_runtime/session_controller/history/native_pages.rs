use super::*;
use crate::agent_runtime::{
    AgentNativeHistoryPage, AgentNativeHistoryRequest, AgentNativeHistoryScope,
};

pub(super) struct NativeWindow {
    event_ids: Vec<String>,
    next_cursor: Option<String>,
    backwards_cursor: Option<String>,
    has_earlier: bool,
}
pub(super) fn include_live_event(state: &mut HistoryState, event_id: &str) {
    if let Some(window) = state.native_windows.get_mut(&key(None)) {
        if !window.event_ids.iter().any(|id| id == event_id) {
            window.event_ids.push(event_id.to_owned());
        }
    }
}
pub(super) fn key(cursor: Option<&str>) -> String {
    serde_json::to_string(&cursor).expect("string cursor")
}

pub(super) fn cached_page(
    state: &HistoryState,
    cursor: Option<&str>,
) -> Result<(crate::AgentEventPage, Arc<Vec<SessionEvent>>), ErrorInput> {
    let request_key = key(cursor);
    if let Some(error) = state.native_failures.get(&request_key) {
        return Err(error.clone());
    }
    let window = match state.native_windows.get(&request_key) {
        Some(window) => window,
        None => {
            return Err(state
                .native_failures
                .get(&request_key)
                .cloned()
                .unwrap_or_else(|| "Native history page has not been loaded".into()));
        }
    };
    let indices = window
        .event_ids
        .iter()
        .filter_map(|id| {
            state
                .messages
                .iter()
                .position(|event| &event.event_id == id)
        })
        .collect::<Vec<_>>();
    let mut page = super::page::bounded_page(
        state,
        &indices,
        window.next_cursor.clone(),
        window.has_earlier,
    );
    let _ = &window.backwards_cursor;
    page.history = state.status.clone();
    Ok((page, Arc::clone(&state.messages)))
}

use crate::agent_runtime::acp_history_replay::merge_replayed_part;

fn request_key(request: &AgentNativeHistoryRequest) -> String {
    match request.scope {
        AgentNativeHistoryScope::Messages => key(request.cursor.as_deref()),
        AgentNativeHistoryScope::ExactTurn => {
            json!(["exactTurn", request.turn_id, request.cursor]).to_string()
        }
    }
}

impl HistoryCache {
    pub(super) fn begin_native_page(
        &self,
        session_id: &str,
        provider_session_id: &str,
        workspace: &str,
        cursor: Option<&str>,
        limit: usize,
        retry: bool,
    ) -> Result<Option<AgentNativeHistoryRequest>, ErrorInput> {
        if !(1..=50).contains(&limit) {
            return Err("Native history page limit must be between 1 and 50".into());
        }
        let session = self.session(session_id)?;
        let mut state = session.lock()?;
        let generation = state.generation;
        Self::bind(&mut state, provider_session_id, workspace);
        if generation != state.generation {
            session.changed.notify_all();
        }
        let request_key = key(cursor);
        let deadline = Instant::now() + ACP_STARTUP_TIMEOUT;
        while state.loading {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Native page read is still in progress".into());
            }
            state = session
                .changed
                .wait_timeout(state, remaining)
                .map_err(|_| "Native page wait lock poisoned")?
                .0;
        }
        if state.turn_active {
            return Ok(None);
        }
        if state.provider_session_id.as_deref() != Some(provider_session_id)
            || state.workspace.as_deref() != Some(workspace)
        {
            return Err("Agent provider binding changed while reading history; retry".into());
        }
        if !retry
            && (state.native_windows.contains_key(&request_key)
                || state.native_failures.contains_key(&request_key))
        {
            return Ok(None);
        }
        if let Some(cursor) = cursor {
            if super::page::is_local_cursor(&state, cursor) {
                return Ok(None);
            }
            if state.after_local.as_deref() != Some(cursor)
                && !state
                    .native_windows
                    .values()
                    .any(|window| window.next_cursor.as_deref() == Some(cursor))
            {
                return Err(
                    "Native history cursor has no observed page boundary in this Session".into(),
                );
            }
        }
        state.native_loading.insert(request_key);
        state.loading = true;
        let mut request = AgentNativeHistoryRequest::latest(provider_session_id, limit);
        request.cursor = cursor.map(str::to_owned);
        request.window_generation = Some(state.generation);
        request.message_revisions = Some(state.message_revisions.clone());
        Ok(Some(request))
    }

    #[cfg(test)]
    pub(super) fn install_native_page(
        &self,
        session_id: &str,
        page: AgentNativeHistoryPage,
        projected: crate::agent_runtime::input_replay::ProjectedHistory,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut state = session.lock()?;
        Self::validate_native_page(&state, &page.request, &projected)?;
        let mut projected = projected;
        Self::merge_native_history(&state, &page.request, &mut projected);
        let gap = page.has_earlier || !page.range_complete;
        Self::install_native_page_locked(&mut state, page, projected, gap);
        session.changed.notify_all();
        Ok(())
    }

    pub(super) fn validate_native_page(
        state: &HistoryState,
        request: &AgentNativeHistoryRequest,
        projected: &crate::agent_runtime::input_replay::ProjectedHistory,
    ) -> Result<(), ErrorInput> {
        if state.provider_session_id.as_deref() != Some(&request.session_id)
            || request.window_generation != Some(state.generation)
        {
            return Err("Native page belongs to a departed Session window".into());
        }
        if request.message_revisions.as_ref().is_some_and(|revisions| {
            if request.scope == AgentNativeHistoryScope::Messages {
                revisions != &state.message_revisions
            } else {
                projected.messages.iter().any(|event| {
                    revisions.get(&event.event_id) != state.message_revisions.get(&event.event_id)
                })
            }
        }) {
            return Err("Native page was superseded by newer message content".into());
        }
        Ok(())
    }

    pub(super) fn merge_native_history(
        state: &HistoryState,
        request: &AgentNativeHistoryRequest,
        projected: &mut crate::agent_runtime::input_replay::ProjectedHistory,
    ) {
        let incoming = std::mem::take(&mut projected.messages);
        projected.messages = incoming
            .into_iter()
            .map(|mut event| {
                if request.scope == AgentNativeHistoryScope::Messages
                    && state.local_ids.contains(&event.event_id)
                {
                    return event;
                }
                if let Some(index) = state
                    .messages
                    .iter()
                    .position(|prior| prior.event_id == event.event_id)
                {
                    event.sequence = state.messages[index].sequence;
                    let earlier_turns = request.scope == AgentNativeHistoryScope::Messages
                        && request.cursor.is_some();
                    let turn_order = event
                        .provider_turns
                        .iter()
                        .map(|turn| turn.provider_turn_id.clone())
                        .collect::<Vec<_>>();
                    let mut turns = state.messages[index].provider_turns.clone();
                    for turn in event.provider_turns {
                        crate::agent_runtime::native_facts::merge_turn(&mut turns, turn);
                    }
                    if earlier_turns {
                        turns.sort_by_key(|turn| {
                            turn_order
                                .iter()
                                .position(|id| id == &turn.provider_turn_id)
                                .unwrap_or(turn_order.len())
                        });
                    }
                    event.provider_turns = turns;
                    let previous = &state.messages[index];
                    let mut parts =
                        if request.scope == AgentNativeHistoryScope::ExactTurn || earlier_turns {
                            Vec::new()
                        } else {
                            previous.parts.clone()
                        };
                    for part in event.parts {
                        let merged = previous
                            .parts
                            .iter()
                            .find(|old| old.id == part.id)
                            .map_or(part.clone(), |old| merge_replayed_part(old, part));
                        if let Some(at) = parts.iter().position(|old| old.id == merged.id) {
                            parts[at] = merged;
                        } else {
                            parts.push(merged);
                        }
                    }
                    if earlier_turns {
                        for part in &previous.parts {
                            if !parts.iter().any(|incoming| incoming.id == part.id) {
                                parts.push(part.clone());
                            }
                        }
                    }
                    event.parts = parts;
                    if previous.interrupted {
                        event.interrupted = true;
                    }
                    if event.source.is_none() {
                        event.source = previous.source.clone();
                    }
                    if event.provider_turn_id.is_none() {
                        event.provider_turn_id = previous.provider_turn_id.clone();
                    }
                    if event.images.is_empty() && !previous.images.is_empty() {
                        event.images = previous.images.clone();
                        event.image_offsets = previous.image_offsets.clone();
                    }
                    if event.replaces_event_id.is_none() {
                        event.replaces_event_id = previous.replaces_event_id.clone();
                    }
                    if event.kind == SessionEventKind::AssistantMessage {
                        event.content = event
                            .parts
                            .iter()
                            .filter(|part| {
                                part.kind == sdable_core::session::SessionMessagePartKind::Text
                            })
                            .map(|part| part.text.as_str())
                            .collect::<Vec<_>>()
                            .join("");
                    }
                }
                event
            })
            .collect();
    }

    pub(super) fn install_native_page_locked(
        state: &mut HistoryState,
        page: AgentNativeHistoryPage,
        projected: crate::agent_runtime::input_replay::ProjectedHistory,
        gap: bool,
    ) {
        let request_key = request_key(&page.request);
        let continuation = page.request.scope == AgentNativeHistoryScope::Messages
            && page.request.cursor.is_some()
            && state.after_local == page.request.cursor;
        let mut ids = Vec::with_capacity(projected.messages.len());
        let mut pending = Vec::<SessionEvent>::new();
        let mut insertion = if page.request.cursor.is_some() || state.native_windows.is_empty() {
            0
        } else {
            state.messages.len()
        };
        for event in projected.messages {
            if let Some(mut index) = state
                .messages
                .iter()
                .position(|prior| prior.event_id == event.event_id)
            {
                if !pending.is_empty() {
                    // Core inserts each missing run immediately before its right anchor.
                    // Include the unchanged left neighbour so the reader can distinguish
                    // a middle insertion from a shift of the entire observed prefix.
                    if index > 0 {
                        let left = &state.messages[index - 1].event_id;
                        if ids.last() != Some(left) {
                            ids.push(left.clone());
                        }
                    }
                    let count = pending.len();
                    ids.extend(pending.iter().map(|item| item.event_id.clone()));
                    Arc::make_mut(&mut state.messages).splice(index..index, pending.drain(..));
                    index += count;
                }
                ids.push(event.event_id.clone());
                if page.request.scope == AgentNativeHistoryScope::Messages
                    && state.local_ids.contains(&event.event_id)
                {
                    insertion = index + 1;
                    continue;
                }
                Arc::make_mut(&mut state.messages)[index] = event;
                insertion = index + 1;
            } else if continuation {
                pending.push(event);
            } else {
                ids.push(event.event_id.clone());
                Arc::make_mut(&mut state.messages).insert(insertion, event);
                insertion += 1;
            }
        }
        if !pending.is_empty() {
            // A trailing run follows its last anchor, or precedes all known records.
            ids.extend(pending.iter().map(|item| item.event_id.clone()));
            Arc::make_mut(&mut state.messages).splice(insertion..insertion, pending);
        }
        for (id, boundary) in projected.steering_boundaries {
            state.unverified_input_position_ids.remove(&id);
            state.steering_boundaries.entry(id).or_insert(boundary);
        }
        state.unverified_input_position_ids.extend(
            projected
                .unverified_input_position_ids
                .into_iter()
                .filter(|id| !state.steering_boundaries.contains_key(id)),
        );
        state
            .matched_input_turn_ids
            .extend(projected.matched_input_turn_ids);
        for (index, event) in Arc::make_mut(&mut state.messages).iter_mut().enumerate() {
            event.sequence = (state.earlier + index) as u64;
        }
        if page.request.scope == AgentNativeHistoryScope::Messages && page.request.cursor.is_none()
        {
            for event in state.messages.iter() {
                if state.local_ids.contains(&event.event_id) && !ids.contains(&event.event_id) {
                    ids.push(event.event_id.clone());
                }
            }
        }
        for id in &ids {
            *state.message_revisions.entry(id.clone()).or_default() += 1;
        }
        if page.request.scope == AgentNativeHistoryScope::Messages
            && state.after_local.is_some()
            && (page.request.cursor.is_none() || state.after_local == page.request.cursor)
        {
            state.after_local = page.next_cursor.clone();
        }
        state.native_windows.insert(
            request_key.clone(),
            NativeWindow {
                event_ids: ids,
                next_cursor: page.next_cursor,
                backwards_cursor: page.backwards_cursor,
                has_earlier: page.has_earlier,
            },
        );
        state.native_loading.remove(&request_key);
        state.loading = !state.native_loading.is_empty();
        state.native_failures.remove(&request_key);
        if page.request.scope == AgentNativeHistoryScope::Messages {
            state.status = if gap {
                crate::AgentHistoryStatus::Partial
            } else {
                crate::AgentHistoryStatus::Loaded
            };
            state.error = None;
            // An exact Turn alone cannot satisfy a later conversation history read.
            state.attempted = true;
        }
        state.last_used = Some(Instant::now());
    }

    pub(super) fn native_turn_page(
        &self,
        session_id: &str,
        request: &AgentNativeHistoryRequest,
    ) -> Result<crate::AgentEventPage, ErrorInput> {
        let session = self.session(session_id)?;
        let state = session.lock()?;
        let window = state
            .native_windows
            .get(&request_key(request))
            .ok_or("Exact native Turn page is unavailable")?;
        let indices = window
            .event_ids
            .iter()
            .filter_map(|id| {
                state
                    .messages
                    .iter()
                    .position(|event| &event.event_id == id)
            })
            .collect::<Vec<_>>();
        let mut page = super::page::bounded_page(
            &state,
            &indices,
            window.next_cursor.clone(),
            window.has_earlier,
        );
        page.context_preparation = None;
        Ok(page)
    }

    pub(super) fn native_page_failed(
        &self,
        session_id: &str,
        request: &AgentNativeHistoryRequest,
        error: ErrorInput,
        retryable: bool,
    ) -> Result<(), ErrorInput> {
        let session = self.session(session_id)?;
        let mut state = session.lock()?;
        let request_key = request_key(request);
        state.native_loading.remove(&request_key);
        state.loading = !state.native_loading.is_empty();
        if state.provider_session_id.as_deref() != Some(&request.session_id)
            || request.window_generation != Some(state.generation)
        {
            session.changed.notify_all();
            return Ok(());
        }
        let reason = error.as_error().to_string();
        let mut diagnostic = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("list_agent_events"),
            error,
        );
        crate::runtime_log::host_diagnostics::record(&mut diagnostic);
        if state.native_windows.contains_key(&request_key) {
            state.error = Some(crate::response::AppResponse::failure(
                sdable_core::session_context::OutputLocale::EnUs,
                diagnostic,
            ));
            state.status = crate::AgentHistoryStatus::Unavailable { reason, retryable };
        } else {
            state
                .native_failures
                .insert(request_key, diagnostic.clone().into());
            if state.native_windows.is_empty() {
                state.error = Some(crate::response::AppResponse::failure(
                    sdable_core::session_context::OutputLocale::EnUs,
                    diagnostic,
                ));
                state.status = crate::AgentHistoryStatus::Unavailable { reason, retryable };
            }
        }
        session.changed.notify_all();
        Ok(())
    }
}

impl SessionController {
    pub fn begin_native_history_page(
        &self,
        session_id: &str,
        provider_session_id: &str,
        workspace: &str,
        cursor: Option<&str>,
        limit: usize,
        retry: bool,
    ) -> Result<Option<AgentNativeHistoryRequest>, ErrorInput> {
        {
            let id = SessionId::from(session_id.to_owned());
            let store = self.read_session(&id)?;
            if store
                .message_queue(&id)
                .map_err(ErrorInput::message)?
                .messages
                .iter()
                .any(|message| message.state == sdable_core::session::QueueMessageState::Steering)
            {
                return Ok(None);
            }
        }
        self.history.begin_native_page(
            session_id,
            provider_session_id,
            workspace,
            cursor,
            limit,
            retry,
        )
    }
    pub fn finish_native_history_page_error(
        &self,
        session_id: &str,
        request: &AgentNativeHistoryRequest,
        error: ErrorInput,
        retryable: bool,
    ) -> Result<(), ErrorInput> {
        self.history
            .native_page_failed(session_id, request, error, retryable)
    }
}

#[cfg(test)]
mod tests;
