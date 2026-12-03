use super::*;
use sdable_core::session::TurnId;

impl SessionController {
    pub fn cancel_preview_turn(
        &self,
        project_id: &ProjectId,
        session_id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<(), ErrorInput> {
        let mut should_signal = false;
        self.mutate_turn_state(turn_id, |store| {
            let session = store.session(session_id).ok_or_else(|| {
                sdable_core::session::SessionError::SessionNotFound(session_id.clone())
            })?;
            if session.project_id != *project_id {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            let turn = store
                .turn(turn_id)
                .ok_or_else(|| sdable_core::session::SessionError::TurnNotFound(turn_id.clone()))?;
            if turn.session_id != *session_id {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            if turn.status.is_terminal() {
                return Ok(());
            }

            self.turn_authority.apply(
                store,
                TurnLifecycleCommand::Cancelling {
                    turn_id: turn_id.clone(),
                },
            )?;
            store.pause_message_queue(session_id, None);
            should_signal = true;
            Ok(())
        })?;

        if should_signal {
            self.notify_queue_change_by_id(session_id);
            let turns = self
                .active_turns
                .lock()
                .map_err(|_| "Session Controller turn lock poisoned")?;
            if let Some(turn) = turns.values().find(|turn| {
                turn.project_id == *project_id
                    && turn.session_id == *session_id
                    && turn.turn_id == *turn_id
            }) {
                let _ = turn.cancel.send(());
            }
        }
        Ok(())
    }

    pub fn preview_turn_settled(
        &self,
        project_id: &ProjectId,
        session_id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<bool, ErrorInput> {
        let store = self.read_turn_state(turn_id)?;
        let session = store.session(session_id).ok_or_else(|| {
            sdable_core::session::SessionError::SessionNotFound(session_id.clone())
        })?;
        if session.project_id != *project_id {
            return Err(sdable_core::session::SessionError::InvalidSessionTransition.into());
        }
        let turn = store
            .turn(turn_id)
            .ok_or_else(|| sdable_core::session::SessionError::TurnNotFound(turn_id.clone()))?;
        if turn.session_id != *session_id {
            return Err(sdable_core::session::SessionError::InvalidSessionTransition.into());
        }
        if !turn.status.is_terminal() {
            return Ok(false);
        }
        drop(store);

        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        Ok(!turns.values().any(|active| {
            active.project_id == *project_id
                && active.session_id == *session_id
                && active.turn_id == *turn_id
        }))
    }
}

#[cfg(test)]
#[path = "preview_takeover/tests.rs"]
mod tests;
