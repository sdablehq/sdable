use super::*;

impl SessionStore {
    pub fn bind_turn_receipt(
        &mut self,
        turn_id: &TurnId,
        action_id: String,
    ) -> Result<(), SessionError> {
        let turn = self
            .turns
            .get(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if turn.status.is_terminal() || action_id.trim().is_empty() {
            return Err(SessionError::InvalidSessionTransition);
        }
        if let Some(existing) = self.pending_action_receipts.get(turn_id) {
            return if existing == &action_id {
                Ok(())
            } else {
                Err(SessionError::InvalidSessionTransition)
            };
        }
        self.pending_action_receipts
            .insert(turn_id.clone(), action_id);
        Ok(())
    }

    pub fn turn_for_action_receipt(&self, action_id: &str) -> Option<AgentTurn> {
        let mut matches = self.turns.values().filter(|turn| {
            turn.action_execution_id.as_deref() == Some(action_id)
                || self
                    .pending_action_receipts
                    .get(&turn.id)
                    .is_some_and(|id| id == action_id)
        });
        let turn = matches.next()?.clone();
        matches.next().is_none().then_some(turn)
    }

    pub fn pending_terminal_receipts(&self) -> Vec<(AgentTurn, String)> {
        self.pending_action_receipts
            .iter()
            .filter_map(|(id, action)| {
                self.turns
                    .get(id)
                    .filter(|turn| turn.status.is_terminal())
                    .map(|turn| (turn.clone(), action.clone()))
            })
            .collect()
    }

    pub fn acknowledge_turn_receipt(
        &mut self,
        turn_id: &TurnId,
        action_id: &str,
    ) -> Result<(), SessionError> {
        if self
            .pending_action_receipts
            .get(turn_id)
            .is_some_and(|id| id != action_id)
            || !self
                .turns
                .get(turn_id)
                .is_some_and(|turn| turn.status.is_terminal())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.pending_action_receipts.remove(turn_id);
        Ok(())
    }
}
