#![cfg(any(test, feature = "test-support"))]
use super::*;

impl SessionStore {
    #[cfg(test)]
    pub(crate) fn registered_fixture_snapshot(
        path: &std::path::Path,
        project: &ProjectId,
    ) -> (Self, SessionWriteScope) {
        SessionTurnAuthority::default()
            .register_fixture(path, project)
            .unwrap()
            .read_restart()
            .unwrap()
    }

    pub fn apply_turn_command_for_test(
        &mut self,
        command: TurnLifecycleCommand,
    ) -> Result<AgentTurn, SessionError> {
        self.apply_turn_command(command)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_turn(
        &mut self,
        turn_id: TurnId,
        session_id: &SessionId,
        model: String,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
        permission_mode: Option<String>,
        input_fingerprint: String,
        event_id: String,
        started_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        self.begin_turn_internal(
            turn_id,
            session_id,
            model,
            reasoning_effort,
            service_tier,
            permission_mode,
            input_fingerprint,
            event_id,
            started_at_ms,
        )
    }

    pub fn mark_turn_running(&mut self, turn_id: &TurnId) -> Result<AgentTurn, SessionError> {
        self.mark_turn_running_internal(turn_id)
    }

    pub fn mark_turn_dispatched(&mut self, turn_id: &TurnId) -> Result<AgentTurn, SessionError> {
        self.mark_turn_dispatched_internal(turn_id)
    }

    pub fn mark_turn_streaming(&mut self, turn_id: &TurnId) -> Result<AgentTurn, SessionError> {
        self.mark_turn_streaming_internal(turn_id)
    }

    pub fn mark_turn_settling(&mut self, turn_id: &TurnId) -> Result<AgentTurn, SessionError> {
        self.mark_turn_settling_internal(turn_id)
    }

    pub fn mark_turn_cancelling(&mut self, turn_id: &TurnId) -> Result<AgentTurn, SessionError> {
        self.mark_turn_cancelling_internal(turn_id)
    }

    pub fn finish_turn(
        &mut self,
        turn_id: &TurnId,
        status: AgentTurnStatus,
        provider_turn_id: Option<String>,
        error: Option<String>,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        self.finish_turn_internal(turn_id, status, provider_turn_id, error, finished_at_ms)
    }

    pub fn finish_turn_unknown(
        &mut self,
        turn_id: &TurnId,
        error: String,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        self.finish_turn_unknown_internal(turn_id, error, finished_at_ms)
    }

    pub fn reconcile_interrupted_turns(&mut self, finished_at_ms: u64) -> usize {
        self.reconcile_interrupted_turns_internal(finished_at_ms)
    }

    pub fn reconcile_turn_after_host_loss(
        &mut self,
        turn_id: &TurnId,
        finished_at_ms: u64,
    ) -> Result<AgentTurn, SessionError> {
        self.reconcile_turn_after_host_loss_internal(turn_id, finished_at_ms)
    }

    pub fn settle_assistant_anchor(
        &mut self,
        turn_id: &TurnId,
        provider_turn_id: Option<String>,
        interrupted: bool,
        replaces_event_id: Option<String>,
    ) -> Result<SessionAnchor, SessionError> {
        self.settle_assistant_anchor_internal(
            turn_id,
            provider_turn_id,
            interrupted,
            replaces_event_id,
        )
    }

    pub fn commit_correction(
        &mut self,
        session_id: &SessionId,
        expected_user_event_id: &str,
        corrected_user: SessionEvent,
        corrected_assistant: SessionEvent,
    ) -> Result<(), SessionError> {
        self.commit_correction_internal(
            session_id,
            expected_user_event_id,
            corrected_user,
            corrected_assistant,
        )
    }
}
