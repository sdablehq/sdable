use super::*;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionResponseValue {
    Validated {
        request: Value,
        response: Value,
    },
    LegacyRendered {
        history_text: String,
        question_answers: Option<Value>,
    },
    LegacyPermission {
        request: Value,
        response: Value,
        history_text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionResponseFact {
    pub request_id: String,
    pub session_id: SessionId,
    pub turn_id: Option<TurnId>,
    pub event_id: String,
    pub sequence: u64,
    pub kind: String,
    pub value: InteractionResponseValue,
    pub assistant_event_id: Option<String>,
    pub after_part_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InteractionResponseAdmission {
    pub fact: InteractionResponseFact,
    pub created: bool,
}

impl SessionStore {
    pub fn interaction_response(&self, request_id: &str) -> Option<InteractionResponseFact> {
        self.interaction_responses.get(request_id).cloned()
    }

    pub fn interaction_responses_for_session(
        &self,
        session: &SessionId,
    ) -> Vec<InteractionResponseFact> {
        self.interaction_responses
            .values()
            .filter(|fact| &fact.session_id == session)
            .cloned()
            .collect()
    }

    pub fn record_interaction_response(
        &mut self,
        request_id: &str,
        session: &SessionId,
        turn_id: Option<&TurnId>,
        kind: &str,
        request: Value,
        response: Value,
        after_part: Option<(&str, &str)>,
    ) -> Result<InteractionResponseAdmission, SessionError> {
        if request_id.trim().is_empty() || kind.trim().is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let event_id = format!("user-input:{request_id}");
        let interaction = self.interactions.get(request_id);
        if interaction.is_some_and(|item| item.source_session_id.as_ref() != Some(session)) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let fixed_source = interaction
            .and_then(|item| item.source_call.as_ref())
            .and_then(|source| source.anchor.as_ref());
        if let Some(fixed) = fixed_source {
            if after_part.is_some_and(|(event, part)| {
                event != fixed.assistant_event_id || part != fixed.after_part_id
            }) {
                return Err(SessionError::EventPayloadMismatch(request_id.into()));
            }
        }
        let after_part = fixed_source
            .map(|source| {
                (
                    source.assistant_event_id.as_str(),
                    source.after_part_id.as_str(),
                )
            })
            .or(after_part);
        let durable_source = interaction.is_some();
        let turn = turn_id.and_then(|id| self.turns.get(id));
        if turn.is_some_and(|turn| &turn.session_id != session) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let audit_turn = turn.map(|turn| turn.id.clone());
        let proposed = InteractionResponseFact {
            request_id: request_id.into(),
            session_id: session.clone(),
            turn_id: audit_turn.clone(),
            event_id: event_id.clone(),
            sequence: 0,
            kind: kind.into(),
            value: InteractionResponseValue::Validated { request, response },
            assistant_event_id: after_part.map(|(id, _)| id.into()),
            after_part_id: after_part.map(|(_, id)| id.into()),
        };
        if let Some(prior) = self.interaction_responses.get(request_id) {
            return if prior.session_id == proposed.session_id
                && (durable_source || prior.turn_id == proposed.turn_id)
                && prior.kind == proposed.kind
                && prior.value == proposed.value
                && (durable_source || (prior.assistant_event_id == proposed.assistant_event_id && prior.after_part_id == proposed.after_part_id))
            {
                Ok(InteractionResponseAdmission {
                    fact: prior.clone(),
                    created: false,
                })
            } else {
                Err(SessionError::EventPayloadMismatch(event_id))
            };
        }
        if !durable_source
            && turn.is_none_or(|turn| {
                turn.status.is_terminal() || turn.status == AgentTurnStatus::Cancelling
            })
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some((assistant_id, part_id)) = after_part {
            if turn.is_none_or(|turn| assistant_id != turn.event_id) || part_id.trim().is_empty() {
                return Err(SessionError::InvalidSessionTransition);
            }
        }
        let anchor = self.append_anchor(SessionAnchor {
            event_id,
            session_id: session.clone(),
            sequence: 0,
            turn_id: audit_turn,
            kind: SessionAnchorKind::InteractionResponse,
            source: Some(SessionMessageSource::Sdable),
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
            active: true,
        })?;
        let fact = InteractionResponseFact {
            sequence: anchor.sequence,
            ..proposed
        };
        self.interaction_responses
            .insert(request_id.into(), fact.clone());
        Ok(InteractionResponseAdmission {
            fact,
            created: true,
        })
    }
}
