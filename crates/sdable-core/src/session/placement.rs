use super::*;

/// Optional association committed with a new session, independent of how it was opened.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SessionPlacement {
    Exploration {
        source: SessionId,
        space: String,
        title: String,
    },
}

impl SessionPlacement {
    pub fn source(&self) -> &SessionId {
        match self {
            Self::Exploration { source, .. } => source,
        }
    }
}

impl SessionStore {
    pub fn place_new_session(
        &mut self,
        command: &str,
        target: &SessionId,
        placement: &SessionPlacement,
    ) -> Result<(), SessionError> {
        let receipt = format!("{command}:placement");
        let payload = serde_json::to_string(placement).map_err(sqlite::persistence)?;
        if self.existing_command(&receipt, &payload)?.is_some() {
            return Err(SessionError::DuplicateCommand(receipt));
        }
        let session = self
            .session_for_open_command(command)
            .filter(|s| &s.id == target && !self.is_established_session(target))
            .ok_or(SessionError::InvalidSessionTransition)?;
        match placement {
            SessionPlacement::Exploration {
                source,
                space,
                title,
            } => {
                self.stage_exploration_dispatch(&receipt, &session, source, space, title)?;
            }
        }
        self.record_command(receipt, &payload, SessionCommandOutcome::Session(session));
        Ok(())
    }

    pub fn verify_session_placement(
        &self,
        command: &str,
        target: &SessionId,
        placement: Option<&SessionPlacement>,
    ) -> Result<(), SessionError> {
        let receipt = format!("{command}:placement");
        if let Some(placement) = placement {
            let payload = serde_json::to_string(placement).map_err(sqlite::persistence)?;
            if matches!(self.existing_command(&receipt, &payload)?,
                Some(SessionCommandOutcome::Session(session)) if &session.id == target)
            {
                return Ok(());
            }
        } else if !self.command_outcomes.contains_key(&receipt) {
            return Ok(());
        }
        Err(SessionError::CommandPayloadMismatch(receipt))
    }
}
