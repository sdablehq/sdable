use super::*;
use std::{collections::BTreeMap, sync::Mutex};
use worktree_git::query::{self, Directory};

#[derive(Default)]
struct ResourceValue {
    resources: Option<Option<GitWorkspaceResources>>,
    execution_directory: Option<PathBuf>,
}
impl ResourceValue {
    fn verified(workspace: &VerifiedWorkspace) -> Self {
        Self {
            resources: Some(Some(GitWorkspaceResources {
                entry: workspace.path.join(".git"),
                workspace: workspace.path.clone(),
                git_dir: workspace.git_dir.clone(),
                common_dir: workspace.common_dir.clone(),
            })),
            execution_directory: Some(workspace.path.clone()),
        }
    }
}
type ResourceSlot = Arc<Mutex<ResourceValue>>;

#[derive(Default)]
pub(super) struct ProviderResources {
    slots: Mutex<BTreeMap<PathBuf, ResourceSlot>>,
}

impl ProviderResources {
    fn slot(&self, path: &Path) -> Result<ResourceSlot, GitMaterialError> {
        {
            let slots = self.slots.lock().map_err(|_| resource_lock_failed())?;
            if let Some(slot) = slots.get(path) {
                return Ok(slot.clone());
            }
        }
        let canonical = path.canonicalize().map_err(cleanup_read_failure)?;
        let mut slots = self.slots.lock().map_err(|_| resource_lock_failed())?;
        let slot = slots.entry(canonical).or_default().clone();
        slots.insert(path.to_path_buf(), slot.clone());
        Ok(slot)
    }

    fn remember_execution(
        &self,
        expected: PathBuf,
        workspace: &VerifiedWorkspace,
    ) -> Result<(), GitMaterialError> {
        let slot = {
            let mut slots = self.slots.lock().map_err(|_| resource_lock_failed())?;
            let slot = slots.entry(workspace.path.clone()).or_default().clone();
            slots.insert(expected, slot.clone());
            slot
        };
        *slot.lock().map_err(|_| resource_lock_failed())? = ResourceValue::verified(workspace);
        Ok(())
    }

    pub(super) fn invalidate(&self, path: &Path) -> Result<(), GitMaterialError> {
        let slot = self
            .slots
            .lock()
            .map_err(|_| resource_lock_failed())?
            .get(path)
            .cloned();
        if let Some(slot) = slot {
            *slot.lock().map_err(|_| resource_lock_failed())? = ResourceValue::default();
        }
        Ok(())
    }
}

fn resource_lock_failed() -> GitMaterialError {
    GitMaterialError::ReadFailed("workspace resource owner lock poisoned".into())
}

impl GitSession {
    pub(crate) fn execution_workspace_directory(
        &self,
        source: &Path,
        workspace_id: &str,
    ) -> Result<PathBuf, GitMaterialError> {
        (|| {
            let path = workspace_path(source, workspace_id)?;
            let slot = self.git.provider_resources.slot(&path)?;
            let mut value = slot.lock().map_err(|_| resource_lock_failed())?;
            if let Some(directory) = &value.execution_directory {
                return Ok(directory.clone());
            }
            let verified =
                self.verify_workspace_for(source, workspace_id, WorkspaceUse::Working)?;
            *value = ResourceValue::verified(&verified);
            Ok(verified.path)
        })()
        .map_err(GitMaterialError::classified)
    }

    pub(crate) fn remember_execution_workspace(
        &self,
        source: &Path,
        workspace: &VerifiedWorkspace,
    ) -> Result<(), GitMaterialError> {
        let expected = workspace_path(source, &workspace.id)?;
        self.git
            .provider_resources
            .remember_execution(expected, workspace)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn provider_workspace_resources(
        &self,
        path: &Path,
    ) -> Result<Option<GitWorkspaceResources>, GitMaterialError> {
        (|| {
            let slot = self.git.provider_resources.slot(path)?;
            let mut value = slot.lock().map_err(|_| resource_lock_failed())?;
            if let Some(resources) = value.resources.as_ref() {
                return Ok(resources.clone());
            }
            let resources = self.workspace_resources_inner(path)?;
            value.resources = Some(resources.clone());
            Ok(resources)
        })()
        .map_err(GitMaterialError::classified)
    }

    pub(crate) fn workspace_resources(
        &self,
        path: &Path,
    ) -> Result<Option<GitWorkspaceResources>, GitMaterialError> {
        self.workspace_resources_inner(path)
            .map_err(GitMaterialError::classified)
    }

    fn workspace_resources_inner(
        &self,
        path: &Path,
    ) -> Result<Option<GitWorkspaceResources>, GitMaterialError> {
        let operation = self.read();
        Ok(
            query::locate_checkout(&worktree::Runner(&operation), path)?.map(|p| {
                GitWorkspaceResources {
                    workspace: p.workspace,
                    common_dir: p.common_dir,
                    git_dir: p.git_dir,
                    entry: p.entry,
                }
            }),
        )
    }
}

impl Operation {
    pub(super) fn resolve_ref(
        &self,
        source_path: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        Ok(query::resolve_object(
            &worktree::Runner(self),
            source_path,
            reference,
        )?)
    }

    pub(super) fn resolve_ref_or_unborn(
        &self,
        source_path: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        let observation = self.observe(source_path)?;
        if observation.is_unborn() && matches_unborn_ref(&observation, reference) {
            return Ok(UNBORN_HEAD.to_string());
        }
        self.resolve_ref(source_path, reference)
    }

    pub(super) fn verify_workspace(
        &self,
        source_path: &Path,
        workspace_id: &str,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        self.verify_workspace_for(source_path, workspace_id, WorkspaceUse::SettledMaterial)
    }

    pub(super) fn verify_workspace_for(
        &self,
        source_path: &Path,
        workspace_id: &str,
        usage: WorkspaceUse,
    ) -> Result<VerifiedWorkspace, GitMaterialError> {
        let expected_path = workspace_path(source_path, workspace_id)?;
        if !expected_path.is_dir() {
            return Err(GitMaterialError::SourceMissing(expected_path));
        }
        for boundary in workspace_boundaries(source_path, workspace_id)?
            .into_iter()
            .chain(std::iter::once(expected_path.clone()))
        {
            if fs::symlink_metadata(&boundary)
                .map(|metadata| metadata.file_type().is_symlink())
                .unwrap_or(false)
            {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                    "{} is a symbolic-link boundary",
                    boundary.display()
                )));
            }
        }
        let canonical_source = source_path.canonicalize().map_err(|error| {
            GitMaterialError::ReadFailed(error.to_string())
                .with_cause(sdable_core::error::ErrorInput::source(error))
        })?;
        let canonical_path = expected_path.canonicalize().map_err(|error| {
            GitMaterialError::ReadFailed(error.to_string())
                .with_cause(sdable_core::error::ErrorInput::source(error))
        })?;
        let canonical_root = expected_path
            .parent()
            .ok_or_else(|| GitMaterialError::ManagedPathOutsideRoot(expected_path.clone()))?
            .canonicalize()
            .map_err(|error| {
                GitMaterialError::ReadFailed(error.to_string())
                    .with_cause(sdable_core::error::ErrorInput::source(error))
            })?;
        if canonical_path.parent() != Some(canonical_root.as_path()) {
            return Err(GitMaterialError::ManagedPathOutsideRoot(canonical_path));
        }

        let top_level = self.repository_path(&canonical_path, Directory::Root)?;
        if top_level != canonical_path {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "Git top-level {} does not equal {}",
                top_level.display(),
                canonical_path.display()
            )));
        }
        let git_dir = self.repository_path(&canonical_path, Directory::Admin)?;
        let canonical_common = self.repository_path(&canonical_path, Directory::Common)?;
        let canonical_source_common = self.repository_path(&canonical_source, Directory::Common)?;
        if canonical_common != canonical_source_common {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "worktree belongs to a different Git common directory".to_string(),
            ));
        }
        worktree_git::Target::require_initialized_in::<GitMaterialError>(
            "sdable",
            &canonical_common,
            &canonical_path,
        )?;
        let registration = self
            .registered_worktree_entry(&canonical_source, &canonical_path)?
            .ok_or_else(|| {
                GitMaterialError::WorkspaceIdentityMismatch(
                    "path is not registered by git worktree list".to_string(),
                )
            })?;
        let operation = operation::observe_operation_at(&git_dir)?;
        let branch = self.owned_workspace_branch(&canonical_path, workspace_id, &operation)?;
        if usage == WorkspaceUse::SettledMaterial && operation != GitWorktreeOperation::None {
            return Err(GitMaterialError::WorkspaceOperationInProgress(operation));
        }
        let head = if usage == WorkspaceUse::DefinitionProjection {
            registration.head
        } else {
            self.observe(&canonical_path)?.head
        };
        Ok(VerifiedWorkspace {
            id: workspace_id.to_string(),
            path: canonical_path,
            branch,
            head,
            git_dir,
            common_dir: canonical_common,
        })
    }

    pub(super) fn repository_path(
        &self,
        path: &Path,
        which: Directory,
    ) -> Result<PathBuf, GitMaterialError> {
        Ok(query::directory(&worktree::Runner(self), path, which)?)
    }

    #[cfg(test)]
    pub(super) fn required_git_path(
        &self,
        path: &Path,
        args: &[&str],
    ) -> Result<PathBuf, GitMaterialError> {
        match args {
            ["rev-parse", "--git-dir" | "--absolute-git-dir"] => {
                self.repository_path(path, Directory::Admin)
            }
            _ => Err(GitMaterialError::ReadFailed(
                "unsupported Git directory query".into(),
            )),
        }
    }

    pub(super) fn symbolic_branch(
        &self,
        path: &Path,
        short: bool,
    ) -> Result<Option<String>, GitMaterialError> {
        Ok(query::symbolic_head(
            short,
            |args| self.git_output(path, args),
            |out| command_failure(&out),
        )?)
    }

    fn registered_worktree_entry(
        &self,
        source: &Path,
        expected: &Path,
    ) -> Result<Option<worktree_git::WorktreeRegistration>, GitMaterialError> {
        Ok(query::registered(
            &worktree::Runner(self),
            source,
            expected,
        )?)
    }
}

#[cfg(test)]
mod tests;
