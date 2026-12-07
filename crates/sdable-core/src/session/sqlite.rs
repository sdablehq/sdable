mod definition_save;
use super::*;
use rusqlite::{Connection, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};
#[cfg(test)]
use std::time::Duration;

#[cfg(test)]
const CONVERSATION_SCHEMA_VERSION: i64 = 20;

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
mod schema;
mod write;
#[cfg(test)]
use read::load_snapshot;
#[cfg(test)]
use schema::initialize_schema;
#[cfg(test)]
use write::persist_bootstrap;
#[cfg(test)]
use write::persist_delta;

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

#[cfg(test)]
mod source_tests {
    use super::*;

    #[test]
    fn malformed_persisted_json_keeps_serde_source_through_session_error() {
        let error = decode::<serde_json::Value>("{".into()).unwrap_err();
        assert!(matches!(error.root_failure(), SessionError::Persistence(_)));
        assert_eq!(error, error.root_failure().clone());
        assert!(
            crate::error::ErrorInput::from(error.clone())
                .find_source::<serde_json::Error>()
                .is_some()
        );
        let scoped = crate::error::ErrorScope::named("list_session_messages").source(error);
        assert!(
            scoped.diagnostic_data()["sources"]
                .to_string()
                .contains("EOF while parsing")
        );
    }
}

#[cfg(test)]
fn open_database(path: &Path) -> Result<Connection, SessionError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(persistence)?;
    }
    let connection = Connection::open(path).map_err(persistence)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(persistence)?;
    connection
        .execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;",
        )
        .map_err(persistence)?;
    initialize_schema(&connection)?;
    Ok(connection)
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

#[cfg(test)]
fn persist_store_bootstrap(path: &Path, store: &SessionStore) -> Result<(), SessionError> {
    let mut connection = open_database(path)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(persistence)?;
    persist_bootstrap(&transaction, store)?;
    transaction.commit().map_err(persistence)
}

impl SessionStore {
    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, SessionError> {
        let connection = open_database(path)?;
        let previous = load_snapshot(&connection)?;
        drop(connection);
        let mut store = previous.clone();
        if reconcile_after_restart(&mut store)? {
            store.persist_delta(path, &previous)?;
        }
        Ok(store)
    }

    #[cfg(test)]
    pub fn persist_delta(&self, path: &Path, previous: &SessionStore) -> Result<(), SessionError> {
        let mut connection = open_database(path)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(persistence)?;
        persist_delta(&transaction, previous, self)?;
        transaction.commit().map_err(persistence)
    }

    #[cfg(test)]
    pub fn persist(&self, path: &Path) -> Result<(), SessionError> {
        persist_store_bootstrap(path, self)
    }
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

#[cfg(any(test, feature = "test-support"))]
fn reconcile_after_restart(store: &mut SessionStore) -> Result<bool, SessionError> {
    let changed = recover_non_turn_after_restart(store)?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    Ok(store.reconcile_interrupted_turns(now_ms) > 0 || changed)
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/session/sqlite/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/session/sqlite/message_phase_tests.rs"]
mod message_phase_tests;

#[cfg(test)]
#[path = "../../../../quality/cases/rust/sdable-core/session/sqlite/message_source_tests.rs"]
mod message_source_tests;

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
