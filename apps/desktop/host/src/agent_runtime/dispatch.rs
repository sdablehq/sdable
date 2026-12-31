use super::{AgentTurnOutput, agents, mpsc};

#[derive(Debug)]
pub(super) enum Dispatch<T> {
    Stopped,
    Forwarded(T),
}

impl Dispatch<()> {
    pub(super) fn write(
        cancel: Option<&mpsc::Receiver<()>>,
        admission: Option<&super::supervisor::Admission>,
        send: impl FnOnce() -> Result<(), sdable_core::error::ErrorInput>,
    ) -> Result<Self, agents::AgentTurnFailure> {
        if cancel.is_some_and(|signal| signal.try_recv().is_ok()) {
            return Ok(Self::Stopped);
        }
        if let Some(admission) = admission {
            admission.check()?;
        }
        send().map_err(agents::AgentTurnFailure::unknown)?;
        Ok(Self::Forwarded(()))
    }
}

pub(super) fn stopped_before_dispatch(provider_session_id: String) -> AgentTurnOutput {
    AgentTurnOutput {
        stopped_before_dispatch: true,
        provider_session_id: Some(provider_session_id),
        provider_turn_id: None,
        provider_duration_ms: None,
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        provider_turns: Vec::new(),
        interrupted: true,
        assistant_message: String::new(),
        parts: Vec::new(),
    }
}
