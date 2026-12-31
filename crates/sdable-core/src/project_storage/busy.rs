use crate::error::ErrorInput;
use rusqlite::{Connection, ErrorCode, Transaction};
use std::{error::Error, fmt, time::Duration};

mod sqlite;

#[derive(Clone, Copy)]
pub(crate) struct BeginWritePolicy {
    pub attempts: usize,
    pub operation: &'static str,
    pub wait: Duration,
    pub total: Duration,
    pub backoff: &'static [Duration],
}

impl BeginWritePolicy {
    pub fn for_domain(self, operation: &'static str) -> Self {
        Self { operation, ..self }
    }
    pub const ORDINARY: Self = Self {
        operation: "authority",
        attempts: 3,
        wait: Duration::from_secs(2),
        total: Duration::from_secs(7),
        backoff: &[Duration::from_millis(100), Duration::from_millis(300)],
    };
    pub const READ_POSITION: Self = Self {
        operation: "session",
        attempts: 2,
        wait: Duration::from_millis(300),
        total: Duration::from_secs(1),
        backoff: &[Duration::from_millis(50)],
    };
}

#[derive(Debug)]
pub(crate) enum BeginBusyExhausted {
    Sqlite(rusqlite::Error),
    Deadline,
}
impl fmt::Display for BeginBusyExhausted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => error.fmt(f),
            Self::Deadline => f.write_str("Project write admission wait deadline exceeded"),
        }
    }
}
impl Error for BeginBusyExhausted {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::Deadline => None,
        }
    }
}

pub fn is_transient_write_contention(error: &ErrorInput) -> bool {
    if error
        .find_source::<crate::project_storage::ProjectStorageError>()
        .is_some_and(|error| {
            matches!(
                error,
                crate::project_storage::ProjectStorageError::Conflict(_)
                    | crate::project_storage::ProjectStorageError::OwnerMismatch { .. }
            )
        })
    {
        return false;
    }
    error.find_source::<BeginBusyExhausted>().is_some()
        || error
            .find_source::<crate::project_storage::WriteAdmissionError>()
            .is_some_and(|error| {
                matches!(
                    error,
                    crate::project_storage::WriteAdmissionError::Saturated
                )
            })
        || matches!(
            error.find_source::<rusqlite::Error>(),
            Some(rusqlite::Error::SqliteFailure(code, _))
                if matches!(
                    code.code,
                    ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked
                )
        )
}

pub(crate) fn begin_write_counted<'a>(
    db: &'a mut Connection,
    policy: BeginWritePolicy,
    encountered_busy: &mut bool,
    attempts: &mut usize,
) -> Result<Transaction<'a>, ErrorInput> {
    let backoff = policy
        .attempts
        .checked_sub(1)
        .and_then(|count| policy.backoff.get(..count))
        .ok_or("Invalid number of attempts for the SQLite retry schedule")?;
    sqlite::begin_immediate(db, policy.wait, policy.total, backoff, attempts, || {
        *encountered_busy = true;
    })
    .map_err(begin_error)
}

fn begin_error(failure: sqlite::BeginError) -> ErrorInput {
    match failure {
        sqlite::BeginError::Sqlite(error) => error.into(),
        sqlite::BeginError::Busy(error) => ErrorInput::source(BeginBusyExhausted::Sqlite(error)),
        sqlite::BeginError::Deadline => ErrorInput::source(BeginBusyExhausted::Deadline),
        sqlite::BeginError::Restore { primary, restore } => {
            let scope = crate::error::ErrorScope::named("storageMaintenance");
            let mut error = scope.capture(begin_error(*primary));
            error.handling_failed(scope.source(restore));
            error.into()
        }
    }
}
