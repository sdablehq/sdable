use super::*;

#[cfg(test)]
mod tests;

impl SessionStore {
    pub fn record_provider_session(
        &mut self,
        session_id: &SessionId,
        provider_session_id: String,
        provider_workspace: String,
    ) -> Result<AgentSession, SessionError> {
        let session = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        if session.provider_session_id.as_deref() != Some(provider_session_id.as_str())
            || session.provider_workspace.as_deref() != Some(provider_workspace.as_str())
        {
            session.provider_session_id = Some(provider_session_id);
            session.provider_workspace = Some(provider_workspace);
            session.revision += 1;
        }
        Ok(session.clone())
    }

    pub fn record_model_selection(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
    ) -> Result<AgentSession, SessionError> {
        let session = self
            .sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        let model = model.trim().to_string();
        let reasoning_effort = reasoning_effort
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let service_tier = service_tier
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let payload = format!(
            "model-selection|{}|{}|{}|{:?}|{:?}",
            session_id.as_str(),
            expected_revision,
            model,
            reasoning_effort,
            service_tier
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(session) => Ok(session),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        if session.revision != expected_revision {
            return Err(SessionError::StaleRevision {
                expected: expected_revision,
                actual: session.revision,
            });
        }
        if session.status == SessionStatus::Archived || model.is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let session = self
            .sessions
            .get_mut(session_id)
            .expect("session checked above");
        session.model = Some(model);
        session.reasoning_effort = reasoning_effort;
        session.service_tier = service_tier;
        session.revision += 1;
        let result = session.clone();
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(result.clone()),
        );
        Ok(result)
    }

    pub fn mark_read(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
        read_through_sequence: Option<u64>,
    ) -> Result<AgentSession, SessionError> {
        let session = self
            .sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        let payload = format!(
            "read|{}|{}|{:?}",
            session_id.as_str(),
            expected_revision,
            read_through_sequence
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(session) => Ok(session),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        let latest = self.latest_anchor_sequence(session_id);
        if let Some(requested) = read_through_sequence
            && latest.is_none_or(|latest| requested > latest)
        {
            return Err(SessionError::ReadBeyondTranscript {
                requested,
                latest: latest.unwrap_or(0),
            });
        }
        let should_advance = match (session.last_read_sequence, read_through_sequence) {
            (_, None) => false,
            (Some(previous), Some(next)) => next > previous,
            (None, Some(_)) => true,
        };
        let result = if should_advance {
            let session = self
                .sessions
                .get_mut(session_id)
                .expect("session checked above");
            session.last_read_sequence = read_through_sequence;
            session.revision += 1;
            session.clone()
        } else {
            session
        };
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(result.clone()),
        );
        Ok(result)
    }

    pub fn unread_event_count(&self, session_id: &SessionId) -> usize {
        if self
            .sessions
            .get(session_id)
            .is_some_and(|session| session.parent_session_id.is_some())
        {
            return 0;
        }
        let Some(anchors) = self.anchors.get(session_id) else {
            return 0;
        };
        let last_read = self
            .sessions
            .get(session_id)
            .and_then(|session| session.last_read_sequence);
        anchors
            .iter()
            .filter(|anchor| {
                anchor.active
                    && anchor.source != Some(SessionMessageSource::Delegated)
                    && last_read.is_none_or(|sequence| anchor.sequence > sequence)
            })
            .count()
    }

    pub(super) fn existing_command(
        &self,
        command_id: &str,
        payload: &str,
    ) -> Result<Option<SessionCommandOutcome>, SessionError> {
        let payload_hash = stable_id(payload);
        match self.command_payloads.get(command_id) {
            None => Ok(None),
            Some(previous) if previous == &payload_hash => {
                Ok(self.command_outcomes.get(command_id).cloned())
            }
            Some(_) => Err(SessionError::CommandPayloadMismatch(command_id.to_string()).with_cause(
                crate::error::ErrorInput::source(crate::error::OperationRejection {
                    message: "This command identity already belongs to different input; reuse its original payload or submit a new operation identity".into(),
                    data: None,
                    source: None,
                }),
            )),
        }
    }

    pub(super) fn record_command(
        &mut self,
        command_id: String,
        payload: &str,
        outcome: SessionCommandOutcome,
    ) {
        self.command_payloads
            .insert(command_id.clone(), stable_id(payload));
        self.command_outcomes.insert(command_id, outcome);
    }
}
