use super::*;
use crate::control_plane::session_realtime::{SessionActivityRow, SessionStateChange};

pub(super) fn publish_activity_changes(
    state_notifications: &super::state_notifications::StateNotifications,
    project: &ProjectId,
    previous: &sdable_core::session::SessionStore,
    current: &sdable_core::session::SessionStore,
) {
    let before = previous.session_activity_values();
    let after = current.session_activity_values();
    let mut rows = Vec::new();
    for (session_id, active) in &after {
        if before.get(session_id) != Some(active) {
            rows.push(SessionActivityRow {
                session_id: session_id.clone(),
                active: *active,
            });
        }
    }
    for (session_id, active) in &before {
        if *active && !after.contains_key(session_id) {
            rows.push(SessionActivityRow {
                session_id: session_id.clone(),
                active: false,
            });
        }
    }
    if let Some(change) = SessionStateChange::activity(project.clone(), rows) {
        state_notifications.publish(change);
    }
}
