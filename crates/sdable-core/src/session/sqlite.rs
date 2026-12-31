mod definition_save;
use super::*;
use rusqlite::{Connection, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};

mod change_activity;
mod initiative_sources;
mod navigation_summary;
mod part_categories;
mod plan_sources;
mod project;
mod project_session_list;
mod read;
mod read_scope;
pub use read_scope::{SessionReadDiagnostic, SessionReadScope, observe_read_diagnostics};
mod write;

pub(super) fn persistence(error: impl Into<crate::error::ErrorInput>) -> SessionError {
    let cause = error.into();
    if let Some(message) = cause.as_message() {
        SessionError::Persistence(message.to_owned())
    } else {
        SessionError::Persistence(cause.as_error().to_string()).with_cause(cause)
    }
}

fn encode<T: Serialize>(value: &T) -> Result<String, SessionError> {
    serde_json::to_string(value).map_err(persistence)
}

fn decode<T: DeserializeOwned>(value: String) -> Result<T, SessionError> {
    serde_json::from_str(&value).map_err(persistence)
}

fn sql_integer(value: u64) -> Result<i64, SessionError> {
    i64::try_from(value).map_err(|_| {
        SessionError::Persistence("Conversation integer exceeds SQLite range".to_string())
    })
}

fn optional_sql_integer(value: Option<u64>) -> Result<Option<i64>, SessionError> {
    value.map(sql_integer).transpose()
}

fn stored_integer(value: i64) -> Result<u64, SessionError> {
    u64::try_from(value).map_err(|_| {
        SessionError::Persistence("Conversation Store contains a negative integer".to_string())
    })
}

fn optional_stored_integer(value: Option<i64>) -> Result<Option<u64>, SessionError> {
    value.map(stored_integer).transpose()
}

fn subject_columns(subject: &Option<SessionSubject>) -> (Option<&'static str>, Option<String>) {
    match subject {
        Some(SessionSubject::Change { change_id }) => {
            (Some("change"), Some(change_id.as_str().to_string()))
        }
        Some(SessionSubject::Spec { key }) => (Some("spec"), Some(key.clone())),
        Some(SessionSubject::Principle { key }) => (Some("principle"), Some(key.clone())),
        None => (None, None),
    }
}

fn subject_from_columns(
    kind: Option<String>,
    key: Option<String>,
) -> Result<Option<SessionSubject>, SessionError> {
    match (kind.as_deref(), key) {
        (None, None) => Ok(None),
        (Some("change"), Some(key)) => Ok(Some(SessionSubject::Change {
            change_id: ChangeId::from(key),
        })),
        (Some("spec"), Some(key)) => Ok(Some(SessionSubject::Spec { key })),
        (Some("principle"), Some(key)) => Ok(Some(SessionSubject::Principle { key })),
        _ => Err(SessionError::Persistence(
            "Conversation Store contains an invalid Session subject".to_string(),
        )),
    }
}

impl SessionStore {
}

pub fn recover_non_turn_after_restart(store: &mut SessionStore) -> Result<bool, SessionError> {
    let mut changed = false;
    let mut interrupted_initials = Vec::new();
    for (session_id, session) in &mut store.sessions {
        if session.last_error.as_deref() == Some("agent adapter is not connected") {
            session.last_error = None;
            changed = true;
        }
        if matches!(
            session.status,
            SessionStatus::Connected | SessionStatus::Connecting
        ) {
            session.status = SessionStatus::Disconnected;
            session.last_error = None;
            changed = true;
        }
        if session.parent_session_id.is_some()
            && session.last_error.is_none()
            && !store
                .turns
                .values()
                .any(|turn| turn.session_id == *session_id)
        {
            session.last_error = Some(
                "Delegated initial Turn was not registered before restart; inspect history before retrying".into(),
            );
            session.revision += 1;
            changed = true;
            interrupted_initials.push(session_id.clone());
        }
    }
    for child_id in interrupted_initials {
        let turn_id = initial_delegated_turn_id(&child_id);
        changed |= store
            .record_managed_child_result(&child_id, &turn_id)?
            .is_some();
    }
    let pending = std::mem::take(&mut store.pending_delegated_followups);
    for (session_id, turn_id) in &pending {
        if let Some(session) = store.sessions.get_mut(session_id) {
            session.last_error = Some("Delegated follow-up admission was interrupted before Turn dispatch; inspect history before retrying".into());
            session.revision += 1;
        }
        changed |= store
            .record_managed_child_result(session_id, turn_id)?
            .is_some();
    }
    changed |= !pending.is_empty();
    let queues_changed = store.recover_message_queues();
    Ok(queues_changed || changed)
}

impl SessionError {
    pub fn is_project_begin_busy(&self) -> bool {
        let error = crate::error::ErrorInput::from(self.clone());
        error
            .find_source::<crate::project_storage::busy::BeginBusyExhausted>()
            .is_some()
            || error
                .find_source::<crate::project_storage::WriteAdmissionError>()
                .is_some_and(|error| {
                    matches!(
                        error,
                        crate::project_storage::WriteAdmissionError::Saturated
                    )
                })
    }
}
