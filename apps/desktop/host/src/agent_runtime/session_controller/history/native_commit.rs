use super::*;
use crate::agent_runtime::AgentNativeHistoryPage;

impl SessionController {
    pub fn finish_native_history_page(
        &self,
        session_id: &str,
        mut page: AgentNativeHistoryPage,
    ) -> Result<(), ErrorInput> {
        let request = page.request.clone();
        let result: Result<(), ErrorInput> = (|| {
            let id = SessionId::from(session_id.to_owned());
            let (changed, previous, next) = self.with_session_owned(&id, |store| {
                let cache = self.history.session(session_id)?;
                let mut state = cache.lock()?;
                let previous = store.clone();
                let mut projected =
                    super::super::part_categories::project(&previous, &id, page.messages.clone())?;
                HistoryCache::validate_native_page(&state, &page.request, &projected)?;
                let owner = previous.session(&id).ok_or("Unknown history Session")?;
                if owner.provider_session_id.as_deref() != Some(&page.request.session_id)
                    || owner.provider_workspace != state.workspace
                {
                    return Err("Native page differs from the current Core Provider binding".into());
                }
                HistoryCache::merge_native_history(&state, &page.request, &mut projected);
                let mut next = previous.clone();
                let changed = Self::apply_historical_native_observations(&mut next, &id, &page)?;
                let tool_changed =
                    Self::apply_replayed_tool_observations(&mut next, &id, &page.messages)?;
                let changed = changed || tool_changed;
                let recovering =
                    page.request.scope == crate::agent_runtime::AgentNativeHistoryScope::Messages;
                if recovering {
                    let entries = local::replay_entries(&id, &previous, &projected, false);
                    next.stage_recovered_history(
                        &id,
                        entries,
                        page.has_earlier || !page.range_complete,
                    )?;
                }
                if changed || recovering {
                    store.persist(next)?;
                }
                // A complete Provider page need not resolve every local anchor.
                let boundary = recovering
                    .then(|| store.history_boundary(&id))
                    .transpose()?;
                let gap = boundary.as_ref().is_some_and(|window| window.gap);
                if let Some(window) =
                    boundary.filter(|_| page.request.cursor.is_none() && state.earlier > 0)
                {
                    // Inserting recovered events may have shifted every unread local position.
                    // Restart the local window before handing the reader the native cursor.
                    local::reopen(
                        &mut state,
                        window,
                        projected.matched_input_turn_ids,
                        page.next_cursor,
                    );
                } else {
                    page.messages.clear();
                    HistoryCache::install_native_page_locked(&mut state, page, projected, gap);
                }
                cache.changed.notify_all();
                drop(state);
                Ok((changed, previous, store.clone()))
            })?;
            if changed {
                self.publish_native_observation_changes(&previous, &next, &id)?;
            }
            Ok(())
        })();
        result.map_err(|error| {
            crate::agent_runtime::native_history::failure(error, &request, "commit")
        })
    }

    pub(super) fn apply_replayed_tool_observations(
        store: &mut SessionStore,
        session: &SessionId,
        messages: &[ReplayedMessage],
    ) -> Result<bool, ErrorInput> {
        let mut changed = false;
        for message in messages {
            let Some(turn) =
                crate::agent_runtime::tool_invocation::history_owner(store, session, message)?
            else {
                continue;
            };
            changed |= Self::apply_tool_observation(
                store,
                session,
                &turn.id,
                &message.event.parts,
                &message.tool_invocation_bindings,
            )?;
        }
        Ok(changed)
    }

    fn apply_historical_native_observations(
        store: &mut SessionStore,
        id: &SessionId,
        page: &AgentNativeHistoryPage,
    ) -> Result<bool, ErrorInput> {
        let mut groups: BTreeMap<String, Vec<sdable_core::session::SessionProviderTurn>> =
            BTreeMap::new();
        for message in &page.messages {
            for native in &message.event.provider_turns {
                if let Some(owner) = store.turn_for_provider_turn(
                    id,
                    &page.request.session_id,
                    &native.provider_turn_id,
                ) {
                    crate::agent_runtime::native_facts::merge_turn(
                        groups.entry(owner.id.as_str().to_owned()).or_default(),
                        native.clone(),
                    );
                }
            }
        }
        let mut changed = false;
        for (owner, turns) in groups {
            let bindings = page
                .native_tool_bindings
                .iter()
                .filter(|binding| {
                    turns
                        .iter()
                        .any(|turn| turn.provider_turn_id == binding.provider_turn_id)
                })
                .cloned()
                .collect::<Vec<_>>();
            changed |= Self::apply_native_observation(
                store,
                id,
                &sdable_core::session::TurnId::from(owner),
                &page.request.session_id,
                &turns,
                &bindings,
            )?;
        }
        Ok(changed)
    }
}
