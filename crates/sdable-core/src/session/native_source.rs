use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSourceAnchor {
    #[serde(deserialize_with = "required_option")]
    pub provider_session_id: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub provider_turn_id: Option<String>,
    pub assistant_event_id: String,
    pub after_part_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionInteractionSource {
    pub invocation_id: String,
    #[serde(deserialize_with = "required_option")]
    pub anchor: Option<SessionSourceAnchor>,
}

#[derive(Debug, Clone)]
pub(super) struct PlanVersionSource {
    pub turn: TurnId,
    pub plan_id: String,
    pub anchor: Option<SessionSourceAnchor>,
}

#[derive(Debug, Clone)]
pub(super) struct InitiativeVersionSource {
    pub turn: TurnId,
    pub initiative_id: String,
    pub version_id: String,
    pub anchor: Option<SessionSourceAnchor>,
}

impl SessionStore {
    pub fn changed_plan_sources<'a>(&'a self, previous: &'a Self) -> impl Iterator<Item = &'a str> {
        self.plan_sources.iter().filter_map(|(id, source)| {
            let anchor = source.anchor.as_ref()?;
            (previous
                .plan_sources
                .get(id)
                .and_then(|old| old.anchor.as_ref())
                != Some(anchor))
            .then_some(source.plan_id.as_str())
        })
    }

    pub fn changed_initiative_sources<'a>(
        &'a self,
        previous: &'a Self,
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.initiative_sources.iter().filter_map(|(id, source)| {
            let anchor = source.anchor.as_ref()?;
            (previous
                .initiative_sources
                .get(id)
                .and_then(|old| old.anchor.as_ref())
                != Some(anchor))
            .then_some((source.initiative_id.as_str(), source.version_id.as_str()))
        })
    }

    pub fn interaction_source_anchor(&self, request_id: &str) -> Option<SessionSourceAnchor> {
        if let Some(item) = self.interactions.get(request_id) {
            return item
                .source_call
                .as_ref()
                .and_then(|source| source.anchor.clone());
        }
        let fact = self.interaction_responses.get(request_id)?;
        let InteractionResponseValue::Validated { request, .. } = &fact.value else {
            return None;
        };
        if fact.kind != "permission" || request.get("kind")?.as_str()? != "permission" {
            return None;
        }
        let tool = request
            .pointer("/arguments/toolCall/toolCallId")?
            .as_str()?;
        let turn = self.turns.get(fact.turn_id.as_ref()?)?;
        if tool.is_empty()
            || turn.session_id != fact.session_id
            || fact.assistant_event_id.as_deref() != Some(turn.event_id.as_str())
            || fact.after_part_id.as_deref() != Some(tool)
        {
            return None;
        }
        Some(SessionSourceAnchor {
            provider_session_id: None,
            provider_turn_id: None,
            assistant_event_id: turn.event_id.clone(),
            after_part_id: tool.into(),
        })
    }

    pub fn record_provider_turns(
        &mut self,
        core_turn: &TurnId,
        provider_session: &str,
        observations: &[SessionProviderTurn],
    ) -> Result<bool, SessionError> {
        let original = self
            .turns
            .get(core_turn)
            .ok_or_else(|| SessionError::TurnNotFound(core_turn.clone()))?;
        if provider_session.is_empty()
            || original
                .provider_session_id
                .as_deref()
                .is_some_and(|id| id != provider_session)
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let mut merged = original.provider_turns.clone();
        for incoming in observations {
            if incoming.provider_turn_id.is_empty()
                || self.turns.values().any(|other| {
                    other.id != *core_turn
                        && other.session_id == original.session_id
                        && other.provider_session_id.as_deref() == Some(provider_session)
                        && other
                            .provider_turns
                            .iter()
                            .any(|turn| turn.provider_turn_id == incoming.provider_turn_id)
                })
            {
                return Err(SessionError::InvalidSessionTransition);
            }
            if let Some(prior) = merged
                .iter_mut()
                .find(|turn| turn.provider_turn_id == incoming.provider_turn_id)
            {
                if incoming.started_at_ms.is_some() {
                    prior.started_at_ms = incoming.started_at_ms;
                }
                if incoming.completed_at_ms.is_some() {
                    prior.completed_at_ms = incoming.completed_at_ms;
                }
                if incoming.duration_ms.is_some() {
                    prior.duration_ms = incoming.duration_ms;
                }
            } else {
                merged.push(incoming.clone());
            }
        }
        if observations.is_empty() {
            return Ok(false);
        }
        if original.provider_session_id.as_deref() == Some(provider_session)
            && original.provider_turns == merged
        {
            return Ok(false);
        }
        let turn = self.turns.get_mut(core_turn).unwrap();
        turn.provider_session_id = Some(provider_session.into());
        turn.provider_turns = merged;
        turn.revision += 1;
        Ok(true)
    }

    pub fn record_provider_duration(
        &mut self,
        core_turn: &TurnId,
        provider_session: &str,
        duration: Option<u64>,
    ) -> Result<bool, SessionError> {
        let turn = self
            .turns
            .get_mut(core_turn)
            .ok_or_else(|| SessionError::TurnNotFound(core_turn.clone()))?;
        if provider_session.is_empty()
            || turn
                .provider_session_id
                .as_deref()
                .is_some_and(|id| id != provider_session)
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if turn.provider_duration_ms == duration {
            return Ok(false);
        }
        turn.provider_session_id = Some(provider_session.into());
        turn.provider_duration_ms = duration;
        turn.revision += 1;
        Ok(true)
    }

    pub fn turn_for_provider_turn(
        &self,
        session: &SessionId,
        provider_session: &str,
        provider_turn: &str,
    ) -> Option<AgentTurn> {
        self.turns
            .values()
            .find(|turn| {
                &turn.session_id == session
                    && turn.provider_session_id.as_deref() == Some(provider_session)
                    && turn
                        .provider_turns
                        .iter()
                        .any(|native| native.provider_turn_id == provider_turn)
            })
            .cloned()
    }

    pub fn record_interaction_source(
        &mut self,
        id: &str,
        session: &SessionId,
        invocation: &str,
    ) -> Result<(), SessionError> {
        let item = self
            .interactions
            .get_mut(id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if item.source_session_id.as_ref() != Some(session) || invocation.is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some(prior) = &item.source_call {
            return if prior.invocation_id == invocation {
                Ok(())
            } else {
                Err(SessionError::EventPayloadMismatch(id.into()))
            };
        }
        item.source_call = Some(SessionInteractionSource {
            invocation_id: invocation.into(),
            anchor: None,
        });
        Ok(())
    }

    pub fn tool_source_turn(
        &self,
        session: &SessionId,
        invocation: &str,
    ) -> Result<Option<TurnId>, SessionError> {
        let interactions = self
            .interactions
            .values()
            .filter(|item| {
                item.source_session_id.as_ref() == Some(session)
                    && item
                        .source_call
                        .as_ref()
                        .is_some_and(|source| source.invocation_id == invocation)
            })
            .filter_map(|item| item.origin_turn_id.as_ref());
        let mut owner = self
            .plan_sources
            .get(invocation)
            .map(|source| &source.turn)
            .or_else(|| self.initiative_sources.get(invocation).map(|source| &source.turn))
            .filter(|turn| {
                self.turns
                    .get(*turn)
                    .is_some_and(|owner| &owner.session_id == session)
            });
        for turn in interactions {
            if owner.is_some_and(|prior| prior != turn) {
                return Err(SessionError::InvalidSessionTransition);
            }
            owner = Some(turn);
        }
        Ok(owner.cloned())
    }

    pub fn bind_tool_source(
        &mut self,
        session: &SessionId,
        core_turn: &TurnId,
        invocation: &str,
        provider_session: &str,
        provider_turn: &str,
        provider_item: &str,
    ) -> Result<bool, SessionError> {
        let turn = self
            .turn_for_provider_turn(session, provider_session, provider_turn)
            .filter(|turn| &turn.id == core_turn)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if invocation.is_empty() || provider_item.is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let anchor = SessionSourceAnchor {
            provider_session_id: Some(provider_session.into()),
            provider_turn_id: Some(provider_turn.into()),
            assistant_event_id: turn.event_id,
            after_part_id: provider_item.into(),
        };
        self.bind_source_anchor(session, core_turn, invocation, anchor, false)
    }

    pub fn bind_tool_source_to_part(
        &mut self,
        session: &SessionId,
        core_turn: &TurnId,
        invocation: &str,
        part_id: &str,
        message: &SessionEvent,
    ) -> Result<bool, SessionError> {
        let turn = self
            .turns
            .get(core_turn)
            .filter(|turn| &turn.session_id == session)
            .ok_or(SessionError::InvalidSessionTransition)?;
        let mut parts = message.parts.iter().filter(|part| part.id == part_id);
        let valid_part = parts
            .next()
            .is_some_and(|part| part.kind == SessionMessagePartKind::ToolCall)
            && parts.next().is_none();
        if invocation.is_empty()
            || part_id.is_empty()
            || message.event_id != turn.event_id
            || message.kind != SessionEventKind::AssistantMessage
            || !valid_part
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let anchor = SessionSourceAnchor {
            provider_session_id: None,
            provider_turn_id: None,
            assistant_event_id: turn.event_id.clone(),
            after_part_id: part_id.into(),
        };
        self.bind_source_anchor(session, core_turn, invocation, anchor, true)
    }

    fn bind_source_anchor(
        &mut self,
        session: &SessionId,
        core_turn: &TurnId,
        invocation: &str,
        anchor: SessionSourceAnchor,
        require_match: bool,
    ) -> Result<bool, SessionError> {
        let interactions: Vec<_> = self
            .interactions
            .values()
            .filter(|item| {
                item.source_session_id.as_ref() == Some(session)
                    && item.origin_turn_id.as_ref() == Some(core_turn)
                    && item
                        .source_call
                        .as_ref()
                        .is_some_and(|source| source.invocation_id == invocation)
            })
            .map(|item| item.interaction_id.clone())
            .collect();
        let plan = self
            .plan_sources
            .get_mut(invocation)
            .filter(|source| &source.turn == core_turn);
        let initiative = self
            .initiative_sources
            .get_mut(invocation)
            .filter(|source| &source.turn == core_turn);
        if plan
            .as_ref()
            .and_then(|source| source.anchor.as_ref())
            .is_some_and(|old| !anchors_compatible(old, &anchor))
            || initiative
                .as_ref()
                .and_then(|source| source.anchor.as_ref())
                .is_some_and(|old| !anchors_compatible(old, &anchor))
        {
            return Err(SessionError::EventPayloadMismatch(invocation.to_owned()));
        }
        if require_match && interactions.is_empty() && plan.is_none() && initiative.is_none() {
            return Err(SessionError::InvalidSessionTransition);
        }
        for id in &interactions {
            if self.interactions[id]
                .source_call
                .as_ref()
                .and_then(|source| source.anchor.as_ref())
                .is_some_and(|old| !anchors_compatible(old, &anchor))
                || self.interaction_responses.get(id).is_some_and(|response| {
                    response
                        .assistant_event_id
                        .as_ref()
                        .is_some_and(|id| id != &anchor.assistant_event_id)
                        || response
                            .after_part_id
                            .as_ref()
                            .is_some_and(|id| id != &anchor.after_part_id)
                })
            {
                return Err(SessionError::EventPayloadMismatch(id.clone()));
            }
        }
        let mut changed = false;
        if let Some(source) = plan.filter(|source| source.anchor.is_none()) {
            source.anchor = Some(anchor.clone());
            changed = true;
        }
        if let Some(source) = initiative.filter(|source| source.anchor.is_none()) {
            source.anchor = Some(anchor.clone());
            changed = true;
        }
        for id in interactions {
            let source = self
                .interactions
                .get_mut(&id)
                .unwrap()
                .source_call
                .as_mut()
                .unwrap();
            if source.anchor.is_none() {
                changed = true;
                source.anchor = Some(anchor.clone());
            }
            if let Some(response) = self.interaction_responses.get_mut(&id) {
                changed |=
                    response.assistant_event_id.is_none() || response.after_part_id.is_none();
                response.assistant_event_id = Some(anchor.assistant_event_id.clone());
                response.after_part_id = Some(anchor.after_part_id.clone());
            }
        }
        Ok(changed)
    }
}

fn anchors_compatible(old: &SessionSourceAnchor, new: &SessionSourceAnchor) -> bool {
    old.assistant_event_id == new.assistant_event_id
        && old.after_part_id == new.after_part_id
        && !matches!((&old.provider_session_id, &new.provider_session_id), (Some(a), Some(b)) if a != b)
        && !matches!((&old.provider_turn_id, &new.provider_turn_id), (Some(a), Some(b)) if a != b)
}

#[cfg(test)]
mod tests;
