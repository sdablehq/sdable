use super::*;
use crate::control_plane::project_handle::ProjectHandle;
use sdable_core::authority_storage::READ_DEADLINE;
use sdable_core::error::ErrorInput;

#[derive(Default)]
pub(crate) struct ProjectAuthorityRegistry {
    repositories: Mutex<BTreeMap<ProjectId, AuthorityChannels>>,
}
#[derive(Clone)]
struct AuthorityChannels {
    writer: ProjectHandle<AuthorityRepository>,
    reader: ProjectHandle<()>,
    path: PathBuf,
}
pub(crate) fn order_state(project: &ProjectId) -> std::sync::Arc<std::sync::Mutex<()>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static LOCKS: OnceLock<Mutex<HashMap<ProjectId, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = locks
        .entry(project.clone())
        .or_insert_with(|| Arc::new(Mutex::new(())));
    Arc::clone(entry)
}

#[cfg(any(test, debug_assertions))]
mod held_guard {
    use std::cell::Cell;
    thread_local! {
        static DEPTH: Cell<usize> = const { Cell::new(0) };
    }
    pub(crate) struct HeldGuard(());
    impl HeldGuard {
        pub(crate) fn enter() -> Self {
            DEPTH.with(|depth| depth.set(depth.get() + 1));
            Self(())
        }
    }
    impl Drop for HeldGuard {
        fn drop(&mut self) {
            DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
        }
    }
    pub(crate) fn held() -> bool {
        DEPTH.with(|depth| depth.get() > 0)
    }
}
#[cfg(any(test, debug_assertions))]
pub(crate) use held_guard::{HeldGuard, held as authority_guard_held_on_current_thread};

#[cfg(any(test, debug_assertions))]
pub(crate) fn assert_publish_has_no_authority_guard() {
    assert!(
        !authority_guard_held_on_current_thread(),
        "publish_change_summaries ran while this thread still holds an Authority guard"
    );
}

#[derive(Clone)]
pub(crate) struct ProjectWriter {
    handle: ProjectHandle<AuthorityRepository>,
}

impl ProjectWriter {
    pub(crate) fn write<T>(
        &self,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut guard = self.handle.lock()?;
        #[cfg(any(test, debug_assertions))]
        let _held = HeldGuard::enter();
        write(&mut guard)
    }
    pub(crate) fn write_recovery<T>(
        &self,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.write_recovery_result(lifecycle, ErrorInput::from, write)
    }
    pub(crate) fn write_recovery_result<T, E>(
        &self,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        map_lock_error: impl Fn(ErrorInput) -> E,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut guard = self
            .handle
            .lock_recovery(lifecycle)
            .map_err(&map_lock_error)?;
        #[cfg(any(test, debug_assertions))]
        let _held = HeldGuard::enter();
        write(&mut guard)
    }
    pub(crate) fn write_continuation<T>(
        &self,
        continuation: &crate::control_plane::project_handle::ProjectContinuation,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut guard = self.handle.lock_continuation(continuation)?;
        #[cfg(any(test, debug_assertions))]
        let _held = HeldGuard::enter();
        write(&mut guard)
    }
    pub(crate) fn write_admitted<T>(
        &self,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<(T, crate::control_plane::project_handle::ProjectContinuation), ErrorInput> {
        let mut guard = self.handle.lock()?;
        #[cfg(any(test, debug_assertions))]
        let _held = HeldGuard::enter();
        let continuation = guard.continuation()?;
        let value = write(&mut guard)?;
        Ok((value, continuation))
    }
}

impl ProjectAuthorityRegistry {
    fn handle(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<AuthorityRepository>, ErrorInput> {
        self.repositories
            .lock()
            .map_err(|_| "Project Authority registry lock poisoned")?
            .get(project)
            .map(|channels| channels.writer.clone())
            .ok_or_else(|| format!("Project storage is not open: {}", project.as_str()))
            .map_err(sdable_core::error::ErrorInput::message)
    }
    pub(crate) fn writer(&self, project: &ProjectId) -> Result<ProjectWriter, ErrorInput> {
        Ok(ProjectWriter {
            handle: self.handle(project)?,
        })
    }
    pub(crate) fn projects(&self) -> Result<Vec<ProjectId>, ErrorInput> {
        self.repositories
            .lock()
            .map(|repositories| repositories.keys().cloned().collect())
            .map_err(|_| "Project Authority lock poisoned".into())
    }
    pub(crate) fn active_projects(&self) -> Result<Vec<ProjectId>, ErrorInput> {
        let readers = self
            .repositories
            .lock()
            .map_err(|_| "Project Authority lock poisoned")?
            .iter()
            .map(|(project, channels)| (project.clone(), channels.reader.clone()))
            .collect::<Vec<_>>();
        Ok(readers
            .into_iter()
            .filter(|(_, reader)| reader.available_to_business())
            .map(|(project, _)| project)
            .collect())
    }
    #[cfg(test)]
    pub(super) fn insert(
        &self,
        project: ProjectId,
        repository: AuthorityRepository,
    ) -> Result<(), ErrorInput> {
        self.insert_with_lifecycle(
            project,
            repository,
            crate::control_plane::project_handle::ProjectLifecycle::active_for_test(),
        )
    }
    pub(super) fn insert_with_lifecycle(
        &self,
        project: ProjectId,
        repository: AuthorityRepository,
        lifecycle: std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        repository
            .validate_project_contents(&project)
            .map_err(ErrorInput::from)?;
        if project.as_str().is_empty() {
            return Err("Project storage requires a registered identity".into());
        }
        let path = repository.database_path()?;
        let mut repositories = self
            .repositories
            .lock()
            .map_err(|_| "Project Authority lock poisoned")?;
        if repositories.contains_key(&project) {
            return Err("Project storage is already open".into());
        }
        let channels = AuthorityChannels {
            writer: ProjectHandle::with_lifecycle(&project, repository, lifecycle.clone()),
            reader: ProjectHandle::with_lifecycle(&project, (), lifecycle),
            path,
        };
        repositories.insert(project, channels);
        Ok(())
    }
    pub(crate) fn reader(&self, project: &ProjectId) -> Result<ProjectHandle<()>, ErrorInput> {
        self.repositories
            .lock()
            .map_err(|_| "Project Authority registry lock poisoned")?
            .get(project)
            .map(|channels| channels.reader.clone())
            .ok_or_else(|| {
                ErrorInput::message(format!("Project storage is not open: {}", project.as_str()))
            })
    }
    pub(crate) fn read_owned<T>(
        &self,
        project: &ProjectId,
        read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let path = self.path(project)?;
        self.reader(project)?.check_available()?;
        sdable_core::authority_storage::read_owned(&path, project, READ_DEADLINE, read)
    }
    pub(crate) fn read_owned_recovery<T>(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let path = self.path(project)?;
        self.reader(project)?.check_recovery(lifecycle)?;
        sdable_core::authority_storage::read_owned(&path, project, READ_DEADLINE, read)
    }
    pub(crate) fn read_owned_continuation<T>(
        &self,
        project: &ProjectId,
        continuation: &crate::control_plane::project_handle::ProjectContinuation,
        read: impl FnOnce(&AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let path = self.path(project)?;
        self.reader(project)?.check_continuation(continuation)?;
        sdable_core::authority_storage::read_owned(&path, project, READ_DEADLINE, read)
    }
    pub(crate) fn read_owned_ordered<T>(
        &self,
        project: &ProjectId,
        order: &std::sync::atomic::AtomicU64,
        read: impl FnOnce(&AuthorityRepository, u64) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let path = self.path(project)?;
        self.reader(project)?.check_available()?;
        let lock = order_state(project);
        sdable_core::authority_storage::read_owned(&path, project, READ_DEADLINE, |repository| {
            repository.with_ordered_read_snapshot_locked(
                &lock,
                || crate::next_projection_revision(order),
                read,
            )
        })
    }
    pub(crate) fn read_owned_ordered_continuation<T>(
        &self,
        project: &ProjectId,
        continuation: &crate::control_plane::project_handle::ProjectContinuation,
        order: &std::sync::atomic::AtomicU64,
        read: impl FnOnce(&AuthorityRepository, u64) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let path = self.path(project)?;
        self.reader(project)?.check_continuation(continuation)?;
        let lock = order_state(project);
        sdable_core::authority_storage::read_owned(&path, project, READ_DEADLINE, |repository| {
            repository.with_ordered_read_snapshot_locked(
                &lock,
                || crate::next_projection_revision(order),
                read,
            )
        })
    }
    pub(crate) fn write_owned<T>(
        &self,
        project: &ProjectId,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.writer(project)?.write(write)
    }
    pub(crate) fn write_owned_recovery<T>(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.writer(project)?.write_recovery(lifecycle, write)
    }
    pub(crate) fn write_owned_recovery_result<T, E>(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        map_lock_error: impl Fn(ErrorInput) -> E,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, E>,
    ) -> Result<T, E> {
        self.writer(project)
            .map_err(&map_lock_error)?
            .write_recovery_result(lifecycle, map_lock_error, write)
    }
    pub(crate) fn write_owned_continuation<T>(
        &self,
        project: &ProjectId,
        continuation: &crate::control_plane::project_handle::ProjectContinuation,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.writer(project)?
            .write_continuation(continuation, write)
    }
    pub(crate) fn write_owned_admitted<T>(
        &self,
        project: &ProjectId,
        write: impl FnOnce(&mut AuthorityRepository) -> Result<T, ErrorInput>,
    ) -> Result<(T, crate::control_plane::project_handle::ProjectContinuation), ErrorInput> {
        self.writer(project)?.write_admitted(write)
    }
    pub(crate) fn path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        self.repositories
            .lock()
            .map_err(|_| "Project Authority lock poisoned")?
            .get(project)
            .map(|channels| channels.path.clone())
            .ok_or_else(|| {
                ErrorInput::message(format!("Project storage is not open: {}", project.as_str()))
            })
    }
    pub(super) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let handle = self
            .repositories
            .lock()
            .map_err(|_| "Project Authority registry lock poisoned")?
            .get(project)
            .cloned();
        if let Some(handle) = handle {
            handle.reader.close();
            handle.writer.close();
            let mut repositories = self
                .repositories
                .lock()
                .map_err(|_| "Project Authority registry lock poisoned")?;
            if repositories
                .get(project)
                .is_some_and(|current| current.writer.same(&handle.writer))
            {
                repositories.remove(project);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
