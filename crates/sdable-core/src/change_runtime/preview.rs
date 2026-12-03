use super::*;
use crate::change_runtime_state::ReadyRuntimeActivity;

pub fn preview_scope_allowed(
    integrity: &ChangeRuntimeIntegrity,
    cleanup_pending: bool,
    state: &ChangeRuntimeState,
) -> bool {
    integrity.is_healthy()
        && !cleanup_pending
        && !matches!(
            state,
            ChangeRuntimeState::Done | ChangeRuntimeState::Cancelled
        )
        && !matches!(state, ChangeRuntimeState::Ready { acceptance }
            if *acceptance != ReadyRuntimeActivity::AwaitingHuman)
}

impl ChangeRuntime {
    pub fn preview_attempt(&self, attempt_id: &AttemptId) -> Option<&AttemptRecord> {
        if !preview_scope_allowed(
            &self.integrity,
            self.cleanup_progress.is_some(),
            &self.state,
        ) {
            return None;
        }
        self.attempt
            .as_ref()
            .filter(|attempt| &attempt.id == attempt_id && attempt.state == AttemptState::Bound)
    }
}
