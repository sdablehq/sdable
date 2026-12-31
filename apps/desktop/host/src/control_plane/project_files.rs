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
