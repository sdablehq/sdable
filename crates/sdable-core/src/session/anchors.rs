use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionAnchorKind {
    HistoricalOccurrence,
    UserMessage,
    HumanCommand,
    AssistantTurn,
    DefinitionCandidateTool,
    InteractionResponse,
    DelegatedMessage,
    DelegatedStop,
    DelegatedResult,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionAnchor {
    pub event_id: String,
    pub session_id: SessionId,
    pub sequence: u64,
    pub turn_id: Option<TurnId>,
    pub kind: SessionAnchorKind,
    pub source: Option<SessionMessageSource>,
    pub provider_turn_id: Option<String>,
    pub interrupted: bool,
    pub replaces_event_id: Option<String>,
    pub active: bool,
}

impl SessionAnchorKind {
    fn is_human_input(self) -> bool {
        matches!(self, Self::UserMessage | Self::HumanCommand)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionProposal {
    pub event_id: String,
    pub session_id: SessionId,
    pub origin_turn_id: Option<TurnId>,
    pub sequence: u64,
    pub review: DefinitionReviewBundle,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_commit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedDefinitionReview {
    pub proposal: DefinitionProposal,
    pub basis: DefinitionConfirmationBasis,
    pub superseded: bool,
}

impl SessionStore {
    pub fn anchors_for_session(&self, session: &SessionId) -> Vec<SessionAnchor> {
        self.anchors.get(session).cloned().unwrap_or_default()
    }

    pub fn anchor(&self, session: &SessionId, event_id: &str) -> Option<SessionAnchor> {
        self.anchors
            .get(session)?
            .iter()
            .find(|anchor| anchor.event_id == event_id)
            .cloned()
    }

    pub fn latest_anchor_sequence(&self, session: &SessionId) -> Option<u64> {
        self.anchors
            .get(session)
            .and_then(|anchors| anchors.last())
            .map(|anchor| anchor.sequence)
    }

    pub(super) fn append_anchor(
        &mut self,
        mut anchor: SessionAnchor,
    ) -> Result<SessionAnchor, SessionError> {
        if !self.sessions.contains_key(&anchor.session_id) {
            return Err(SessionError::SessionNotFound(anchor.session_id));
        }
        if self.sessions[&anchor.session_id].status == SessionStatus::Archived
            && anchor.kind != SessionAnchorKind::InteractionResponse
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if anchor.event_id.trim().is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some(existing) = self
            .anchors
            .values()
            .flatten()
            .find(|stored| stored.event_id == anchor.event_id)
        {
            return if existing.session_id == anchor.session_id
                && existing.turn_id == anchor.turn_id
                && existing.kind == anchor.kind
                && existing.source == anchor.source
                && existing.provider_turn_id == anchor.provider_turn_id
                && existing.interrupted == anchor.interrupted
                && existing.replaces_event_id == anchor.replaces_event_id
                && existing.active == anchor.active
            {
                Ok(existing.clone())
            } else {
                Err(SessionError::EventPayloadMismatch(anchor.event_id))
            };
        }
        anchor.sequence = self
            .latest_anchor_sequence(&anchor.session_id)
            .map_or(0, |last| last + 1);
        self.anchors
            .entry(anchor.session_id.clone())
            .or_default()
            .push(anchor.clone());
        Ok(anchor)
    }

    #[cfg(test)]
    pub(crate) fn seed_test_anchor(
        &mut self,
        session: &SessionId,
        event_id: &str,
        kind: SessionAnchorKind,
        source: Option<SessionMessageSource>,
    ) -> SessionAnchor {
        self.append_anchor(SessionAnchor {
            event_id: event_id.into(),
            session_id: session.clone(),
            sequence: 0,
            turn_id: None,
            kind,
            source,
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
            active: true,
        })
        .expect("seed anchor")
    }

    pub fn admit_human_anchor(
        &mut self,
        session: &SessionId,
        input_id: &TurnId,
        event_id: &str,
        kind: SessionAnchorKind,
        source: SessionMessageSource,
        display_title_text: &str,
    ) -> Result<SessionAnchor, SessionError> {
        if !kind.is_human_input()
            || (!self
                .turns
                .get(input_id)
                .is_some_and(|turn| &turn.session_id == session)
                && !self.message_queues.get(session).is_some_and(|queue| {
                    queue
                        .messages
                        .iter()
                        .any(|message| &message.turn_id == input_id)
                }))
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let anchor = self.append_anchor(SessionAnchor {
            event_id: event_id.into(),
            session_id: session.clone(),
            sequence: 0,
            turn_id: Some(input_id.clone()),
            kind,
            source: Some(source),
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
            active: true,
        })?;
        if let Some(owner) = self.sessions.get_mut(session)
            && owner.title.is_none()
            && let Some(title) = session_title(display_title_text)
        {
            owner.title = Some(title);
            owner.revision += 1;
        }
        Ok(anchor)
    }

    pub(super) fn settle_assistant_anchor_internal(
        &mut self,
        turn_id: &TurnId,
        provider_turn_id: Option<String>,
        interrupted: bool,
        replaces_event_id: Option<String>,
    ) -> Result<SessionAnchor, SessionError> {
        let turn = self
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        self.append_anchor(SessionAnchor {
            event_id: turn.event_id.clone(),
            session_id: turn.session_id.clone(),
            sequence: 0,
            turn_id: Some(turn_id.clone()),
            kind: SessionAnchorKind::AssistantTurn,
            source: None,
            provider_turn_id,
            interrupted,
            replaces_event_id,
            active: true,
        })
    }
}
