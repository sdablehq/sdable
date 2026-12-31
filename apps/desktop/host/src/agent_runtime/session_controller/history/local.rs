use super::*;
use sdable_core::session::{HistoryEntry, HistoryWindow};

impl HistoryCache {
    pub(in crate::agent_runtime::session_controller) fn cached_event(
        &self,
        session: &str,
        id: &str,
    ) -> Result<Option<SessionEvent>, ErrorInput> {
        let cache = self.session(session)?;
        let state = cache.lock()?;
        Ok(state
            .messages
            .iter()
            .find(|event| event.event_id == id)
            .cloned())
    }

    pub(super) fn due_progress(
        &self,
        session: &str,
        id: &str,
        native_changed: bool,
    ) -> Result<Option<SessionEvent>, ErrorInput> {
        let cache = self.session(session)?;
        let mut state = cache.lock()?;
        let Some(message) = state.messages.iter().find(|event| event.event_id == id) else {
            return Ok(None);
        };
        if message.parts.is_empty() && message.content.is_empty() {
            return Ok(None);
        }
        if state.checkpoint.as_ref().is_some_and(|(last, at, count)| {
            last == id
                && (!native_changed || *count == message.parts.len())
                && at.elapsed() < std::time::Duration::from_millis(500)
        }) {
            return Ok(None);
        }
        let snapshot = message.clone();
        state.checkpoint = Some((id.to_owned(), Instant::now(), snapshot.parts.len()));
        Ok(Some(snapshot))
    }
}

impl HistoryCache {
    pub(super) fn steering_snapshot(
        &self,
        session: &str,
        user_id: &str,
        assistant_id: &str,
    ) -> Result<(crate::AgentSteeringBoundary, Option<SessionEvent>), ErrorInput> {
        let reply = self.cached_event(session, assistant_id)?;
        let parts = reply
            .as_ref()
            .map_or(&[][..], |event| event.parts.as_slice());
        Ok((
            crate::AgentSteeringBoundary::at_output(user_id, assistant_id, parts),
            reply,
        ))
    }

    pub(in crate::agent_runtime::session_controller) fn forget_project_sessions<'a>(
        &self,
        ids: impl Iterator<Item = &'a SessionId>,
    ) -> Result<(), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "Session history lock poisoned")?;
        for id in ids {
            sessions.remove(id.as_str());
        }
        Ok(())
    }
}

impl SessionController {
    pub(crate) fn stage_visible_steering(
        &self,
        store: &mut SessionStore,
        session: &SessionId,
        turn: &sdable_core::session::TurnId,
        event: &SessionEvent,
        assistant_id: &str,
        position: Option<sdable_core::session::AgentSteeringPosition>,
    ) -> Result<crate::AgentSteeringBoundary, ErrorInput> {
        let (mut boundary, reply) =
            self.history
                .steering_snapshot(session.as_str(), &event.event_id, assistant_id)?;
        boundary.position = position;
        if let Some(reply) = reply {
            store.stage_visible_progress(session, turn, reply)?;
        }
        let mut entry = HistoryEntry::new(event.clone());
        entry.boundary = Some(boundary.clone());
        store.stage_visible_message(session, entry)?;
        Ok(boundary)
    }

    pub(super) fn restore_local(
        &self,
        session: &str,
        cursor: Option<&str>,
        limit: usize,
    ) -> Result<(), ErrorInput> {
        let cache = self.history.session(session)?;
        let _reader = cache
            .local_reader
            .lock()
            .map_err(|_| "Session history reader lock poisoned")?;
        let (before, amount, generation) = {
            let state = cache.lock()?;
            if state.loading
                || state.native_windows.contains_key(&native_pages::key(None))
                || (!state.local_checked && !state.messages.is_empty())
            {
                return Ok(());
            }
            if state.local_checked {
                if limit == 0 {
                    return Ok(());
                }
                let end = if let Some(value) = cursor {
                    if !page::is_local_cursor(&state, value) {
                        return Ok(());
                    }
                    value
                        .split_once(':')
                        .and_then(|(_, n)| n.parse::<usize>().ok())
                        .ok_or("Invalid local history cursor")?
                } else {
                    state.earlier + state.messages.len()
                };
                let missing = state.earlier.saturating_sub(end.saturating_sub(limit));
                if missing == 0 {
                    return Ok(());
                }
                if missing > limit {
                    return Err("Local history cursor skips an unread range".into());
                }
                (Some(state.earlier), missing, state.generation)
            } else {
                (None, limit, state.generation)
            }
        };
        let id = SessionId::from(session.to_owned());
        let Some(project) = self.owners.lock().session_project(&id) else {
            return Ok(());
        };
        let window = self.read_local_history(&project, &id, before, amount)?;
        let mut state = cache.lock()?;
        if generation != state.generation
            || state.loading
            || state.native_windows.contains_key(&native_pages::key(None))
        {
            return Ok(());
        }
        install(&mut state, window, before.is_none());
        Ok(())
    }
}

fn install(state: &mut HistoryState, window: HistoryWindow, first: bool) {
    if first {
        state.local_checked = true;
        if window.gap || window.earlier > 0 || !window.entries.is_empty() {
            state.attempted = true;
            state.status = if window.gap {
                crate::AgentHistoryStatus::Partial
            } else {
                crate::AgentHistoryStatus::Loaded
            };
            state.provider_session_id = window.provider_session_id;
            state.workspace = window.workspace;
        }
    }
    state.earlier = window.earlier;
    let mut prefix = Vec::with_capacity(window.entries.len());
    for stored in window.entries {
        let entry = stored.entry;
        let id = &entry.event.event_id;
        if state.message_revisions.contains_key(id) {
            continue;
        }
        if let Some(boundary) = entry.boundary {
            state.steering_boundaries.insert(id.clone(), boundary);
        }
        if entry.unverified_position {
            state.unverified_input_position_ids.insert(id.clone());
        }
        if let Some(turn) = entry.input_turn_id {
            state.matched_input_turn_ids.insert(turn);
        }
        state.message_revisions.insert(id.clone(), stored.revision);
        if !stored.from_provider {
            state.local_ids.insert(id.clone());
        }
        prefix.push(entry.event);
    }
    if !prefix.is_empty() {
        prefix.append(Arc::make_mut(&mut state.messages));
        state.messages = Arc::new(prefix);
    }
}

pub(super) fn replay_entries(
    session: &SessionId,
    store: &SessionStore,
    projected: &crate::agent_runtime::input_replay::ProjectedHistory,
    complete_replay: bool,
) -> Vec<HistoryEntry> {
    let renamed = projected
        .messages
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            complete_replay
                && event.provider_turn_id.is_none()
                && !projected.verified_event_ids.contains(&event.event_id)
        })
        .map(|(index, event)| {
            (
                event.event_id.clone(),
                format!("provider-history:replay:{index}"),
            )
        })
        .collect::<BTreeMap<_, _>>();
    projected
        .messages
        .iter()
        .filter_map(|event| {
            let anchor = store.anchor(session, &event.event_id);
            if anchor.as_ref().is_some_and(|a| !a.active) {
                return None;
            }
            let mut entry = HistoryEntry::new(event.clone());
            if let Some(new_id) = renamed.get(&event.event_id) {
                entry.event.event_id.clone_from(new_id);
            }
            entry.input_turn_id = anchor
                .and_then(|a| a.turn_id)
                .filter(|turn| projected.matched_input_turn_ids.contains(turn.as_str()))
                .map(|turn| turn.as_str().to_string());
            entry.unverified_position = projected
                .unverified_input_position_ids
                .contains(&event.event_id);
            entry.boundary = projected.steering_boundaries.get(&event.event_id).cloned();
            if let Some(boundary) = &mut entry.boundary {
                boundary.user_event_id.clone_from(&entry.event.event_id);
                if let Some(new_id) = renamed.get(&boundary.assistant_event_id) {
                    boundary.assistant_event_id.clone_from(new_id);
                }
            }
            Some(entry)
        })
        .collect()
}

impl SessionController {
    pub(super) fn publish_recovered_history(
        &self,
        session: &SessionId,
        matched: BTreeSet<String>,
    ) -> Result<(), ErrorInput> {
        let cache = self.history.session(session.as_str())?;
        let owner = self.session_owner(session)?;
        let window = self.read_local_history(&owner, session, None, 0)?;
        let mut state = cache.lock()?;
        if state.turn_active && !state.messages.is_empty() {
            return Ok(());
        }
        reopen(&mut state, window, matched, None);
        cache.changed.notify_all();
        Ok(())
    }
}

pub(super) fn reopen(
    state: &mut HistoryState,
    window: HistoryWindow,
    matched: BTreeSet<String>,
    after_local: Option<String>,
) {
    *state = HistoryState {
        generation: state.generation + 1,
        turn_active: state.turn_active,
        matched_input_turn_ids: matched,
        after_local,
        attempted: true,
        status: crate::AgentHistoryStatus::Loaded,
        last_used: Some(Instant::now()),
        ..HistoryState::default()
    };
    install(state, window, true);
}

#[cfg(test)]
mod tests;
