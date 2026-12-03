use super::AuthorityRepository;
use crate::ProjectId;
use crate::error::ErrorInput;
use crate::project_storage::{DatabaseIdentity, database_identity};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const READ_CONNECTIONS: usize = 8;
pub const READ_DEADLINE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerReadError {
    Closed,
    Busy,
}
impl std::fmt::Display for OwnerReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => f.write_str("Project data owner is closed"),
            Self::Busy => f.write_str("Project data owner has no free bounded read connection"),
        }
    }
}
impl std::error::Error for OwnerReadError {}
impl From<OwnerReadError> for ErrorInput {
    fn from(error: OwnerReadError) -> Self {
        ErrorInput::source(error)
    }
}

struct Owner {
    path: PathBuf,
    project: ProjectId,
    database_identity: DatabaseIdentity,
    reads: Mutex<ReadState>,
    changed: Condvar,
    revision: Arc<AtomicU64>,
    closed: AtomicBool,
}

struct ReadState {
    session_turn_writer: std::sync::Weak<SessionTurnWriterLease>,
    idle: Vec<AuthorityRepository>,
    active: usize,
    opening: usize,
    opened: usize,
}

fn key(path: &Path) -> Result<PathBuf, ErrorInput> {
    let parent = path.parent().ok_or("Project database has no parent")?;
    Ok(std::fs::canonicalize(parent)?
        .join(path.file_name().ok_or("Project database has no filename")?))
}

static OWNERS: OnceLock<Mutex<HashMap<PathBuf, Arc<Owner>>>> = OnceLock::new();
fn owners() -> &'static Mutex<HashMap<PathBuf, Arc<Owner>>> {
    OWNERS.get_or_init(Default::default)
}

fn owner(
    path: &Path,
    project: &ProjectId,
    expected_identity: Option<DatabaseIdentity>,
) -> Result<Arc<Owner>, ErrorInput> {
    let key = key(path)?;
    let initial_identity = database_identity(&key)?;
    if expected_identity.is_some_and(|expected| expected != initial_identity) {
        return Err(ErrorInput::source(
            crate::project_storage::ProjectStorageError::Conflict(
                "Project database identity changed from the opened owner".into(),
            ),
        ));
    }
    {
        let all = owners()
            .lock()
            .map_err(|_| "Project data owner registry lock poisoned")?;
        if crate::project_storage::admission_closed(path)? {
            return Err(OwnerReadError::Closed.into());
        }
        if let Some(existing) = all.get(&key) {
            if &existing.project != project {
                return Err(
                    "Project data owner identity does not match the registered Project".into(),
                );
            }
            if expected_identity.is_some_and(|expected| expected != existing.database_identity) {
                return Err(ErrorInput::source(
                    crate::project_storage::ProjectStorageError::Conflict(
                        "Project database identity changed while its owner was active".into(),
                    ),
                ));
            }
            return Ok(Arc::clone(existing));
        }
    }
    let probe: AuthorityRepository =
        crate::project_storage::ProjectDatabase::open_read(&key, project)
            .map(|db| AuthorityRepository::from_read_connection(db, project, initial_identity))
            .map_err(ErrorInput::source)?;
    let opened_identity = database_identity(&key)?;
    drop(probe);
    if opened_identity != initial_identity {
        return Err(ErrorInput::source(
            crate::project_storage::ProjectStorageError::Conflict(
                "Project database identity changed while its owner was verified".into(),
            ),
        ));
    }
    let mut all = owners()
        .lock()
        .map_err(|_| "Project data owner registry lock poisoned")?;
    if crate::project_storage::admission_closed(path)? {
        return Err(OwnerReadError::Closed.into());
    }
    if let Some(existing) = all.get(&key) {
        if &existing.project != project {
            return Err("Project data owner identity does not match the registered Project".into());
        }
        if expected_identity.is_some_and(|expected| expected != existing.database_identity) {
            return Err(ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project database identity changed while its owner was active".into(),
                ),
            ));
        }
        return Ok(Arc::clone(existing));
    }
    let owner = Arc::new(Owner {
        path: key.clone(),
        project: project.clone(),
        database_identity: initial_identity,
        reads: Mutex::new(ReadState {
            session_turn_writer: std::sync::Weak::new(),
            idle: Vec::new(),
            active: 0,
            opening: 0,
            opened: 0,
        }),
        changed: Condvar::new(),
        revision: Arc::new(AtomicU64::new(0)),
        closed: AtomicBool::new(false),
    });
    all.insert(key, Arc::clone(&owner));
    Ok(owner)
}

#[cfg(test)]
pub(crate) fn read_lease(
    path: &Path,
    project: &ProjectId,
    deadline: Duration,
) -> Result<ProjectReadLease, ErrorInput> {
    let owner = owner(path, project, None)?;
    owner.lease(deadline)
}

#[derive(Debug)]
pub(crate) struct SessionTurnWriterLease(std::sync::Weak<Owner>);

impl SessionTurnWriterLease {
    pub(crate) fn is_open(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|owner| !owner.closed.load(Ordering::Acquire))
    }
}

pub(crate) fn claim_session_turn_writer(
    path: &Path,
    project: &ProjectId,
) -> Result<(DatabaseIdentity, Arc<SessionTurnWriterLease>), ErrorInput> {
    let owner = owner(path, project, None)?;
    let mut state = owner
        .reads
        .lock()
        .map_err(|_| "Project read owner lock poisoned")?;
    if owner.closed.load(Ordering::Acquire) {
        return Err(OwnerReadError::Closed.into());
    }
    if state.session_turn_writer.upgrade().is_some() {
        return Err(ErrorInput::source(
            crate::session::SessionError::TurnWriterMismatch,
        ));
    }
    let lease = Arc::new(SessionTurnWriterLease(Arc::downgrade(&owner)));
    state.session_turn_writer = Arc::downgrade(&lease);
    Ok((owner.database_identity, lease))
}

pub fn close(path: &Path) {
    let owner = {
        let Ok(key) = key(path) else {
            return;
        };
        let Ok(mut all) = owners().lock() else {
            return;
        };
        all.remove(&key)
    };
    let Some(owner) = owner else {
        return;
    };
    owner.closed.store(true, Ordering::Release);
    let mut state = match owner.reads.lock() {
        Ok(state) => state,
        Err(_) => return,
    };
    owner.changed.notify_all();
    while state.active > 0 || state.opening > 0 {
        state = match owner.changed.wait(state) {
            Ok(state) => state,
            Err(_) => return,
        };
    }
    state.idle.clear();
    owner.changed.notify_all();
}

pub fn read_owned<T>(
    path: &Path,
    project: &ProjectId,
    deadline: Duration,
    read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let owner = owner(path, project, None)?;
    owner.with_read(deadline, read)
}

pub(crate) fn read_owned_expected<T>(
    path: &Path,
    project: &ProjectId,
    expected_identity: DatabaseIdentity,
    deadline: Duration,
    read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let owner = owner(path, project, Some(expected_identity))?;
    owner.with_read(deadline, read)
}

pub(crate) fn publish_after_commit(path: &Path, project_id: &str) {
    if project_id.is_empty() || project_id == "test-fixture" {
        return;
    }
    let project = ProjectId::from(project_id.to_owned());
    let Ok(owner) = owner(path, &project, None) else {
        return;
    };
    owner.invalidate_committed();
}

pub(crate) struct ProjectReadLease {
    owner: Arc<Owner>,
    repository: Option<AuthorityRepository>,
}
impl std::ops::Deref for ProjectReadLease {
    type Target = AuthorityRepository;
    fn deref(&self) -> &AuthorityRepository {
        self.repository
            .as_ref()
            .expect("read lease holds a connection")
    }
}
impl Drop for ProjectReadLease {
    fn drop(&mut self) {
        let Some(repository) = self.repository.take() else {
            return;
        };
        if let Ok(mut state) = self.owner.reads.lock() {
            state.idle.push(repository);
            state.active = state.active.saturating_sub(1);
        }
        self.owner.changed.notify_all();
    }
}

#[cfg(any(test, feature = "test-support"))]
struct OpenHook {
    path: PathBuf,
    run: Box<dyn FnOnce() + Send>,
}
#[cfg(any(test, feature = "test-support"))]
fn open_hook() -> &'static Mutex<Vec<OpenHook>> {
    use std::sync::OnceLock;
    static HOOK: OnceLock<Mutex<Vec<OpenHook>>> = OnceLock::new();
    HOOK.get_or_init(|| Mutex::new(Vec::new()))
}
#[cfg(any(test, feature = "test-support"))]
pub fn after_next_open_for_test(
    path: &Path,
    run: impl FnOnce() + Send + 'static,
) -> Result<(), ErrorInput> {
    open_hook()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(OpenHook {
            path: key(path)?,
            run: Box::new(run),
        });
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
struct AcquireHook {
    path: PathBuf,
    run: Box<dyn FnOnce() + Send>,
}
#[cfg(any(test, feature = "test-support"))]
fn acquire_hook() -> &'static Mutex<Vec<AcquireHook>> {
    static HOOK: OnceLock<Mutex<Vec<AcquireHook>>> = OnceLock::new();
    HOOK.get_or_init(|| Mutex::new(Vec::new()))
}
#[cfg(any(test, feature = "test-support"))]
pub fn before_next_acquire_lock_for_test(
    path: &Path,
    run: impl FnOnce() + Send + 'static,
) -> Result<(), ErrorInput> {
    acquire_hook()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(AcquireHook {
            path: key(path)?,
            run: Box::new(run),
        });
    Ok(())
}

impl Owner {
    fn verify_database_identity(&self) -> Result<(), ErrorInput> {
        if database_identity(&self.path)? == self.database_identity {
            return Ok(());
        }
        Err(ErrorInput::source(
            crate::project_storage::ProjectStorageError::Conflict(
                "Project database identity changed while its owner was active".into(),
            ),
        ))
    }

    fn with_read<T>(
        self: &Arc<Self>,
        deadline: Duration,
        read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let lease = self.lease(deadline)?;
        read(&lease)
    }

    fn lease(self: &Arc<Self>, deadline: Duration) -> Result<ProjectReadLease, ErrorInput> {
        self.verify_database_identity()?;
        let mut repository = self.acquire(deadline)?;
        repository.owner_revision = Some(Arc::clone(&self.revision));
        if let Err(error) = self.verify_database_identity() {
            drop(repository);
            if let Ok(mut state) = self.reads.lock() {
                state.active = state.active.saturating_sub(1);
                state.opened = state.opened.saturating_sub(1);
            }
            self.changed.notify_all();
            return Err(error);
        }
        Ok(ProjectReadLease {
            owner: Arc::clone(self),
            repository: Some(repository),
        })
    }

    fn acquire(self: &Arc<Self>, deadline: Duration) -> Result<AuthorityRepository, ErrorInput> {
        let started = Instant::now();
        loop {
            if self.closed.load(Ordering::Acquire) {
                return Err(OwnerReadError::Closed.into());
            }
            #[cfg(any(test, feature = "test-support"))]
            {
                let hook = acquire_hook().lock().ok().and_then(|mut hooks| {
                    hooks
                        .iter()
                        .position(|hook| hook.path == self.path)
                        .map(|index| hooks.remove(index).run)
                });
                if let Some(hook) = hook {
                    hook();
                }
            }
            let mut state = self
                .reads
                .lock()
                .map_err(|_| "Project data owner read lock poisoned")?;
            if self.closed.load(Ordering::Acquire) {
                return Err(OwnerReadError::Closed.into());
            }
            if let Some(repository) = state.idle.pop() {
                state.active += 1;
                drop(state);
                return Ok(repository);
            }
            if state.opened < READ_CONNECTIONS {
                state.opened += 1;
                state.opening += 1;
                drop(state);
                let opened =
                    crate::project_storage::ProjectDatabase::open_read(&self.path, &self.project)
                        .map(|db| {
                            AuthorityRepository::from_read_connection(
                                db,
                                &self.project,
                                self.database_identity,
                            )
                        });
                #[cfg(any(test, feature = "test-support"))]
                {
                    let hook = open_hook().lock().ok().and_then(|mut hooks| {
                        hooks
                            .iter()
                            .position(|hook| hook.path == self.path)
                            .map(|index| hooks.remove(index).run)
                    });
                    if let Some(hook) = hook {
                        hook();
                    }
                }
                match opened {
                    Ok(repository) => {
                        let mut state = self
                            .reads
                            .lock()
                            .map_err(|_| "Project data owner read lock poisoned")?;
                        if self.closed.load(Ordering::Acquire) {
                            drop(repository);
                            state.opening = state.opening.saturating_sub(1);
                            state.opened = state.opened.saturating_sub(1);
                            drop(state);
                            self.changed.notify_all();
                            return Err(OwnerReadError::Closed.into());
                        }
                        if let Err(error) = self.verify_database_identity() {
                            drop(repository);
                            state.opening = state.opening.saturating_sub(1);
                            state.opened = state.opened.saturating_sub(1);
                            drop(state);
                            self.changed.notify_all();
                            return Err(error);
                        }
                        state.opening = state.opening.saturating_sub(1);
                        state.active += 1;
                        drop(state);
                        return Ok(repository);
                    }
                    Err(error) => {
                        if let Ok(mut state) = self.reads.lock() {
                            state.opening = state.opening.saturating_sub(1);
                            state.opened = state.opened.saturating_sub(1);
                        }
                        self.changed.notify_all();
                        return Err(ErrorInput::from(error));
                    }
                }
            }
            let remaining = deadline.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(OwnerReadError::Busy.into());
            }
            let (next, timeout) = self
                .changed
                .wait_timeout(state, remaining)
                .map_err(|_| ErrorInput::message("Project data owner read lock poisoned"))?;
            drop(next);
            if timeout.timed_out() && started.elapsed() >= deadline {
                return Err(OwnerReadError::Busy.into());
            }
        }
    }

    fn invalidate_committed(&self) {
        if !self.closed.load(Ordering::Acquire) {
            self.revision.fetch_add(1, Ordering::AcqRel);
        }
    }
}

#[cfg(test)]
mod tests;
