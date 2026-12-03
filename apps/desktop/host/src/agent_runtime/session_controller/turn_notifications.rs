use super::*;
use sdable_core::session::{AgentTurn, SessionSubject};
use std::{
    collections::BTreeSet,
    sync::{Mutex, OnceLock},
};

type TurnListener = Arc<dyn Fn(&AgentTurn) + Send + Sync>;
type ActivityListener =
    Arc<dyn Fn(&ProjectId, &SessionId, Option<&SessionSubject>, bool) + Send + Sync>;
type ReleaseListener = Arc<dyn Fn(&SessionId, &sdable_core::session::TurnId) + Send + Sync>;

#[derive(Default)]
pub(super) struct TurnNotifications {
    committed: OnceLock<TurnListener>,
    released: OnceLock<ReleaseListener>,
    activity: OnceLock<ActivityListener>,
    active_sessions: Mutex<BTreeSet<SessionId>>,
}

impl TurnNotifications {
    pub(super) fn publish_changes(
        &self,
        project: &ProjectId,
        previous: &SessionStore,
        committed: &SessionStore,
    ) {
        let listener = self.committed.get();
        let activity = self.activity.get();
        for session in committed.sessions_for_project(project) {
            let mut activity_delta = 0;
            for turn in committed.turns_for_session(&session.id) {
                let old = previous.turn(&turn.id);
                if old.as_ref().is_none_or(|old| old.revision < turn.revision) {
                    if let Some(listener) = listener {
                        listener(&turn);
                    }
                    activity_delta += i32::from(!turn.status.is_terminal())
                        - i32::from(old.as_ref().is_some_and(|old| !old.status.is_terminal()));
                }
            }
            if activity_delta == 0 {
                continue;
            }
            let active = activity_delta > 0;
            {
                let mut sessions = self
                    .active_sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if active {
                    sessions.insert(session.id.clone());
                } else {
                    sessions.remove(&session.id);
                }
            }
            if let Some(activity) = activity {
                activity(project, &session.id, session.subject.as_ref(), active);
            }
        }
    }
    pub(super) fn publish_release(&self, session: &SessionId, turn: &sdable_core::session::TurnId) {
        if let Some(listener) = self.released.get() {
            listener(session, turn);
        }
    }
}

impl SessionController {
    pub(crate) fn has_committed_turn_activity(&self, session: &SessionId) -> bool {
        self.turn_notifications
            .active_sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(session)
    }

    pub(crate) fn observe_turns(&self, listener: impl Fn(&AgentTurn) + Send + Sync + 'static) {
        assert!(
            self.turn_notifications
                .committed
                .set(Arc::new(listener))
                .is_ok()
        );
    }
    pub(crate) fn observe_turn_activity(
        &self,
        listener: impl Fn(&ProjectId, &SessionId, Option<&SessionSubject>, bool) + Send + Sync + 'static,
    ) {
        assert!(
            self.turn_notifications
                .activity
                .set(Arc::new(listener))
                .is_ok()
        );
    }

    pub(crate) fn observe_turn_releases(
        &self,
        listener: impl Fn(&SessionId, &sdable_core::session::TurnId) + Send + Sync + 'static,
    ) {
        assert!(
            self.turn_notifications
                .released
                .set(Arc::new(listener))
                .is_ok()
        );
    }
}

#[cfg(test)]
mod tests;
