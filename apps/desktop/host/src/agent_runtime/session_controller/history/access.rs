use super::*;

impl SessionController {
    pub fn history_read_required(
        &self,
        session_id: &str,
        cursor: Option<&str>,
        retry: bool,
    ) -> Result<bool, ErrorInput> {
        self.restore_local(session_id, cursor, 0)?;
        self.history.needs_provider_read(session_id, cursor, retry)
    }

    pub(in crate::agent_runtime::session_controller) fn enter_history_turn(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        self.restore_local(session_id, None, 0)?;
        self.history.enter_turn(session_id)
    }

    pub(in crate::agent_runtime::session_controller) fn leave_history_turn(
        &self,
        session_id: &str,
    ) {
        self.history.leave_turn(session_id);
    }
    pub fn read_agent_history_page(
        &self,
        adapter: &str,
        session_id: &str,
        cwd: &Path,
        model: &str,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let id = SessionId::from(session_id.to_owned());
        let store = self.read_session(&id)?;
        let session = store.session(&id).ok_or("Unknown history Session")?;
        if session.provider_session_id.as_deref() != Some(&request.session_id)
            || session.provider_workspace.as_deref() != cwd.to_str()
        {
            return Err("Native history read differs from the persisted Provider binding".into());
        }
        if let Some(native_turn) = &request.turn_id {
            if !store
                .turn_for_provider_turn(&id, &request.session_id, native_turn)
                .is_some_and(|turn| turn.status.is_terminal())
            {
                return Err("Exact native Turn has no terminal Core binding".into());
            }
        }
        let permission = store
            .turns_for_session(&id)
            .into_iter()
            .max_by(|a, b| (a.started_at_ms, &a.id).cmp(&(b.started_at_ms, &b.id)))
            .and_then(|turn| turn.permission_mode);
        drop(store);
        let permission = permission
            .map(|mode| serde_json::from_value(json!(mode)))
            .transpose()
            .map_err(ErrorInput::source)?
            .unwrap_or(agents::AgentPermissionMode::RequestApproval);
        self.runtime
            .read_native_history_page(adapter, session_id, cwd, model, permission, request)
    }
    pub fn agent_history_read_mode(
        &self,
        adapter: &str,
        session_id: &str,
        model: &str,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        let id = SessionId::from(session_id.to_owned());
        let store = self.read_session(&id)?;
        let permission = store
            .turns_for_session(&id)
            .into_iter()
            .max_by(|a, b| (a.started_at_ms, &a.id).cmp(&(b.started_at_ms, &b.id)))
            .and_then(|turn| turn.permission_mode);
        drop(store);
        let permission = permission
            .map(|mode| serde_json::from_value(json!(mode)))
            .transpose()
            .map_err(ErrorInput::source)?
            .unwrap_or(agents::AgentPermissionMode::RequestApproval);
        self.runtime
            .history_read_mode(adapter, session_id, model, permission)
    }
    pub fn read_agent_history_replay(
        &self,
        adapter: &str,
        session_id: &str,
        cwd: &Path,
        model: &str,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let id = SessionId::from(session_id.to_owned());
        let store = self.read_session(&id)?;
        let session = store.session(&id).ok_or("Unknown history Session")?;
        let provider_session_id = session
            .provider_session_id
            .as_deref()
            .ok_or("Provider Session identity is unknown")?;
        if session.provider_workspace.as_deref() != cwd.to_str() {
            return Err("History replay differs from the persisted Provider binding".into());
        }
        let permission = store
            .turns_for_session(&id)
            .into_iter()
            .max_by(|a, b| (a.started_at_ms, &a.id).cmp(&(b.started_at_ms, &b.id)))
            .and_then(|turn| turn.permission_mode);
        drop(store);
        let permission = permission
            .map(|mode| serde_json::from_value(json!(mode)))
            .transpose()
            .map_err(ErrorInput::source)?
            .unwrap_or(agents::AgentPermissionMode::RequestApproval);
        self.runtime.read_full_history(
            adapter,
            session_id,
            provider_session_id,
            cwd,
            model,
            permission,
        )
    }
    pub fn begin_history_load(
        &self,
        session_id: &str,
        provider_session_id: &str,
        workspace: &str,
        retry: bool,
    ) -> Result<bool, ErrorInput> {
        let id = SessionId::from(session_id.to_owned());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut joined_in_flight = false;
        loop {
            let admitted = {
                let store = self.read_session(&id)?;
                if store
                    .message_queue(&id)
                    .map_err(ErrorInput::message)?
                    .messages
                    .iter()
                    .any(|message| {
                        message.state == sdable_core::session::QueueMessageState::Steering
                    })
                {
                    return Ok(false);
                }
                if self.history.cached_read(session_id, retry)? {
                    return Ok(false);
                }
                self.history.try_begin_load(
                    session_id,
                    provider_session_id,
                    workspace,
                    retry,
                    joined_in_flight,
                )?
            };
            if let Some(started) = admitted {
                if started {
                    if let Err(error) = self
                        .wait_for_idle_release(session_id, retry)
                        .and_then(|()| self.runtime.register_history_session(session_id))
                    {
                        let mut error =
                            sdable_core::error::ErrorScope::named("agentTransportFailed")
                                .capture(error);
                        if let Err(handling) = self.history.finish_load_with_error(
                            session_id,
                            error.clone().into(),
                            true,
                        ) {
                            error.handling_failed(
                                sdable_core::error::ErrorScope::named("errorHandlingFailed")
                                    .capture(handling),
                            );
                        }
                        return Err(error.into());
                    }
                }
                return Ok(started);
            }
            self.history.wait_for_load(session_id, deadline)?;
            joined_in_flight = true;
        }
    }

    pub fn finish_history_load(
        &self,
        session_id: &str,
        result: Result<Vec<SessionEvent>, (String, bool)>,
    ) -> Result<(), ErrorInput> {
        self.history.finish_load(session_id, result)
    }

    pub fn finish_history_load_with_error(
        &self,
        session_id: &str,
        error: ErrorInput,
        retryable: bool,
    ) -> Result<(), ErrorInput> {
        self.history
            .finish_load_with_error(session_id, error, retryable)
    }

    pub(crate) fn project_history_inputs(
        &self,
        session_id: &SessionId,
        messages: Vec<crate::agent_runtime::ReplayedMessage>,
    ) -> Result<crate::agent_runtime::input_replay::ProjectedHistory, ErrorInput> {
        let store = self.read_session(session_id)?;
        super::super::part_categories::project(&store, session_id, messages)
    }

    pub(crate) fn finish_projected_history_load(
        &self,
        session_id: &str,
        projected: crate::agent_runtime::input_replay::ProjectedHistory,
    ) -> Result<(), ErrorInput> {
        let session = SessionId::from(session_id.to_owned());
        let committed = self.with_session_owned(&session, |store| {
            let previous = store.clone();
            let mut next = previous.clone();
            let changed = Self::apply_replayed_tool_observations(
                &mut next,
                &session,
                &projected.tool_observations,
            )?;
            let entries = local::replay_entries(&session, &previous, &projected, true);
            next.stage_recovered_history(&session, entries, false)?;
            store.persist(next)?;
            Ok(changed.then(|| (previous, store.clone())))
        })?;
        if let Some((previous, next)) = committed {
            self.publish_native_observation_changes(&previous, &next, &session)?;
        }
        self.publish_recovered_history(&session, projected.matched_input_turn_ids)
    }

    pub fn set_history_resume_only(&self, session_id: &str) -> Result<(), ErrorInput> {
        self.history.set_resume_only(session_id)
    }

    pub fn append_history_input(
        &self,
        session_id: &str,
        event: SessionEvent,
    ) -> Result<(), ErrorInput> {
        self.history.append_input(session_id, event)
    }

    pub(crate) fn append_history_steering(
        &self,
        session_id: &str,
        event: SessionEvent,
        boundary: crate::AgentSteeringBoundary,
    ) -> Result<(), ErrorInput> {
        self.history
            .append_visible_input(session_id, event, Some(boundary))
    }

    pub fn finish_history_assistant(
        &self,
        session_id: &str,
        event_id: &str,
        interrupted: bool,
        provider_turn_id: Option<String>,
    ) -> Result<(), ErrorInput> {
        self.history
            .finish_assistant(session_id, event_id, interrupted, provider_turn_id)
    }

    pub fn set_final_history_assistant(
        &self,
        session_id: &str,
        event_id: &str,
        content: String,
        parts: Vec<SessionMessagePart>,
    ) -> Result<(), ErrorInput> {
        self.history
            .set_final_assistant(session_id, event_id, content, parts)
    }

    pub fn replace_corrected_history_turn(
        &self,
        session_id: &str,
        old_user_id: &str,
        old_assistant_id: &str,
        corrected_user: SessionEvent,
        assistant_id: &str,
    ) -> Result<(), ErrorInput> {
        self.history.replace_corrected_turn(
            session_id,
            old_user_id,
            old_assistant_id,
            corrected_user,
            assistant_id,
        )
    }

    pub fn history_page_with_messages(
        &self,
        session_id: &str,
        before_cursor: Option<&str>,
        limit: usize,
    ) -> Result<(crate::AgentEventPage, Arc<Vec<SessionEvent>>), ErrorInput> {
        self.restore_local(session_id, before_cursor, limit.min(200))?;
        self.history
            .page_with_messages(session_id, before_cursor, limit)
    }

    pub fn history_part_page(
        &self,
        session_id: &str,
        event_id: &str,
        before_index: Option<usize>,
        limit: usize,
    ) -> Result<crate::AgentPartPage, ErrorInput> {
        self.history
            .part_page(session_id, event_id, before_index, limit)
    }

    pub fn history_content_range(
        &self,
        session_id: &str,
        event_id: &str,
        part_id: Option<&str>,
        field: crate::AgentContentField,
        index: Option<usize>,
        offset: usize,
        max_bytes: usize,
    ) -> Result<crate::AgentContentRange, ErrorInput> {
        self.history.content_range(
            session_id, event_id, part_id, field, index, offset, max_bytes,
        )
    }

    pub fn history_page(
        &self,
        session_id: &str,
        before_cursor: Option<&str>,
        limit: usize,
    ) -> Result<crate::AgentEventPage, ErrorInput> {
        self.restore_local(session_id, before_cursor, limit.min(200))?;
        self.history.page(session_id, before_cursor, limit)
    }

    pub fn history_message_count(&self, session_id: &str) -> Result<usize, ErrorInput> {
        self.restore_local(session_id, None, 0)?;
        self.history.message_count(session_id)
    }

    pub fn history_messages(
        &self,
        session_id: &str,
    ) -> Result<(Vec<SessionEvent>, crate::AgentHistoryStatus), ErrorInput> {
        self.restore_local(session_id, None, usize::MAX)?;
        self.history.messages(session_id)
    }
}
