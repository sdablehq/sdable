use super::*;
use sdable_core::session::{AgentIntent, AgentTurn, TurnId};

pub(in crate::commands) struct WorkerResultSource {
    turn: TurnId,
    started_at_ms: u64,
}

impl WorkerResultSource {
    pub(in crate::commands) fn for_parent(parent: &AgentSession, turn: &AgentTurn) -> Option<Self> {
        (parent.trigger?.intent() == AgentIntent::Execute).then(|| Self {
            turn: turn.id.clone(),
            started_at_ms: turn.started_at_ms,
        })
    }

    pub(in crate::commands) fn handed_off(
        &self,
        state: &RegistryState,
        parent: &AgentSession,
    ) -> Result<bool, ErrorInput> {
        let (Some(change), Some(attempt)) = (parent.change_id(), parent.attempt_id.as_ref()) else {
            return Ok(false);
        };
        state
            .change
            .authority
            .read_owned(&parent.project_id, |repository| {
                repository.worker_result_handed_off(
                    &parent.project_id,
                    change,
                    attempt,
                    &parent.id,
                    &self.turn,
                    self.started_at_ms,
                )
            })
    }
}

#[derive(Debug)]
pub(in crate::commands) struct ResultHandedOff;
impl std::fmt::Display for ResultHandedOff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The originating worker round has submitted Ready")
    }
}
impl std::error::Error for ResultHandedOff {}
