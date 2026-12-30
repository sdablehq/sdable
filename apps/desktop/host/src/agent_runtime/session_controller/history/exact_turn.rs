use super::*;

impl SessionController {
    pub fn history_turn_page(
        &self,
        session_id: &SessionId,
        turn_id: &sdable_core::session::TurnId,
        before_cursor: Option<&str>,
        limit: usize,
    ) -> Result<crate::AgentTurnEventPage, ErrorInput> {
        if before_cursor.is_some() || !(1..=200).contains(&limit) {
            return Err("Exact Turn refresh returns one complete output window".into());
        }
        let store = self.read_session(session_id)?;
        let session = store.session(session_id).ok_or("Unknown history Session")?;
        let provider = session
            .provider_session_id
            .ok_or("Provider Session identity is unknown")?;
        let workspace = session
            .provider_workspace
            .ok_or("Provider Workspace identity is unknown")?;
        let turn = store.turn(turn_id).ok_or("Unknown history Turn")?;
        if turn.session_id != *session_id
            || !turn.status.is_terminal()
            || turn.provider_session_id.as_deref() != Some(&provider)
        {
            return Err("Only the same Session's ended Turn can be refreshed".into());
        }
        if turn.provider_turns.is_empty() {
            return Err("Exact native Turn binding is unavailable".into());
        }
        drop(store);
        self.restore_local(session_id.as_str(), None, limit)?;
        let mut request = AgentNativeHistoryRequest::latest(&provider, 50);
        request.scope = AgentNativeHistoryScope::ExactTurn;
        request.turn_id = Some(turn.provider_turns[0].provider_turn_id.clone());
        {
            let cache = self.history.session(session_id.as_str())?;
            let mut state = cache.lock()?;
            if state.provider_session_id.is_none() && state.workspace.is_none() {
                HistoryCache::bind(&mut state, &provider, &workspace);
            } else if state.provider_session_id.as_deref() != Some(&provider)
                || state.workspace.as_deref() != Some(&workspace)
            {
                return Err("Exact Turn refresh differs from the retained Provider binding".into());
            }
            request.window_generation = Some(state.generation);
            request.message_revisions = Some(state.message_revisions.clone());
        }
        let mut complete = AgentNativeHistoryPage {
            request: request.clone(),
            messages: Vec::new(),
            native_tool_bindings: Vec::new(),
            next_cursor: None,
            backwards_cursor: None,
            has_earlier: false,
            range_complete: true,
        };
        for native in turn.provider_turns {
            let mut scoped = request.clone();
            scoped.turn_id = Some(native.provider_turn_id);
            let mut pages = Vec::new();
            let mut observed_cursors = BTreeSet::new();
            loop {
                if !observed_cursors.insert(scoped.cursor.clone()) {
                    return Err(crate::agent_runtime::native_history::failure(
                        "Native Turn history cursor did not advance".into(),
                        &scoped,
                        "pagination",
                    ));
                }
                let page = match self.read_agent_history_page(
                    &session.adapter,
                    session_id.as_str(),
                    Path::new(&workspace),
                    session.model.as_deref().unwrap_or_default(),
                    scoped.clone(),
                )? {
                    AgentHistoryReadResult::Page(page) => page,
                    _ => return Err("Provider does not support exact native Turn history".into()),
                };
                scoped.cursor = page.next_cursor.clone();
                pages.push(page);
                if scoped.cursor.is_none() {
                    break;
                }
            }
            for page in pages.into_iter().rev() {
                complete.messages.extend(page.messages);
                complete
                    .native_tool_bindings
                    .extend(page.native_tool_bindings);
            }
        }
        self.finish_native_history_page(session_id.as_str(), complete)?;
        Ok(crate::AgentTurnEventPage {
            session_id: session_id.as_str().to_owned(),
            turn_id: turn_id.as_str().to_owned(),
            page: self
                .history
                .native_turn_page(session_id.as_str(), &request)?,
        })
    }
}

#[cfg(test)]
mod tests;
