use super::{
    ProjectStorageError,
    busy::{self, BeginBusyExhausted, BeginWritePolicy},
};
use crate::error::ErrorInput;
use rusqlite::{Connection, Transaction};
use std::{
    collections::{HashMap, VecDeque},
    ops::Deref,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock},
    thread::ThreadId,
    time::Instant,
};

#[cfg(not(test))]
const MAX_PENDING_WRITES: usize = 128;
#[cfg(test)]
const MAX_PENDING_WRITES: usize = 32;

#[derive(Debug)]
pub enum WriteAdmissionError {
    Closed,
    Reentrant,
    Saturated,
    Poisoned,
}
impl std::fmt::Display for WriteAdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Project write admission: {self:?}")
    }
}
impl std::error::Error for WriteAdmissionError {}
struct State {
    queue: VecDeque<u64>,
    next: u64,
    owner: Option<ThreadId>,
    closed: bool,
    closing: bool,
    connection: Option<Connection>,
    database_identity: Option<super::DatabaseIdentity>,
}
struct Service {
    path: PathBuf,
    state: Mutex<State>,
    changed: Condvar,
}
static SERVICES: OnceLock<Mutex<HashMap<PathBuf, Arc<Service>>>> = OnceLock::new();
fn services() -> &'static Mutex<HashMap<PathBuf, Arc<Service>>> {
    SERVICES.get_or_init(Default::default)
}
fn key(path: &Path) -> Result<PathBuf, ErrorInput> {
    let parent = path.parent().ok_or("Project database has no parent")?;
    Ok(std::fs::canonicalize(parent)?
        .join(path.file_name().ok_or("Project database has no filename")?))
}
fn service(path: &Path) -> Result<Arc<Service>, ErrorInput> {
    let key = key(path)?;
    let mut all = services()
        .lock()
        .map_err(|_| ErrorInput::source(WriteAdmissionError::Poisoned))?;
    Ok(all
        .entry(key.clone())
        .or_insert_with(|| {
            Arc::new(Service {
                path: key,
                state: Mutex::new(State {
                    queue: VecDeque::new(),
                    next: 0,
                    owner: None,
                    closed: false,
                    closing: false,
                    connection: None,
                    database_identity: None,
                }),
                changed: Condvar::new(),
            })
        })
        .clone())
}
fn open_writer(path: &Path, expected: &str) -> Result<Connection, ErrorInput> {
    let probe = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    #[cfg(test)]
    if !probe.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='project_storage_owner')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
        return Ok(db);
    }
    drop(probe);
    super::ProjectDatabase::open(path, &crate::ProjectId::from(expected.to_owned()))
        .map_err(ErrorInput::source)
}
#[cfg(any(test, feature = "test-support"))]
fn project_identity(db: &Connection) -> Result<String, ErrorInput> {
    #[cfg(test)]
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='project_storage_owner')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok("test-fixture".into());
    }
    Ok(db.query_row(
        "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
        [],
        |r| r.get(0),
    )?)
}
pub fn activate_project_storage(path: &Path) -> Result<(), ProjectStorageError> {
    let service = service(path).map_err(ProjectStorageError::invalid_input)?;
    let mut state = service
        .state
        .lock()
        .map_err(|_| super::failure(WriteAdmissionError::Poisoned))?;
    if state.owner.is_some()
        || !state.queue.is_empty()
        || state.closing
        || (state.closed && state.connection.is_some())
    {
        return Err(ProjectStorageError::Conflict(
            "Project storage close has not completed".into(),
        ));
    }
    state.closed = false;
    Ok(())
}
pub(crate) fn fence_existing(path: &Path) -> Result<(), ProjectStorageError> {
    close_project_storage(path)
}

pub(crate) fn admission_closed(path: &Path) -> Result<bool, ErrorInput> {
    let service = service(path)?;
    let state = service
        .state
        .lock()
        .map_err(|_| ErrorInput::source(WriteAdmissionError::Poisoned))?;
    Ok(state.closed)
}
pub fn close_project_storage(path: &Path) -> Result<(), ProjectStorageError> {
    let service = service(path).map_err(ProjectStorageError::invalid_input)?;
    let mut state = service
        .state
        .lock()
        .map_err(|_| super::failure(WriteAdmissionError::Poisoned))?;
    if state.owner == Some(std::thread::current().id()) {
        return Err(super::failure(WriteAdmissionError::Reentrant));
    }
    state.closed = true;
    state.closing = true;
    service.changed.notify_all();
    while state.owner.is_some() || !state.queue.is_empty() {
        state = service
            .changed
            .wait(state)
            .map_err(|_| super::failure(WriteAdmissionError::Poisoned))?;
    }
    state.owner = Some(std::thread::current().id());
    let db = state.connection.take();
    drop(state);
    let result = db.map(Connection::close).transpose();
    let mut state = service
        .state
        .lock()
        .map_err(|_| super::failure(WriteAdmissionError::Poisoned))?;
    state.owner = None;
    if result.is_ok() {
        state.database_identity = None;
    }
    let result = match result {
        Ok(_) => Ok(()),
        Err((db, error)) => {
            state.connection = Some(db);
            Err(super::failure(error))
        }
    };
    service.changed.notify_all();
    drop(state);
    crate::authority_storage::owner::close(&service.path);
    let mut state = service
        .state
        .lock()
        .map_err(|_| super::failure(WriteAdmissionError::Poisoned))?;
    state.closing = false;
    service.changed.notify_all();
    result
}
struct Lease {
    service: Arc<Service>,
    db: Option<Connection>,
    database_identity: super::DatabaseIdentity,
    observation: super::observation::WriteObservation,
    acquired: Instant,
    invalidate_snapshot: bool,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let invalidate_snapshot = self.invalidate_snapshot;
        let path = self.service.path.clone();
        let project_id = self.observation.project_id.clone();
        if let Ok(mut state) = self.service.state.lock() {
            state.connection = self.db.take();
            state.owner = None;
            self.service.changed.notify_all();
        }
        if invalidate_snapshot {
            crate::authority_storage::owner::publish_after_commit(&path, &project_id);
        }
        self.observation.lease_hold = self.acquired.elapsed();
        super::observation::record(&self.observation);
    }
}
impl Service {
    fn acquire(
        self: &Arc<Self>,
        policy: BeginWritePolicy,
        observed: &mut bool,
        expected_identity: Option<super::DatabaseIdentity>,
    ) -> Result<Lease, ErrorInput> {
        let start = Instant::now();
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::source(WriteAdmissionError::Poisoned))?;
        if state.closed {
            return Err(ErrorInput::source(WriteAdmissionError::Closed));
        }
        if state.owner == Some(std::thread::current().id()) {
            return Err(ErrorInput::source(WriteAdmissionError::Reentrant));
        }
        if state.queue.len() >= MAX_PENDING_WRITES {
            return Err(ErrorInput::source(WriteAdmissionError::Saturated));
        }
        let ticket = state.next;
        state.next += 1;
        state.queue.push_back(ticket);
        loop {
            if state.closed {
                state.queue.retain(|entry| *entry != ticket);
                self.changed.notify_all();
                return Err(ErrorInput::source(WriteAdmissionError::Closed));
            }
            if start.elapsed() >= policy.total {
                state.queue.retain(|entry| *entry != ticket);
                self.changed.notify_all();
                return Err(ErrorInput::source(BeginBusyExhausted::Deadline));
            }
            if state.owner.is_none() && state.queue.front() == Some(&ticket) {
                let current_identity =
                    match super::database_identity(&self.path).map_err(ErrorInput::from) {
                        Ok(identity) => identity,
                        Err(error) => {
                            state.queue.retain(|entry| *entry != ticket);
                            self.changed.notify_all();
                            return Err(error);
                        }
                    };
                if expected_identity.is_some_and(|expected| expected != current_identity) {
                    state.queue.retain(|entry| *entry != ticket);
                    self.changed.notify_all();
                    return Err(ErrorInput::source(ProjectStorageError::Conflict(
                        "Project database identity changed from the opened owner".into(),
                    )));
                }
                if let Some(expected) = state.database_identity
                    && expected != current_identity
                {
                    state.queue.retain(|entry| *entry != ticket);
                    self.changed.notify_all();
                    return Err(ErrorInput::source(ProjectStorageError::Conflict(
                        "Project database identity changed while its writer was active".into(),
                    )));
                }
                state.queue.pop_front();
                state.owner = Some(std::thread::current().id());
                let db = state.connection.take();
                state.database_identity = Some(current_identity);
                return Ok(Lease {
                    service: self.clone(),
                    db,
                    database_identity: current_identity,
                    acquired: Instant::now(),
                    invalidate_snapshot: false,
                    observation: super::observation::WriteObservation {
                        project_id: String::new(),
                        operation: policy.operation,
                        queue_wait: start.elapsed(),
                        lease_hold: std::time::Duration::ZERO,
                        attempts: 0,
                        outcome: super::observation::WriteOutcome::Failed,
                    },
                });
            }
            *observed = true;
            state = self
                .changed
                .wait_timeout(state, policy.total.saturating_sub(start.elapsed()))
                .map_err(|_| ErrorInput::source(WriteAdmissionError::Poisoned))?
                .0;
        }
    }
}
impl std::fmt::Debug for WriteTransaction<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProjectWriteTransaction")
    }
}
pub(crate) enum WriteTransaction<'a> {
    Shared(SharedTransaction),
    Local(Transaction<'a>),
}
pub(crate) struct SharedTransaction {
    lease: Lease,
}
impl Deref for WriteTransaction<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        match self {
            Self::Shared(tx) => tx.lease.db.as_ref().unwrap(),
            Self::Local(tx) => tx,
        }
    }
}
impl WriteTransaction<'_> {
    pub(crate) fn database_identity(&self) -> Option<super::DatabaseIdentity> {
        match self {
            Self::Shared(tx) => Some(tx.lease.database_identity),
            Self::Local(_) => None,
        }
    }

    pub fn commit(self) -> rusqlite::Result<()> {
        self.commit_then(|| {})
    }

    pub(crate) fn commit_then(self, publish: impl FnOnce()) -> rusqlite::Result<()> {
        match self {
            Self::Local(tx) => tx.commit().map(|()| publish()),
            Self::Shared(mut tx) => {
                let identity_failure = match super::database_identity(&tx.lease.service.path) {
                    Ok(identity) if identity == tx.lease.database_identity => None,
                    Ok(_) => Some("Project database identity changed before COMMIT".to_owned()),
                    Err(error) => Some(format!(
                        "Project database identity could not be verified before COMMIT: {error}"
                    )),
                };
                if let Some(detail) = identity_failure {
                    tx.lease.observation.outcome = super::observation::WriteOutcome::Failed;
                    if let Ok(mut state) = tx.lease.service.state.lock() {
                        state.closed = true;
                    }
                    return Err(rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(ProjectStorageError::Conflict(detail)),
                    ));
                }
                let result = tx.lease.db.as_ref().unwrap().execute_batch("COMMIT");
                if result.is_ok() {
                    tx.lease.invalidate_snapshot = true;
                }
                tx.lease.observation.outcome = match &result {
                    Ok(()) => super::observation::WriteOutcome::Committed,
                    Err(rusqlite::Error::SqliteFailure(code, _))
                        if code.code == rusqlite::ErrorCode::ConstraintViolation =>
                    {
                        super::observation::WriteOutcome::Failed
                    }
                    Err(_) => {
                        if let Ok(mut state) = tx.lease.service.state.lock() {
                            state.closed = true;
                        }
                        super::observation::WriteOutcome::CommitUnknown
                    }
                };
                match result {
                    Ok(()) => {
                        publish();
                        Ok(())
                    }
                    Err(rusqlite::Error::SqliteFailure(code, message))
                        if code.code == rusqlite::ErrorCode::ConstraintViolation =>
                    {
                        Err(rusqlite::Error::SqliteFailure(code, message))
                    }
                    Err(error) => Err(rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(
                            ProjectStorageError::Conflict(
                                "Project write COMMIT failed after admission".into(),
                            )
                            .with_cause(ErrorInput::from(error)),
                        ),
                    )),
                }
            }
        }
    }
}
impl Drop for SharedTransaction {
    fn drop(&mut self) {
        let db = self.lease.db.as_ref().unwrap();
        if !db.is_autocommit() {
            if db.execute_batch("ROLLBACK").is_err() {
                if self.lease.observation.outcome != super::observation::WriteOutcome::CommitUnknown
                {
                    self.lease.observation.outcome = super::observation::WriteOutcome::Failed;
                }
                if let Ok(mut state) = self.lease.service.state.lock() {
                    state.closed = true;
                }
            }
        }
    }
}
#[cfg(test)]
pub(crate) fn begin_write(
    db: &mut Connection,
    policy: BeginWritePolicy,
) -> Result<WriteTransaction<'_>, ErrorInput> {
    begin_write_observed(db, policy, &mut false)
}
#[cfg(test)]
pub(crate) fn begin_write_observed<'a>(
    db: &'a mut Connection,
    policy: BeginWritePolicy,
    observed: &mut bool,
) -> Result<WriteTransaction<'a>, ErrorInput> {
    let Some(path) = db.path().filter(|p| !p.is_empty()).map(PathBuf::from) else {
        return busy::begin_write_raw_observed(db, policy, observed).map(WriteTransaction::Local);
    };
    let project_id = project_identity(db)?;
    if !db.is_autocommit() {
        super::observation::record(&super::observation::WriteObservation {
            project_id,
            operation: policy.operation,
            queue_wait: std::time::Duration::ZERO,
            lease_hold: std::time::Duration::ZERO,
            attempts: 0,
            outcome: super::observation::WriteOutcome::Reentrant,
        });
        return Err(ErrorInput::source(WriteAdmissionError::Reentrant));
    }
    begin_write_path(&path, project_id, policy, observed, None)
}

pub(crate) fn begin_write_as_project_expected(
    path: &Path,
    project: &crate::ProjectId,
    database_identity: super::DatabaseIdentity,
    policy: BeginWritePolicy,
) -> Result<WriteTransaction<'static>, ErrorInput> {
    let mut observed = false;
    begin_write_path(
        path,
        project.as_str().to_owned(),
        policy,
        &mut observed,
        Some(database_identity),
    )
}

pub(crate) fn begin_write_as_project_expected_observed(
    path: &Path,
    project: &crate::ProjectId,
    database_identity: super::DatabaseIdentity,
    policy: BeginWritePolicy,
    observed: &mut bool,
) -> Result<WriteTransaction<'static>, ErrorInput> {
    begin_write_path(
        path,
        project.as_str().to_owned(),
        policy,
        observed,
        Some(database_identity),
    )
}

fn begin_write_path(
    path: &Path,
    project_id: String,
    policy: BeginWritePolicy,
    observed: &mut bool,
    expected_identity: Option<super::DatabaseIdentity>,
) -> Result<WriteTransaction<'static>, ErrorInput> {
    let started = Instant::now();
    let service = service(path)?;
    let mut lease = match service.acquire(
        BeginWritePolicy {
            total: policy.total.saturating_sub(started.elapsed()),
            ..policy
        },
        observed,
        expected_identity,
    ) {
        Ok(lease) => lease,
        Err(error) => {
            let outcome = if error.find_source::<BeginBusyExhausted>().is_some() {
                super::observation::WriteOutcome::BeginBusyExhausted
            } else {
                match error.find_source::<WriteAdmissionError>() {
                    Some(WriteAdmissionError::Closed) => super::observation::WriteOutcome::Closed,
                    Some(WriteAdmissionError::Reentrant) => {
                        super::observation::WriteOutcome::Reentrant
                    }
                    Some(WriteAdmissionError::Saturated) => {
                        super::observation::WriteOutcome::Saturated
                    }
                    _ => super::observation::WriteOutcome::Failed,
                }
            };
            super::observation::record(&super::observation::WriteObservation {
                project_id,
                operation: policy.operation,
                queue_wait: started.elapsed(),
                lease_hold: std::time::Duration::ZERO,
                attempts: 0,
                outcome,
            });
            return Err(error);
        }
    };
    lease.observation.project_id = project_id;
    lease.observation.queue_wait = started.elapsed();
    if lease.db.is_none() {
        lease.db = Some(open_writer(&service.path, &lease.observation.project_id)?);
        let opened_identity = super::database_identity(&service.path).map_err(ErrorInput::from)?;
        if opened_identity != lease.database_identity {
            return Err(ErrorInput::source(ProjectStorageError::Conflict(
                "Project database identity changed while its writer opened".into(),
            )));
        }
    }
    #[cfg(not(test))]
    super::validate_owner(
        lease.db.as_ref().unwrap(),
        &crate::ProjectId::from(lease.observation.project_id.clone()),
    )
    .map_err(ErrorInput::source)?;
    let policy = BeginWritePolicy {
        total: policy.total.saturating_sub(started.elapsed()),
        ..policy
    };
    let result = busy::begin_write_counted(
        lease.db.as_mut().unwrap(),
        policy,
        observed,
        &mut lease.observation.attempts,
    )
    .map(std::mem::forget);
    match result {
        Ok(()) => {}
        Err(error) => {
            lease.observation.outcome = if error.find_source::<BeginBusyExhausted>().is_some() {
                super::observation::WriteOutcome::BeginBusyExhausted
            } else {
                super::observation::WriteOutcome::Failed
            };
            return Err(error);
        }
    }
    lease.observation.outcome = super::observation::WriteOutcome::RolledBack;
    Ok(WriteTransaction::Shared(SharedTransaction { lease }))
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn configure_test_writer(db: &Connection, sql: &str) -> Result<(), ErrorInput> {
    let path = db
        .path()
        .filter(|p| !p.is_empty())
        .ok_or("test writer has no path")?;
    let service = service(Path::new(path))?;
    let mut lease = service.acquire(BeginWritePolicy::ORDINARY, &mut false, None)?;
    lease.observation.project_id = project_identity(db)?;
    if lease.db.is_none() {
        lease.db = Some(open_writer(&service.path, &lease.observation.project_id)?);
    }
    Ok(lease.db.as_ref().unwrap().execute_batch(sql)?)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::wait_for_queued_writes;
