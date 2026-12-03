use super::project_handle::{ProjectGuard, ProjectHandle};
use sdable_core::error::ErrorInput;
use sdable_core::{
    ProjectId,
    configuration_storage::{ConfigurationIdentity as Identity, SqliteConfiguration},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub(crate) trait ProjectFile: Clone + Serialize + DeserializeOwned + Send + 'static {
    fn identity(project: &ProjectId) -> Identity;
    fn validate_owner(&self, project: &ProjectId) -> Result<(), String>;
}

pub(crate) struct ProjectFiles<T> {
    entries: Mutex<BTreeMap<ProjectId, ConfigurationChannels<T>>>,
}

#[derive(Clone)]
struct ConfigurationChannels<T> {
    writer: ProjectHandle<Arc<SqliteConfiguration<T>>>,
    reader: ProjectHandle<Arc<SqliteConfiguration<T>>>,
}

impl<T> Default for ProjectFiles<T> {
    fn default() -> Self {
        Self {
            entries: Mutex::new(BTreeMap::new()),
        }
    }
}

impl<T: ProjectFile> ProjectFiles<T> {
    #[cfg(test)]
    pub(crate) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        self.register_with_lifecycle(
            project,
            path,
            super::project_handle::ProjectLifecycle::active_for_test(),
        )
    }
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        path: PathBuf,
        lifecycle: std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        if self
            .entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?
            .contains_key(project)
        {
            return Err("Project configuration already activated".into());
        }
        let expected = project.clone();
        let owner = SqliteConfiguration::open(path, T::identity(project), move |value: &T| {
            value.validate_owner(&expected)
        })
        .map_err(ErrorInput::from)?;
        let owner = Arc::new(owner);
        let channels = ConfigurationChannels {
            writer: ProjectHandle::with_lifecycle(project, owner.clone(), lifecycle.clone()),
            reader: ProjectHandle::with_lifecycle(project, owner, lifecycle),
        };
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?;
        if entries.contains_key(project) {
            return Err("Project configuration already activated".into());
        }
        entries.insert(project.clone(), channels);
        Ok(())
    }

    pub(super) fn reader(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<Arc<SqliteConfiguration<T>>>, ErrorInput> {
        self.entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?
            .get(project)
            .map(|channels| channels.reader.clone())
            .ok_or_else(|| ErrorInput::message("Project configuration is not activated"))
    }

    fn writer(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<Arc<SqliteConfiguration<T>>>, ErrorInput> {
        self.entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?
            .get(project)
            .map(|channels| channels.writer.clone())
            .ok_or_else(|| ErrorInput::message("Project configuration is not activated"))
    }

    fn entry(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectGuard<Arc<SqliteConfiguration<T>>>, ErrorInput> {
        self.writer(project)?.lock()
    }

    pub(crate) fn recovery_entry(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<ProjectGuard<Arc<SqliteConfiguration<T>>>, ErrorInput> {
        self.writer(project)?.lock_recovery(lifecycle)
    }
    pub(crate) fn recovery_refresh(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<T, ErrorInput> {
        self.reader(project)?
            .lock_recovery(lifecycle)?
            .verified_snapshot()
            .map(|snapshot| snapshot.value)
            .map_err(ErrorInput::from)
    }
    pub(crate) fn recovery_update<R>(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
        update: impl FnOnce(&mut T) -> Result<R, ErrorInput>,
    ) -> Result<R, ErrorInput> {
        Self::update_owned(self.recovery_entry(project, lifecycle)?, update)
    }

    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let handle = self
            .entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?
            .get(project)
            .cloned();
        if let Some(handle) = handle {
            handle.reader.close();
            handle.writer.close();
            let mut entries = self
                .entries
                .lock()
                .map_err(|_| "Project configuration registry lock poisoned")?;
            if entries
                .get(project)
                .is_some_and(|current| current.writer.same(&handle.writer))
            {
                entries.remove(project);
            }
        }
        Ok(())
    }

    pub(crate) fn refresh(&self, project: &ProjectId) -> Result<T, ErrorInput> {
        self.reader(project)?
            .lock()?
            .verified_snapshot()
            .map(|snapshot| snapshot.value)
            .map_err(ErrorInput::from)
    }

    pub(crate) fn snapshot(&self, project: &ProjectId) -> Result<T, ErrorInput> {
        self.reader(project)?
            .lock()?
            .verified_snapshot()
            .map(|snapshot| snapshot.value)
            .map_err(ErrorInput::from)
    }

    pub(crate) fn snapshot_with_continuation(
        &self,
        project: &ProjectId,
        permit: &super::project_handle::ProjectContinuation,
    ) -> Result<T, ErrorInput> {
        let handle = self.reader(project)?;
        handle
            .lock_continuation(permit)?
            .verified_snapshot()
            .map(|snapshot| snapshot.value)
            .map_err(ErrorInput::from)
    }

    pub(crate) fn all_snapshots(&self) -> Result<Vec<T>, ErrorInput> {
        let handles = self
            .entries
            .lock()
            .map_err(|_| "Project configuration registry lock poisoned")?
            .values()
            .map(|channels| channels.reader.clone())
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .filter(|handle| handle.available_to_business())
            .map(|handle| {
                handle
                    .lock()?
                    .verified_snapshot()
                    .map(|snapshot| snapshot.value)
                    .map_err(ErrorInput::from)
            })
            .collect()
    }

    pub(crate) fn update<R>(
        &self,
        project: &ProjectId,
        update: impl FnOnce(&mut T) -> Result<R, ErrorInput>,
    ) -> Result<R, ErrorInput> {
        Self::update_owned(self.entry(project)?, update)
    }
    pub(crate) fn update_with_continuation<R>(
        &self,
        project: &ProjectId,
        permit: &super::project_handle::ProjectContinuation,
        update: impl FnOnce(&mut T) -> Result<R, ErrorInput>,
    ) -> Result<R, ErrorInput> {
        let handle = self.writer(project)?;
        Self::update_owned(handle.lock_continuation(permit)?, update)
    }
    fn update_owned<R>(
        owner: ProjectGuard<Arc<SqliteConfiguration<T>>>,
        update: impl FnOnce(&mut T) -> Result<R, ErrorInput>,
    ) -> Result<R, ErrorInput> {
        let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
        let mut candidate = current.value.clone();
        let result = update(&mut candidate)?;
        if serde_json::to_value(&candidate).map_err(ErrorInput::from)?
            == serde_json::to_value(&current.value).map_err(ErrorInput::from)?
        {
            return Ok(result);
        }
        owner
            .update(&current.revision, |value| {
                *value = candidate;
                Ok(())
            })
            .map_err(ErrorInput::from)?;
        Ok(result)
    }
}

impl ProjectFile for sdable_core::runtime::RuntimeStore {
    fn identity(project: &ProjectId) -> Identity {
        Self::storage_identity(project)
    }
    fn validate_owner(&self, project: &ProjectId) -> Result<(), String> {
        self.validate_storage(project)
    }
}

impl ProjectFile for sdable_core::guide::GuideStore {
    fn identity(project: &ProjectId) -> Identity {
        Self::storage_identity(project)
    }
    fn validate_owner(&self, project: &ProjectId) -> Result<(), String> {
        self.validate_storage(project)
    }
}

impl ProjectFile for sdable_core::principle::PrincipleStore {
    fn identity(project: &ProjectId) -> Identity {
        Self::storage_identity(project)
    }
    fn validate_owner(&self, project: &ProjectId) -> Result<(), String> {
        self.validate_current()?;
        self.validate_project_owner(project)
    }
}

#[cfg(test)]
pub(crate) fn create_test_project_file<T: ProjectFile>(
    path: &std::path::Path,
    project: &ProjectId,
    value: T,
) {
    value.validate_owner(project).unwrap();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    sdable_core::project_storage::ProjectDatabase::create(path, project).unwrap();
    let expected = project.clone();
    let owner = SqliteConfiguration::open(path, T::identity(project), move |candidate: &T| {
        candidate.validate_owner(&expected)
    })
    .unwrap();
    let snapshot = owner.verified_snapshot().unwrap();
    owner
        .update(&snapshot.revision, |candidate| {
            *candidate = value;
            Ok(())
        })
        .unwrap();
}

#[cfg(test)]
pub(crate) fn read_test_project_file<T: ProjectFile>(
    path: &std::path::Path,
    project: &ProjectId,
) -> T {
    let identity = T::identity(project);
    let db = rusqlite::Connection::open(path).unwrap();
    serde_json::from_value(
        sdable_core::configuration_storage::read_value(&db, &identity)
            .unwrap()
            .value,
    )
    .unwrap()
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use crate::control_plane::project_handle::ProjectLifecycle;

    #[test]
    fn configuration_reads_bypass_queued_writer_and_retire_with_original_lifecycle() {
        use sdable_core::{authority_storage::AuthorityRepository, runtime::RuntimeStore};
        use std::{sync::mpsc, time::Duration};
        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("queued-configuration".to_owned());
        let other = ProjectId::from("other-configuration".to_owned());
        let path = directory.path().join("project.sqlite3");
        let other_path = directory.path().join("other.sqlite3");
        create_test_project_file(&path, &project, RuntimeStore::default());
        create_test_project_file(&other_path, &other, RuntimeStore::default());
        let lifecycle = ProjectLifecycle::active_for_test();
        let stores = Arc::new(ProjectFiles::<RuntimeStore>::default());
        stores
            .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
            .unwrap();
        stores.register(&other, other_path).unwrap();
        let stale_reader = stores.reader(&project).unwrap();
        let permit = stores.entry(&project).unwrap().continuation().unwrap();
        let mut authority = AuthorityRepository::open_project(&path, &project).unwrap();
        let transaction = authority.begin_project(&project, &[], &[]).unwrap();
        let worker_stores = stores.clone();
        let worker_project = project.clone();
        let (prepared, queued) = mpsc::channel();
        let writer = std::thread::spawn(move || {
            worker_stores.update(&worker_project, |runtime| {
                runtime
                    .set_workspace_command(worker_project.clone(), "after-commit".into())
                    .unwrap();
                prepared.send(()).unwrap();
                Ok(())
            })
        });
        queued.recv_timeout(Duration::from_secs(2)).unwrap();
        let reader_stores = stores.clone();
        let reader_project = project.clone();
        let (sent, received) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            sent.send(reader_stores.snapshot(&reader_project)).unwrap();
        });
        let observed = received.recv_timeout(Duration::from_secs(1));
        let other_result = stores.update(&other, |runtime| {
            runtime
                .set_workspace_command(other.clone(), "independent".into())
                .unwrap();
            Ok(())
        });
        drop(transaction);
        writer.join().unwrap().unwrap();
        reader.join().unwrap();
        assert_eq!(observed.unwrap().unwrap().workspace_command(&project), "");
        other_result.unwrap();
        assert_eq!(
            stores
                .snapshot(&project)
                .unwrap()
                .workspace_command(&project),
            "after-commit"
        );
        lifecycle.set("Quiescing");
        assert!(stores.snapshot(&project).is_err());
        assert!(
            stores
                .recovery_refresh(&project, &ProjectLifecycle::preparing())
                .is_err()
        );
        assert!(stores.recovery_refresh(&project, &lifecycle).is_ok());
        assert!(stores.snapshot_with_continuation(&project, &permit).is_ok());
        stores.remove(&project).unwrap();
        assert!(stale_reader.lock_recovery(&lifecycle).is_err());
        assert!(stale_reader.lock_continuation(&permit).is_err());
        assert_eq!(
            stores.snapshot(&other).unwrap().workspace_command(&other),
            "independent"
        );
        stores.register(&project, path).unwrap();
        assert!(stores.snapshot(&project).is_ok());
    }

    #[test]
    fn continuation_update_retains_original_value_after_sqlite_write_failure() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("continuation-save".to_owned());
        create_test_project_file(
            &path,
            &project,
            sdable_core::runtime::RuntimeStore::default(),
        );
        let lifecycle = ProjectLifecycle::active_for_test();
        let stores = ProjectFiles::<sdable_core::runtime::RuntimeStore>::default();
        stores
            .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
            .unwrap();
        let permit = stores.entry(&project).unwrap().continuation().unwrap();
        let fault = rusqlite::Connection::open(&path).unwrap();
        fault.execute_batch("CREATE TRIGGER reject_continuation BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(ABORT,'continuation save failed'); END;").unwrap();
        lifecycle.set("Quiescing");
        assert!(stores.snapshot(&project).is_err());
        assert_eq!(
            stores
                .snapshot_with_continuation(&project, &permit)
                .unwrap()
                .workspace_command(&project),
            ""
        );
        let mut update_called = false;
        let error = stores
            .update_with_continuation(&project, &permit, |value| {
                update_called = true;
                value
                    .set_workspace_command(project.clone(), "prepare 42".into())
                    .unwrap();
                Ok(())
            })
            .unwrap_err();
        assert!(update_called);
        let sql_error = error
            .find_source::<rusqlite::Error>()
            .expect("original SQLite error");
        assert!(sql_error.to_string().contains("continuation save failed"));
        fault
            .execute_batch("DROP TRIGGER reject_continuation")
            .unwrap();
        assert_eq!(
            read_test_project_file::<sdable_core::runtime::RuntimeStore>(&path, &project)
                .workspace_command(&project),
            ""
        );
        stores
            .update_with_continuation(&project, &permit, |value| {
                assert_eq!(value.workspace_command(&project), "");
                value
                    .set_workspace_command(project.clone(), "prepare 42".into())
                    .unwrap();
                Ok(())
            })
            .unwrap();
        assert_eq!(
            read_test_project_file::<sdable_core::runtime::RuntimeStore>(&path, &project)
                .workspace_command(&project),
            "prepare 42"
        );
        assert_eq!(
            stores
                .snapshot_with_continuation(&project, &permit)
                .unwrap()
                .workspace_command(&project),
            "prepare 42"
        );
        permit.revoke();
        assert!(
            stores
                .snapshot_with_continuation(&project, &permit)
                .is_err()
        );
        assert!(
            stores
                .update_with_continuation(&project, &permit, |_| Ok(()))
                .is_err()
        );
    }
    #[test]
    fn project_configuration_recovery_is_owned_and_normal_reads_wait_for_activation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("candidate".to_owned());
        create_test_project_file(
            &path,
            &project,
            sdable_core::runtime::RuntimeStore::default(),
        );
        let lifecycle = ProjectLifecycle::preparing();
        let stores = ProjectFiles::<sdable_core::runtime::RuntimeStore>::default();
        stores
            .register_with_lifecycle(&project, path, lifecycle.clone())
            .unwrap();
        assert!(stores.snapshot(&project).is_err());
        lifecycle.set("Activating");
        assert!(stores.snapshot(&project).is_err());
        assert!(
            stores
                .recovery_refresh(&project, &ProjectLifecycle::preparing())
                .is_err()
        );
        stores
            .recovery_update(&project, &lifecycle, |runtime| {
                runtime.reconcile_interrupted_operations();
                Ok(())
            })
            .unwrap();
        lifecycle.set("Active");
        assert!(stores.snapshot(&project).is_ok());
        lifecycle.set("Inactive");
        assert!(stores.snapshot(&project).is_err());
    }

    #[test]
    fn runtime_guide_and_behavior_reads_share_the_bounded_project_owner_pool() {
        use sdable_core::{
            ProjectId,
            authority_storage::{AuthorityRepository, OwnerReadError, read_owned},
            guide::GuideStore,
            principle::PrincipleStore,
            runtime::RuntimeStore,
        };
        use std::time::Duration;

        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("shared-configuration-owner".to_owned());
        let path = directory.path().join("project.sqlite3");
        drop(AuthorityRepository::create_project(&path, &project).unwrap());
        let lifecycle = ProjectLifecycle::active_for_test();
        let runtime = ProjectFiles::<RuntimeStore>::default();
        let guide = ProjectFiles::<GuideStore>::default();
        let behavior = ProjectFiles::<PrincipleStore>::default();
        runtime
            .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
            .unwrap();
        guide
            .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
            .unwrap();
        behavior
            .register_with_lifecycle(&project, path.clone(), lifecycle)
            .unwrap();
        let start = std::sync::Barrier::new(9);
        let release = std::sync::Barrier::new(9);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let path = path.clone();
                let project = project.clone();
                let start = &start;
                let release = &release;
                scope.spawn(move || {
                    read_owned(&path, &project, Duration::from_secs(5), |_| {
                        start.wait();
                        release.wait();
                        Ok(())
                    })
                    .unwrap();
                });
            }
            start.wait();
            for error in [
                runtime.snapshot(&project).unwrap_err(),
                guide.snapshot(&project).unwrap_err(),
                behavior.snapshot(&project).unwrap_err(),
            ] {
                assert!(
                    error
                        .find_source::<OwnerReadError>()
                        .is_some_and(|error| *error == OwnerReadError::Busy)
                );
            }
            release.wait();
        });
        assert!(runtime.snapshot(&project).is_ok());
        assert!(guide.snapshot(&project).is_ok());
        assert!(behavior.snapshot(&project).is_ok());
    }
}
