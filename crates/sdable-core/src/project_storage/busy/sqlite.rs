use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
use std::{
    thread,
    time::{Duration, Instant},
};

#[derive(Debug)]
pub(crate) enum BeginError {
    Sqlite(rusqlite::Error),
    Busy(rusqlite::Error),
    Deadline,
    Restore {
        primary: Box<Self>,
        restore: rusqlite::Error,
    },
}

impl From<rusqlite::Error> for BeginError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

pub(crate) fn busy(error: &rusqlite::Error) -> bool {
    matches!(error, rusqlite::Error::SqliteFailure(code, _) if code.code == ErrorCode::DatabaseBusy)
}

pub(crate) fn begin_immediate<'a>(
    db: &'a mut Connection,
    wait: Duration,
    total: Duration,
    backoff: &[Duration],
    attempts: &mut usize,
    mut on_busy: impl FnMut(),
) -> Result<Transaction<'a>, BeginError> {
    let db: &Connection = db;
    let started = Instant::now();
    let prior_ms: u32 = db.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
    let result = (|| {
        let mut delays = backoff.iter().copied();
        loop {
            let remaining = total.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(BeginError::Deadline);
            }
            *attempts += 1;
            db.busy_timeout(wait.min(remaining))?;
            match Transaction::new_unchecked(db, TransactionBehavior::Immediate) {
                Ok(tx) => return Ok(tx),
                Err(error) if busy(&error) => {
                    on_busy();
                    let remaining = total.saturating_sub(started.elapsed());
                    let Some(delay) = delays.next().filter(|_| !remaining.is_zero()) else {
                        return Err(BeginError::Busy(error));
                    };
                    thread::sleep(delay.min(remaining));
                    if started.elapsed() >= total {
                        return Err(BeginError::Busy(error));
                    }
                }
                Err(error) => return Err(error.into()),
            }
        }
    })();
    if let Err(restore) = db.busy_timeout(Duration::from_millis(prior_ms.into())) {
        return match result {
            Ok(_) => Err(restore.into()),
            Err(primary) => Err(BeginError::Restore {
                primary: Box::new(primary),
                restore,
            }),
        };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_release_restores_timeout_before_the_transaction_body() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("facts.sqlite3");
        let blocker = Connection::open(&path).unwrap();
        blocker
            .execute_batch("CREATE TABLE facts(id INTEGER); BEGIN IMMEDIATE")
            .unwrap();
        let mut db = Connection::open(path).unwrap();
        db.busy_timeout(Duration::from_millis(123)).unwrap();
        let mut attempts = 0;
        let tx = begin_immediate(
            &mut db,
            Duration::ZERO,
            Duration::from_secs(1),
            &[Duration::ZERO],
            &mut attempts,
            || {
                blocker.execute_batch("COMMIT").unwrap();
            },
        )
        .unwrap();
        assert_eq!(attempts, 2);
        assert_eq!(
            tx.query_row("PRAGMA busy_timeout", [], |row| row.get::<_, u32>(0))
                .unwrap(),
            123
        );
        tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
        tx.rollback().unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM facts", [], |row| row.get::<_, u32>(0))
                .unwrap(),
            0
        );
    }
}
