use sdable_core::error::ErrorInput;
#[cfg(test)]
mod read_concurrency_tests;
#[cfg(test)]
mod tests;
pub(crate) mod transfer;
use super::project_files::ProjectFiles;
use sdable_core::{
    ProjectId,
    principle::{PrincipleApplication, PrincipleRecord, PrincipleScope, PrincipleStore},
    session_context::InternalPromptConfiguration,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub struct BehaviorController {
    global: crate::config_store::ConfigurationStore<PrincipleStore>,
    global_path: PathBuf,
    projects: ProjectFiles<PrincipleStore>,
    paths: Mutex<BTreeMap<ProjectId, PathBuf>>,
    transfer_paths: Mutex<BTreeMap<ProjectId, PathBuf>>,
    operation: Mutex<()>,
    pub(crate) internal_prompts: Option<InternalPromptConfiguration>,
}
impl BehaviorController {
    pub(crate) fn new(
        global: crate::config_store::ConfigurationStore<PrincipleStore>,
        global_path: PathBuf,
        internal_prompts: Option<InternalPromptConfiguration>,
    ) -> Self {
        Self {
            global,
            global_path,
            projects: ProjectFiles::default(),
            paths: Mutex::new(BTreeMap::new()),
            transfer_paths: Mutex::new(BTreeMap::new()),
            operation: Mutex::new(()),
            internal_prompts,
        }
    }
    #[cfg(test)]
    pub(crate) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        let transfer_path = path.with_extension("transfer.json");
        self.register_with_transfer_path(project, path, transfer_path)
    }
    #[cfg(test)]
    pub(crate) fn register_with_transfer_path(
        &self,
        project: &ProjectId,
        database_path: PathBuf,
        transfer_path: PathBuf,
    ) -> Result<(), ErrorInput> {
        self.register_with_lifecycle(
            project,
            database_path,
            transfer_path,
            super::project_handle::ProjectLifecycle::active_for_test(),
        )
    }
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        database_path: PathBuf,
        transfer_path: PathBuf,
        lifecycle: std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.projects
            .register_with_lifecycle(project, database_path.clone(), lifecycle)?;
        self.paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .insert(project.clone(), database_path);
        self.transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .insert(project.clone(), transfer_path);
        Ok(())
    }
    pub(crate) fn ensure_removable(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.ensure_project_settled(project)
    }
    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.ensure_project_settled(project)?;
        self.projects.remove(project)?;
        self.transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .remove(project);
        self.paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .remove(project);
        Ok(())
    }
    pub(crate) fn close_after_startup_failure(
        &self,
        project: &ProjectId,
    ) -> Result<(), ErrorInput> {
        self.projects.remove(project)?;
        self.transfer_paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .remove(project);
        self.paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .remove(project);
        Ok(())
    }
    pub(crate) fn snapshot(&self, project: &ProjectId) -> Result<PrincipleStore, ErrorInput> {
        let global = self.global.verified()?;
        self.ensure_settled()?;
        let local = self.projects.refresh(project)?;
        self.ensure_settled()?;
        PrincipleStore::effective_snapshot(&global, &local, project).map_err(ErrorInput::message)
    }
    pub(crate) fn create_principle(
        &self,
        project: &ProjectId,
        scope: &str,
        application: PrincipleApplication,
        title: String,
        content: String,
    ) -> Result<PrincipleRecord, ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.ensure_settled()?;
        let scope = principle_scope(project, scope)?;
        self.project_path(project)?;
        let current = self.snapshot(project)?;
        self.update_partition(project, &scope, |store| {
            let record = store.create(scope.clone(), application, title, content)?;
            if current
                .records()
                .iter()
                .any(|existing| existing.matches_key(&record.key))
            {
                return Err("Principle random identity collision".into());
            }
            Ok(record)
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_principle(
        &self,
        project: &ProjectId,
        key: &str,
        expected_revision: u64,
        scope: &str,
        application: PrincipleApplication,
        title: String,
        content: String,
    ) -> Result<PrincipleRecord, ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.ensure_settled()?;
        let target = principle_scope(project, scope)?;
        let mut effective = PrincipleStore::effective_snapshot(
            &self.global_snapshot()?,
            &self.projects.refresh(project)?,
            project,
        )
        .map_err(sdable_core::error::ErrorInput::message)?;
        let before = effective
            .records()
            .iter()
            .find(|record| record.key == key)
            .cloned()
            .ok_or_else(|| crate::agents::tool_rejection("Principle is not registered"))?;
        let after = effective.update(
            project,
            key,
            expected_revision,
            target.clone(),
            application,
            title,
            content,
        )?;
        if before.scope == target {
            self.update_partition(project, &target, |store| {
                store
                    .compare_exchange_record(Some(&before), Some(&after))
                    .map_err(sdable_core::error::ErrorInput::message)?;
                Ok(())
            })?;
        } else {
            self.begin_transfer(project, before, after.clone())?;
        }
        Ok(after)
    }
    pub(crate) fn delete_principle(
        &self,
        project: &ProjectId,
        key: &str,
        expected_revision: u64,
    ) -> Result<PrincipleRecord, ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.ensure_settled()?;
        let effective = PrincipleStore::effective_snapshot(
            &self.global_snapshot()?,
            &self.projects.refresh(project)?,
            project,
        )
        .map_err(sdable_core::error::ErrorInput::message)?;
        let scope = effective
            .records()
            .iter()
            .find(|record| record.key == key)
            .ok_or_else(|| crate::agents::tool_rejection("Principle is not registered"))?
            .scope
            .clone();
        self.update_partition(project, &scope, |store| {
            (store.delete(project, key, expected_revision)).map_err(ErrorInput::from)
        })
    }
    #[cfg(test)]
    pub(crate) fn recover_transfers(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        let _operation = self
            .operation
            .lock()
            .map_err(|_| "Principle operation lock poisoned")?;
        self.recover_transfer(project, None)
    }
    pub(crate) fn recover_transfers_for_activation(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        self.recover_transfers_for_activation_typed(project, lifecycle)
            .map_err(|failure| failure.error.into())
    }
    fn project_path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        self.paths
            .lock()
            .map_err(|_| "Principle path registry lock poisoned")?
            .get(project)
            .cloned()
            .ok_or_else(|| "Project Principles are not activated".into())
    }
    fn global_snapshot(&self) -> Result<PrincipleStore, ErrorInput> {
        Ok(self.global.verified()?.clone())
    }
    fn partition(
        &self,
        project: &ProjectId,
        scope: &PrincipleScope,
    ) -> Result<PrincipleStore, ErrorInput> {
        match scope {
            PrincipleScope::Global => self.global_snapshot(),
            PrincipleScope::Project { project_id } if project_id == project => {
                self.projects.refresh(project)
            }
            _ => Err("Principle transfer belongs to another Project".into()),
        }
    }
    fn recovery_partition(
        &self,
        project: &ProjectId,
        scope: &PrincipleScope,
        lifecycle: Option<&std::sync::Arc<super::project_handle::ProjectLifecycle>>,
    ) -> Result<PrincipleStore, ErrorInput> {
        match (scope, lifecycle) {
            (PrincipleScope::Project { project_id }, Some(lifecycle)) if project_id == project => {
                self.projects.recovery_refresh(project, lifecycle)
            }
            _ => self.partition(project, scope),
        }
    }
    fn recovery_update_partition<T>(
        &self,
        project: &ProjectId,
        scope: &PrincipleScope,
        lifecycle: Option<&std::sync::Arc<super::project_handle::ProjectLifecycle>>,
        update: impl FnOnce(&mut PrincipleStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        match (scope, lifecycle) {
            (PrincipleScope::Project { project_id }, Some(lifecycle)) if project_id == project => {
                self.projects.recovery_update(project, lifecycle, update)
            }
            _ => self.update_partition(project, scope, update),
        }
    }
    fn update_partition<T>(
        &self,
        project: &ProjectId,
        scope: &PrincipleScope,
        update: impl FnOnce(&mut PrincipleStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        match scope {
            PrincipleScope::Global => {
                let mut current = self.global.verified()?;
                let mut next = current.clone();
                let result = update(&mut next)?;
                if next
                    .records()
                    .iter()
                    .any(|record| record.scope != PrincipleScope::Global)
                {
                    return Err("Global Principles contain Project-owned data".into());
                }
                current.commit(next)?;
                Ok(result)
            }
            PrincipleScope::Project { project_id } if project_id == project => {
                self.projects.refresh(project)?;
                self.projects.update(project, update)
            }
            _ => Err("Principle transfer belongs to another Project".into()),
        }
    }
}
fn principle_scope(project: &ProjectId, scope: &str) -> Result<PrincipleScope, ErrorInput> {
    match scope {
        "global" => Ok(PrincipleScope::Global),
        "project" => Ok(PrincipleScope::Project {
            project_id: project.clone(),
        }),
        _ => Err(crate::agents::tool_rejection(format!(
            "unsupported Principle scope: {scope}"
        ))),
    }
}
fn require_file(path: &Path) -> Result<(), ErrorInput> {
    let metadata = std::fs::symlink_metadata(path).map_err(ErrorInput::from)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("Principle path must be an existing regular file".into());
    }
    Ok(())
}
