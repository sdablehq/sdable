use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPartCategory {
    pub provider_session_id: String,
    pub provider_turn_id: String,
    pub provider_item_id: String,
    pub part_id: String,
    pub part_kind: SessionMessagePartKind,
    pub activity_kind: SessionActivityKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordinal: Option<u64>,
}

impl SessionPartCategory {
    pub(super) fn validate(
        &self,
        turn: &AgentTurn,
        provider_session: &str,
    ) -> Result<(), SessionError> {
        let valid_kind = match self.activity_kind {
            SessionActivityKind::Thinking | SessionActivityKind::ReasoningSummary => {
                self.part_kind == SessionMessagePartKind::Reasoning
            }
            SessionActivityKind::ApprovalReview | SessionActivityKind::ContextCompaction => {
                self.part_kind == SessionMessagePartKind::ToolCall
            }
        };
        if provider_session.is_empty()
            || self.provider_session_id != provider_session
            || turn.provider_session_id.as_deref() != Some(provider_session)
            || self.provider_turn_id.is_empty()
            || self.provider_item_id.is_empty()
            || self.part_id.is_empty()
            || !turn
                .provider_turns
                .iter()
                .any(|native| native.provider_turn_id == self.provider_turn_id)
            || !valid_kind
        {
            return Err(SessionError::InvalidSessionTransition.with_cause(
                crate::error::ErrorInput::message(
                    "Part category has no exact dispatched native identity or valid category kind",
                ),
            ));
        }
        Ok(())
    }
}

impl SessionStore {
    pub fn record_part_categories(
        &mut self,
        turn: &TurnId,
        provider_session_id: &str,
        categories: &[SessionPartCategory],
    ) -> Result<bool, SessionError> {
        let owner = self
            .turns
            .get(turn)
            .ok_or_else(|| SessionError::TurnNotFound(turn.clone()))?;
        let mut next = self.part_categories.get(turn).cloned().unwrap_or_default();
        for category in categories {
            category.validate(owner, provider_session_id)?;
            if let Some(previous) = next.iter_mut().find(|old| old.part_id == category.part_id) {
                if previous.provider_session_id != category.provider_session_id
                    || previous.provider_turn_id != category.provider_turn_id
                    || previous.provider_item_id != category.provider_item_id
                    || previous.part_kind != category.part_kind
                    || (previous.part_kind == SessionMessagePartKind::Reasoning
                        && previous.activity_kind != category.activity_kind)
                    || (previous.ordinal.is_some()
                        && category.ordinal.is_some()
                        && previous.ordinal != category.ordinal)
                {
                    return Err(SessionError::EventPayloadMismatch(category.part_id.clone()).with_cause(
                        crate::error::ErrorInput::message("Part category conflicts with the observed identity or reasoning channel")
                    ));
                }
                let ordinal = category.ordinal.or(previous.ordinal);
                *previous = category.clone();
                previous.ordinal = ordinal;
            } else {
                next.push(category.clone());
            }
        }
        if next.is_empty() || self.part_categories.get(turn) == Some(&next) {
            return Ok(false);
        }
        self.part_categories.insert(turn.clone(), next);
        self.turns
            .get_mut(turn)
            .expect("validated Turn owner")
            .revision += 1;
        Ok(true)
    }

    pub fn part_categories_for_session(&self, session: &SessionId) -> Vec<SessionPartCategory> {
        self.part_categories
            .iter()
            .filter(|(turn, _)| {
                self.turns
                    .get(*turn)
                    .is_some_and(|owner| &owner.session_id == session)
            })
            .flat_map(|(_, categories)| categories.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests;
