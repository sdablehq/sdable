use super::*;

impl HistoryCache {
    pub(super) fn page(
        &self,
        session_id: &str,
        before_cursor: Option<&str>,
        limit: usize,
    ) -> Result<crate::AgentEventPage, ErrorInput> {
        self.page_with_messages(session_id, before_cursor, limit)
            .map(|(page, _)| page)
    }

    pub(super) fn page_with_messages(
        &self,
        session_id: &str,
        before_cursor: Option<&str>,
        limit: usize,
    ) -> Result<(crate::AgentEventPage, Arc<Vec<SessionEvent>>), ErrorInput> {
        if !(1..=200).contains(&limit) {
            return Err("Agent history page limit must be between 1 and 200".into());
        }
        let session = self.session(session_id)?;
        let state = session.lock()?;
        let local_cursor = before_cursor.is_some_and(|cursor| is_local_cursor(&state, cursor));
        let native_boundary = before_cursor.is_some_and(|cursor| {
            state
                .native_windows
                .contains_key(&super::native_pages::key(Some(cursor)))
                || state
                    .native_failures
                    .contains_key(&super::native_pages::key(Some(cursor)))
        });
        if !local_cursor
            && (native_boundary
                || before_cursor.is_none()
                    && state
                        .native_windows
                        .contains_key(&super::native_pages::key(None)))
        {
            return super::native_pages::cached_page(&state, before_cursor);
        }
        let end = if let Some(cursor) = before_cursor {
            let (generation, end) = cursor
                .split_once(':')
                .ok_or("Invalid Agent history cursor")?;
            let generation = generation
                .parse::<u64>()
                .map_err(|_| "Invalid Agent history cursor")?;
            let end = end
                .parse::<usize>()
                .map_err(|_| "Invalid Agent history cursor")?;
            if generation != state.generation
                || end > state.earlier + state.messages.len()
                || end < state.earlier
            {
                return Err("Agent history cursor belongs to an older snapshot".into());
            }
            end
        } else {
            state.earlier + state.messages.len()
        };
        let start = end.saturating_sub(limit);
        let next = if start > 0 {
            Some(format!("{}:{start}", state.generation))
        } else {
            state.after_local.clone()
        };
        let page = bounded_page(
            &state,
            &(start.saturating_sub(state.earlier)..end - state.earlier).collect::<Vec<_>>(),
            next.clone(),
            next.is_some(),
        );
        Ok((page, Arc::clone(&state.messages)))
    }
}

pub(super) fn is_local_cursor(state: &HistoryState, cursor: &str) -> bool {
    cursor
        .split_once(':')
        .and_then(|(generation, end)| {
            Some((generation.parse::<u64>().ok()?, end.parse::<usize>().ok()?))
        })
        .is_some_and(|(generation, end)| {
            generation == state.generation && end <= state.earlier + state.messages.len()
        })
}

pub(super) fn bounded_page(
    state: &HistoryState,
    indices: &[usize],
    before_cursor: Option<String>,
    has_more: bool,
) -> crate::AgentEventPage {
    let mut budget = super::display::DisplayBudget::default();
    let mut content_ranges = Vec::new();
    let mut part_windows = Vec::new();
    let mut messages = Vec::with_capacity(indices.len());
    for &index in indices.iter().rev() {
        let event = &state.messages[index];
        let revision = *state.message_revisions.get(&event.event_id).unwrap_or(&0);
        let part_revision = |part_id: &str| {
            state
                .part_revisions
                .get(&(event.event_id.clone(), part_id.to_owned()))
                .copied()
                .unwrap_or(revision)
        };
        let (bounded, window) = super::display::bound_event(
            event,
            &mut budget,
            &mut content_ranges,
            state.generation,
            revision,
            &part_revision,
        );
        messages.push(bounded);
        if let Some(window) = window {
            part_windows.push(window);
        }
    }
    messages.reverse();
    part_windows.reverse();
    crate::AgentEventPage {
        context_preparation: state.context_preparation.clone(),
        internal_retry: state.internal_retry.clone(),
        messages,
        part_windows,
        content_ranges,
        steering_boundaries: indices
            .iter()
            .map(|&index| &state.messages[index])
            .filter_map(|event| state.steering_boundaries.get(&event.event_id).cloned())
            .collect(),
        unverified_input_position_ids: indices
            .iter()
            .map(|&index| &state.messages[index].event_id)
            .filter(|id| state.unverified_input_position_ids.contains(*id))
            .cloned()
            .collect(),
        matched_input_turn_ids: state.matched_input_turn_ids.iter().cloned().collect(),
        message_revisions: indices
            .iter()
            .map(|&index| &state.messages[index])
            .map(|message| {
                (
                    message.event_id.clone(),
                    *state.message_revisions.get(&message.event_id).unwrap_or(&0),
                )
            })
            .collect(),
        before_cursor,
        has_more,
        history_snapshot_generation: state.generation,
        history: state.status.clone(),
        history_error: state.error.clone(),
        governance_events: Vec::new(),
        governance_read_through_sequence: None,
        definition_save_commands: Vec::new(),
        definition_save_results: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
