use super::*;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionKind {
    Questions,
    Form,
    Url,
    DefinitionRevision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionResult {
    Answered { response: Value },
    Ignored,
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionContinuation {
    pub command_id: String,
    pub turn_id: Option<TurnId>,
    pub error: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInteraction {
    #[serde(deserialize_with = "required_option")]
    pub source_call: Option<SessionInteractionSource>,
    pub interaction_id: String,
    pub project_id: ProjectId,
    pub source_session_id: Option<SessionId>,
    pub change_id: Option<ChangeId>,
    pub origin_turn_id: Option<TurnId>,
    pub kind: InteractionKind,
    pub payload: Value,
    pub deferred: bool,
    pub revision: u64,
    pub created_sequence: Option<u64>,
    pub result: Option<InteractionResult>,
    pub delivered_to_turn_id: Option<TurnId>,
    pub continuation: Option<InteractionContinuation>,
}

impl SessionInteraction {
    pub fn is_async_modal(&self) -> bool {
        !self.deferred
            && matches!(
                self.kind,
                InteractionKind::Questions | InteractionKind::Form | InteractionKind::Url
            )
    }
    pub(super) fn human_gate(&self) -> Option<&ChangeId> {
        if self.deferred
            && self.kind != InteractionKind::DefinitionRevision
            && !matches!(self.result, Some(InteractionResult::Answered { .. }))
        {
            self.change_id.as_ref()
        } else {
            None
        }
    }
}

impl SessionStore {
    pub fn unresolved_human_gates(
        &self,
        project: &ProjectId,
    ) -> impl Iterator<Item = (&ChangeId, &str)> {
        self.interactions
            .values()
            .filter(move |item| &item.project_id == project)
            .filter_map(|item| Some((item.human_gate()?, item.interaction_id.as_str())))
    }

    pub fn take_human_gate_changes(&mut self) -> BTreeMap<(ChangeId, String), bool> {
        std::mem::take(&mut self.human_gate_changes)
    }

    pub fn interaction(&self, id: &str) -> Option<SessionInteraction> {
        self.interactions.get(id).cloned()
    }

    pub fn interactions_for_session(&self, session: &SessionId) -> Vec<SessionInteraction> {
        let mut items = self
            .interactions
            .values()
            .filter(|item| item.source_session_id.as_ref() == Some(session))
            .cloned()
            .collect::<Vec<_>>();
        items.sort_by_key(|item| {
            (
                item.created_sequence.is_none(),
                item.created_sequence,
                item.interaction_id.clone(),
            )
        });
        items
    }

    pub fn interactions_for_change(&self, change: &ChangeId) -> Vec<SessionInteraction> {
        self.interactions
            .values()
            .filter(|item| item.change_id.as_ref() == Some(change))
            .cloned()
            .collect()
    }

    pub fn submit_interaction(
        &mut self,
        id: &str,
        session: &SessionId,
        turn: Option<&TurnId>,
        kind: InteractionKind,
        payload: Value,
        deferred: bool,
    ) -> Result<SessionInteraction, SessionError> {
        if id.trim().is_empty() {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(interaction_rejection(
                    "The request identity or source Turn is not accepting an interaction",
                )),
            );
        }
        let owner = self
            .sessions
            .get(session)
            .ok_or_else(|| SessionError::SessionNotFound(session.clone()))?;
        let created_sequence = self
            .interactions_for_session(session)
            .iter()
            .filter_map(|item| item.created_sequence)
            .max()
            .map_or(0, |last| last + 1);
        let proposed = SessionInteraction {
            source_call: None,
            interaction_id: id.into(),
            project_id: owner.project_id.clone(),
            source_session_id: Some(session.clone()),
            change_id: owner.change_id().cloned(),
            origin_turn_id: turn.cloned(),
            kind,
            payload,
            deferred,
            revision: 0,
            created_sequence: Some(created_sequence),
            result: None,
            delivered_to_turn_id: None,
            continuation: None,
        };
        if let Some(prior) = self.interactions.get(id) {
            if prior.source_session_id != proposed.source_session_id
                || prior.project_id != proposed.project_id
                || prior.change_id != proposed.change_id
                || prior.origin_turn_id != proposed.origin_turn_id
                || prior.kind != proposed.kind
                || prior.payload != proposed.payload
                || prior.deferred != proposed.deferred
            {
                return Err(SessionError::EventPayloadMismatch(id.into()).with_cause(
                    interaction_rejection(
                        "This interaction identity already belongs to different input",
                    ),
                ));
            }
            return Ok(prior.clone());
        }
        if let Some(turn) = turn {
            let actual = self
                .turns
                .get(turn)
                .ok_or_else(|| SessionError::TurnNotFound(turn.clone()))?;
            if &actual.session_id != session
                || actual.status.is_terminal()
                || actual.status == AgentTurnStatus::Cancelling
            {
                return Err(SessionError::InvalidSessionTransition.with_cause(
                    interaction_rejection(
                        "The request identity or source Turn is not accepting an interaction",
                    ),
                ));
            }
        }
        if let Some(change) = proposed.human_gate() {
            self.human_gate_changes
                .insert((change.clone(), id.into()), true);
        }
        self.interactions.insert(id.into(), proposed.clone());
        Ok(proposed)
    }

    pub fn process_interaction(
        &mut self,
        id: &str,
        expected_revision: u64,
        result: InteractionResult,
    ) -> Result<SessionInteraction, SessionError> {
        if !matches!(
            result,
            InteractionResult::Answered { .. } | InteractionResult::Ignored
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.set_interaction_result(id, expected_revision, result)
    }

    pub fn withdraw_interaction(
        &mut self,
        id: &str,
        session: &SessionId,
        expected_revision: u64,
    ) -> Result<SessionInteraction, SessionError> {
        if self
            .interactions
            .get(id)
            .and_then(|item| item.source_session_id.as_ref())
            != Some(session)
        {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(interaction_rejection(
                    "Only the source Session may withdraw this interaction",
                )),
            );
        }
        if self
            .interactions
            .get(id)
            .and_then(|item| item.result.as_ref())
            .is_some_and(|result| *result != InteractionResult::Withdrawn)
        {
            return Err(SessionError::EventPayloadMismatch(id.into()).with_cause(
                interaction_rejection(
                    "This interaction already has a Human result and can no longer be withdrawn",
                ),
            ));
        }
        self.set_interaction_result(id, expected_revision, InteractionResult::Withdrawn)
    }

    fn set_interaction_result(
        &mut self,
        id: &str,
        expected_revision: u64,
        result: InteractionResult,
    ) -> Result<SessionInteraction, SessionError> {
        let item = self
            .interactions
            .get_mut(id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if item.result.as_ref() == Some(&result) {
            return Ok(item.clone());
        }
        if item.revision != expected_revision {
            return Err(SessionError::StaleRevision {
                expected: expected_revision,
                actual: item.revision,
            });
        }
        if item.result.is_some() {
            return Err(SessionError::EventPayloadMismatch(id.into()));
        }
        let previous_gate = item.human_gate().cloned();
        item.result = Some(result);
        item.revision += 1;
        if let Some(change) = previous_gate
            && item.human_gate().is_none()
        {
            self.human_gate_changes.insert((change, id.into()), false);
        }
        Ok(item.clone())
    }

    pub fn interaction_continuation_for_turn(
        &self,
        source: &SessionId,
        turn: &TurnId,
    ) -> Option<SessionInteraction> {
        self.interactions
            .values()
            .find(|item| {
                item.source_session_id.as_ref() == Some(source)
                    && item.result.is_some()
                    && item.result != Some(InteractionResult::Withdrawn)
                    && item
                        .continuation
                        .as_ref()
                        .and_then(|continuation| continuation.turn_id.as_ref())
                        == Some(turn)
            })
            .cloned()
    }

    pub fn record_interaction_delivery(
        &mut self,
        id: &str,
        turn: &TurnId,
    ) -> Result<(), SessionError> {
        let receiver = self
            .turns
            .get(turn)
            .ok_or_else(|| SessionError::TurnNotFound(turn.clone()))?;
        let item = self
            .interactions
            .get_mut(id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if item.source_session_id.as_ref() != Some(&receiver.session_id) || item.result.is_none() {
            return Err(SessionError::InvalidSessionTransition);
        }
        if item.delivered_to_turn_id.is_none() {
            item.delivered_to_turn_id = Some(turn.clone());
        }
        Ok(())
    }

    pub fn record_interaction_dispatch_error(
        &mut self,
        source: &SessionId,
        turn: &TurnId,
        error: Option<Value>,
    ) {
        for item in self.interactions.values_mut() {
            if item.source_session_id.as_ref() == Some(source) {
                if let Some(intent) = item
                    .continuation
                    .as_mut()
                    .filter(|intent| intent.turn_id.as_ref() == Some(turn))
                {
                    intent.error = error.clone();
                }
            }
        }
    }

    pub fn record_interaction_continuation(
        &mut self,
        id: &str,
        continuation: InteractionContinuation,
    ) -> Result<SessionInteraction, SessionError> {
        let item = self
            .interactions
            .get_mut(id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if item.result.is_none() || item.result == Some(InteractionResult::Withdrawn) {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some(prior) = &item.continuation {
            if prior.command_id != continuation.command_id || prior.turn_id.is_some() {
                return if prior == &continuation {
                    Ok(item.clone())
                } else {
                    Err(SessionError::EventPayloadMismatch(id.into()))
                };
            }
        }
        item.continuation = Some(continuation);
        Ok(item.clone())
    }
}

#[cfg(test)]
mod tests;

fn interaction_rejection(message: &str) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
