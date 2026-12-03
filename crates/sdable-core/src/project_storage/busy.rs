use crate::error::ErrorInput;
use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
use std::{
    error::Error,
    fmt, thread,
    time::{Duration, Instant},
};

#[cfg(feature = "test-support")]
thread_local! {
    static AFTER_BUSY: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const {
        std::cell::RefCell::new(None)
    };
}

#[cfg(feature = "test-support")]
pub fn after_next_begin_busy_for_test<T>(
    observed: impl FnOnce() + 'static,
    operation: impl FnOnce() -> T,
) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            AFTER_BUSY.with(|slot| drop(slot.borrow_mut().take()));
        }
    }
    AFTER_BUSY.with(|slot| {
        assert!(
            slot.borrow().is_none(),
            "BEGIN busy probe is already installed"
        );
        *slot.borrow_mut() = Some(Box::new(observed));
    });
    let _reset = Reset;
    operation()
}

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

#[cfg(feature = "test-support")]
pub fn begin_busy_exhausted_deadline_for_test() -> ErrorInput {
    ErrorInput::source(BeginBusyExhausted::Deadline)
}

fn busy(error: &rusqlite::Error) -> bool {
    matches!(error, rusqlite::Error::SqliteFailure(code, _) if code.code == ErrorCode::DatabaseBusy)
}

#[cfg(test)]
pub(crate) fn begin_write_raw(
    db: &mut Connection,
    policy: BeginWritePolicy,
) -> Result<Transaction<'_>, ErrorInput> {
    begin_write_raw_observed(db, policy, &mut false)
}

#[cfg(test)]
pub(crate) fn begin_write_raw_observed<'a>(
    db: &'a mut Connection,
    policy: BeginWritePolicy,
    encountered_busy: &mut bool,
) -> Result<Transaction<'a>, ErrorInput> {
    begin_write_counted(db, policy, encountered_busy, &mut 0)
}
pub(crate) fn begin_write_counted<'a>(
    db: &'a mut Connection,
    policy: BeginWritePolicy,
    encountered_busy: &mut bool,
    attempts: &mut usize,
) -> Result<Transaction<'a>, ErrorInput> {
    let db: &Connection = db;
    let started = Instant::now();
    let prior_ms: u32 = db.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
    let result = (|| {
        for attempt in 0..policy.attempts {
            let remaining = policy.total.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(ErrorInput::source(BeginBusyExhausted::Deadline));
            }
            *attempts += 1;
            db.busy_timeout(policy.wait.min(remaining))?;
            match Transaction::new_unchecked(db, TransactionBehavior::Immediate) {
                Ok(tx) => return Ok(tx),
                Err(error) if busy(&error) => {
                    *encountered_busy = true;
                    #[cfg(feature = "test-support")]
                    if let Some(observed) = AFTER_BUSY.with(|slot| slot.borrow_mut().take()) {
                        observed();
                    }
                    let remaining = policy.total.saturating_sub(started.elapsed());
                    if attempt + 1 == policy.attempts || remaining.is_zero() {
                        return Err(ErrorInput::source(BeginBusyExhausted::Sqlite(error)));
                    }
                    let delay = policy.backoff[attempt].min(remaining);
                    thread::sleep(delay);
                    if started.elapsed() >= policy.total {
                        return Err(ErrorInput::source(BeginBusyExhausted::Sqlite(error)));
                    }
                }
                Err(error) => return Err(ErrorInput::from(error)),
            }
        }
        unreachable!("write policies have at least one attempt")
    })();
    if let Err(restore) = db.busy_timeout(Duration::from_millis(prior_ms.into())) {
        return match result {
            Ok(_) => Err(restore.into()),
            Err(primary) => {
                let scope = crate::error::ErrorScope::named("storageMaintenance");
                let mut error = scope.capture(primary);
                error.handling_failed(scope.source(restore));
                Err(error.into())
            }
        };
    }
    result
}

#[cfg(test)]
mod tests;
