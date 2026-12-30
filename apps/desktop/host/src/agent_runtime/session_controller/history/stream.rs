use super::*;

impl HistoryCache {
    #[cfg(test)]
    pub(in crate::agent_runtime::session_controller) fn update_assistant(
        &self,
        session_id: &str,
        event_id: &str,
        snapshot: &AgentTurnSnapshot,
    ) -> Result<Option<crate::AgentMessageUpdatePayload>, ErrorInput> {
        self.apply_update(
            session_id,
            event_id,
            snapshot,
            AcpSessionUpdateEffect::VisibleChanged,
        )
    }

    #[cfg(test)]
    pub(in crate::agent_runtime::session_controller) fn apply_update(
        &self,
        session_id: &str,
        event_id: &str,
        snapshot: &AgentTurnSnapshot,
        effect: AcpSessionUpdateEffect,
    ) -> Result<Option<crate::AgentMessageUpdatePayload>, ErrorInput> {
        self.apply_stream_update(
            session_id,
            event_id,
            snapshot,
            effect.with_native_change(false),
        )
    }

    fn apply_stream_update(
        &self,
        session_id: &str,
        event_id: &str,
        snapshot: &AgentTurnSnapshot,
        update: AcpStreamUpdate,
    ) -> Result<Option<crate::AgentMessageUpdatePayload>, ErrorInput> {
        let session = self.session(session_id)?;
        let mut guard = session.lock()?;
        let state = &mut *guard;
        let effect = update.content;
        // A native receipt can revise timing on an existing assistant message,
        // but must not create an empty message before the first visible update.
        if update.native_changed
            && effect == AcpSessionUpdateEffect::NotSessionUpdate
            && !state
                .messages
                .iter()
                .any(|event| event.event_id == event_id)
        {
            return Ok(None);
        }
        super::native_pages::include_live_event(state, event_id);
        let next_preparation =
            snapshot
                .context_preparation
                .map(|kind| crate::AgentMessageContextPreparation {
                    event_id: event_id.to_owned(),
                    kind,
                });
        let preparation_changed = state.context_preparation != next_preparation;
        state.context_preparation = next_preparation;
        let next_retry = snapshot
            .internal_retry
            .as_ref()
            .map(|retry| crate::AgentMessageInternalRetry::new(event_id, retry));
        let retry_changed = state.internal_retry != next_retry;
        state.internal_retry = next_retry;
        let generation = state.generation;
        let previous_revision = *state.message_revisions.get(event_id).unwrap_or(&0);
        let next_revision = previous_revision + 1;
        state.local_ids.insert(event_id.to_owned());
        let messages = Arc::make_mut(&mut state.messages);
        let event =
            if let Some(index) = messages.iter().position(|event| event.event_id == event_id) {
                &mut messages[index]
            } else {
                let sequence = (state.earlier + messages.len()) as u64;
                state.message_revisions.insert(event_id.to_owned(), 0);
                messages.push(SessionEvent {
                    images: Vec::new(),
                    image_offsets: Vec::new(),
                    source: None,
                    event_id: event_id.to_owned(),
                    sequence,
                    kind: SessionEventKind::AssistantMessage,
                    content: String::new(),
                    parts: Vec::new(),
                    provider_turn_id: None,
                    provider_duration_ms: None,
                    provider_turns: Vec::new(),
                    interrupted: false,
                    replaces_event_id: None,
                });
                messages.last_mut().expect("just appended")
            };
        let native_changed = event.provider_turns != snapshot.provider_turns
            || event.provider_duration_ms != snapshot.provider_duration_ms;
        event.provider_duration_ms = snapshot.provider_duration_ms;
        event.provider_turns = snapshot.provider_turns.clone();
        event.provider_turn_id = (snapshot.provider_turns.len() == 1)
            .then(|| snapshot.provider_turns[0].provider_turn_id.clone());
        let existing_part_ids: Vec<String> =
            event.parts.iter().map(|part| part.id.clone()).collect();
        for part_id in existing_part_ids {
            state
                .part_revisions
                .entry((event_id.to_owned(), part_id))
                .or_insert(previous_revision);
        }
        let previous_count = event.parts.len();
        let sequence = event.sequence;
        let parts = match effect {
            AcpSessionUpdateEffect::TextAppended { index, from } => {
                append_text(event, snapshot, index, from)?
                    .into_iter()
                    .collect()
            }
            AcpSessionUpdateEffect::VisibleChanged => replace_parts(event, snapshot),
            AcpSessionUpdateEffect::ControlOnly | AcpSessionUpdateEffect::NotSessionUpdate => {
                Vec::new()
            }
        };
        if parts.is_empty()
            && previous_count == snapshot.parts.len()
            && !preparation_changed
            && !retry_changed
            && !native_changed
        {
            return Ok(None);
        }
        let changed_part_ids: Vec<String> =
            parts.iter().map(|update| update.part.id.clone()).collect();
        let mut content_ranges = Vec::new();
        let parts = parts
            .into_iter()
            .map(|update| {
                let full = &event.parts[update.index];
                if update.append_text && update.part.text.len() > crate::DISPLAY_FIELD_INLINE_BYTES
                {
                    crate::AgentMessagePartUpdate {
                        index: update.index,
                        part: super::display::cap_part(
                            full,
                            event_id,
                            &mut content_ranges,
                            generation,
                            next_revision,
                        ),
                        append_text: false,
                    }
                } else {
                    crate::AgentMessagePartUpdate {
                        index: update.index,
                        part: super::display::cap_part(
                            &update.part,
                            event_id,
                            &mut content_ranges,
                            generation,
                            next_revision,
                        ),
                        append_text: update.append_text,
                    }
                }
            })
            .collect();
        state
            .message_revisions
            .insert(event_id.to_owned(), next_revision);
        for part_id in changed_part_ids {
            state
                .part_revisions
                .insert((event_id.to_owned(), part_id), next_revision);
        }
        Ok(Some(crate::AgentMessageUpdatePayload {
            provider_duration_ms: snapshot.provider_duration_ms,
            provider_turns: snapshot.provider_turns.clone(),
            context_preparation: snapshot.context_preparation,
            internal_retry: snapshot.internal_retry.clone(),
            stream_session_id: session_id.to_owned(),
            session_id: session_id.to_owned(),
            event_id: event_id.to_owned(),
            history_snapshot_generation: generation,
            revision: next_revision,
            sequence,
            part_count: event.parts.len(),
            parts,
            content_ranges,
        }))
    }
}

fn append_text(
    event: &mut SessionEvent,
    snapshot: &AgentTurnSnapshot,
    index: usize,
    from: usize,
) -> Result<Option<crate::AgentMessagePartUpdate>, ErrorInput> {
    let next = snapshot
        .parts
        .get(index)
        .ok_or("ACP text append Part is unavailable")?;
    let suffix = next
        .text
        .get(from..)
        .ok_or("ACP text append offset is invalid")?;
    let previous = event.parts.get(index);
    let existing = previous.is_some();
    if snapshot.parts.len() != event.parts.len() + usize::from(!existing)
        || previous.is_some_and(|part| {
            part.id != next.id || part.kind != next.kind || part.text.len() != from
        })
        || !existing && (index != event.parts.len() || from != 0)
    {
        return Err("ACP text append does not match the current history Part".into());
    }
    if suffix.is_empty() && previous.is_some_and(|part| part.message_phase == next.message_phase) {
        return Ok(None);
    }
    if next.kind == SessionMessagePartKind::Text && !suffix.is_empty() {
        let offset = event.parts[..index]
            .iter()
            .filter(|part| part.kind == SessionMessagePartKind::Text)
            .map(|part| part.text.len())
            .sum::<usize>()
            + from;
        event.content.insert_str(offset, suffix);
    }
    let part = part_with_text(next, suffix.to_owned());
    if let Some(previous) = event.parts.get_mut(index) {
        previous.text.push_str(suffix);
        previous.message_phase = next.message_phase;
        previous.provider_turn_id = next.provider_turn_id.clone();
        previous.provider_item_id = next.provider_item_id.clone();
    } else {
        event.parts.push(part.clone());
    }
    Ok(Some(crate::AgentMessagePartUpdate {
        index,
        part,
        append_text: existing,
    }))
}

fn replace_parts(
    event: &mut SessionEvent,
    snapshot: &AgentTurnSnapshot,
) -> Vec<crate::AgentMessagePartUpdate> {
    let mut parts = Vec::new();
    let mut content_changed = event.parts.len() > snapshot.parts.len()
        && event.parts[snapshot.parts.len()..]
            .iter()
            .any(|part| part.kind == SessionMessagePartKind::Text);
    for (index, next) in snapshot.parts.iter().enumerate() {
        let previous = event.parts.get(index);
        if previous == Some(next) {
            continue;
        }
        content_changed |= (next.kind == SessionMessagePartKind::Text
            || previous.is_some_and(|part| part.kind == SessionMessagePartKind::Text))
            && previous.is_none_or(|part| part.kind != next.kind || part.text != next.text);
        let appended = previous
            .filter(|part| part.id == next.id && part.kind == next.kind)
            .and_then(|part| next.text.strip_prefix(&part.text))
            .filter(|suffix| !suffix.is_empty());
        parts.push(crate::AgentMessagePartUpdate {
            index,
            part: part_with_text(next, appended.unwrap_or(&next.text).to_owned()),
            append_text: appended.is_some(),
        });
        if index < event.parts.len() {
            event.parts[index] = next.clone();
        } else {
            event.parts.push(next.clone());
        }
    }
    event.parts.truncate(snapshot.parts.len());
    if content_changed {
        event.content = snapshot.assistant_text();
    }
    parts
}

fn part_with_text(part: &SessionMessagePart, text: String) -> SessionMessagePart {
    SessionMessagePart {
        provider_turn_id: part.provider_turn_id.clone(),
        provider_item_id: part.provider_item_id.clone(),
        id: part.id.clone(),
        kind: part.kind,
        activity_kind: part.activity_kind,
        message_phase: part.message_phase,
        text,
        content: part.content.clone(),
        tool_name: part.tool_name.clone(),
        tool_data: part.tool_data.clone(),
        arguments: part.arguments.clone(),
        arguments_truncated: part.arguments_truncated,
        result: part.result.clone(),
        result_truncated: part.result_truncated,
        action_execution_id: part.action_execution_id.clone(),
        status: part.status,
    }
}

#[cfg(test)]
mod tests;

impl SessionController {
    #[cfg(test)]
    pub fn update_snapshot(
        &self,
        session_id: &str,
        snapshot: &AgentTurnSnapshot,
    ) -> Result<Option<crate::AgentMessageUpdatePayload>, ErrorInput> {
        self.update_stream(
            session_id,
            snapshot,
            AcpSessionUpdateEffect::VisibleChanged.with_native_change(false),
        )
    }

    pub(in crate::agent_runtime::session_controller) fn update_stream(
        &self,
        session_id: &str,
        snapshot: &AgentTurnSnapshot,
        update: AcpStreamUpdate,
    ) -> Result<Option<crate::AgentMessageUpdatePayload>, ErrorInput> {
        let (event_id, core_turn_id, project, continuation) = {
            let turns = self
                .active_turns
                .lock()
                .map_err(|_| "Session Controller turn lock poisoned")?;
            let turn = turns
                .values()
                .find(|turn| turn.session_id.as_str() == session_id)
                .ok_or_else(|| "Agent session has no active Turn checkpoint target")?;
            (
                turn.event_id.clone(),
                turn.turn_id.clone(),
                turn.project_id.clone(),
                turn.continuation.clone(),
            )
        };
        if update.native_changed {
            let store = self.read_session(&SessionId::from(session_id.to_owned()))?;
            let provider = store
                .session(&SessionId::from(session_id.to_owned()))
                .and_then(|session| session.provider_session_id)
                .ok_or("Native observation has no persisted Provider Session")?;
            drop(store);
            self.record_native_observation(
                session_id,
                core_turn_id.as_str(),
                &provider,
                &snapshot.provider_turns,
                &snapshot.native_tool_bindings,
                &snapshot.parts,
                &snapshot.tool_invocation_bindings,
                snapshot.provider_duration_ms,
            )?;
        }
        let native_changed = update.native_changed;
        let payload = self
            .history
            .apply_stream_update(session_id, &event_id, snapshot, update)?;
        if payload.is_some()
            && let Some(event) = self
                .history
                .due_progress(session_id, &event_id, native_changed)?
        {
            let id = SessionId::from(session_id.to_owned());
            self.mutate_turn_continuation(&project, &core_turn_id, &continuation, |store| {
                store.stage_visible_progress(&id, &core_turn_id, event)
            })?;
        }
        Ok(payload)
    }
}
