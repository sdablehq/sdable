use super::project_files::ProjectFiles;
use sdable_core::error::ErrorInput;
use sdable_core::{ProjectId, guide::GuideStore};
use std::path::PathBuf;

pub(crate) struct GuideController {
    stores: ProjectFiles<GuideStore>,
}
impl GuideController {
    pub(crate) fn new() -> Self {
        Self {
            stores: ProjectFiles::default(),
        }
    }
    #[cfg(test)]
    pub(crate) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        self.stores.register(project, path)
    }
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        path: PathBuf,
        lifecycle: std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        self.stores
            .register_with_lifecycle(project, path, lifecycle)
    }
    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        self.stores.remove(project)
    }
    pub(crate) fn snapshot(&self, project: &ProjectId) -> Result<GuideStore, ErrorInput> {
        self.stores.snapshot(project)
    }
    pub(crate) fn accepted_directory(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<sdable_core::guide::GuideDirectoryEntry>, ErrorInput> {
        self.stores.reader(project)?.lock()?.accepted_guide_directory(project).map_err(ErrorInput::from)
    }

    pub(crate) fn update<T>(
        &self,
        project: &ProjectId,
        update: impl FnOnce(&mut GuideStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.stores.update(project, update)
    }
    pub(crate) fn update_with_continuation<T>(
        &self,
        project: &ProjectId,
        permit: &super::project_handle::ProjectContinuation,
        update: impl FnOnce(&mut GuideStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.stores
            .update_with_continuation(project, permit, update)
    }
}
