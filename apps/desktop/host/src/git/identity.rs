use super::*;
use std::{collections::BTreeMap, sync::Mutex};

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

    fn remember_execution(&self, expected: PathBuf, workspace: &VerifiedWorkspace) -> Result<(), GitMaterialError> {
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
        self.git.provider_resources.remember_execution(expected, workspace)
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
        let path = path.canonicalize().map_err(cleanup_read_failure)?;
        let mut has_entry = false;
        for ancestor in path.ancestors() {
            match fs::symlink_metadata(ancestor.join(".git")) {
                Ok(_) => {
                    has_entry = true;
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(cleanup_read_failure(error)),
            }
        }
        if !has_entry {
            if path.join("HEAD").exists() && path.join("objects").is_dir() {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "bare repository cannot be a project execution workspace".into(),
                ));
            }
            return Ok(None);
        }
        let operation = self.read();
        let workspace = operation
            .required_git_path(&path, &["rev-parse", "--show-toplevel"])?
            .canonicalize()
            .map_err(cleanup_read_failure)?;
        let common_dir = operation.git_common_directory(&workspace)?;
        let git_dir = operation
            .required_git_path(&workspace, &["rev-parse", "--absolute-git-dir"])?
            .canonicalize()
            .map_err(cleanup_read_failure)?;
        if !operation.registered_worktree(&workspace, &workspace)? {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "execution path is not a registered Git worktree".into(),
            ));
        }
        let entry = workspace.join(".git");
        fs::symlink_metadata(&entry).map_err(cleanup_read_failure)?;
        Ok(Some(GitWorkspaceResources {
            workspace,
            common_dir,
            git_dir,
            entry,
        }))
    }
}

impl Operation {
    pub(super) fn resolve_ref(
        &self,
        source_path: &Path,
        reference: &str,
    ) -> Result<String, GitMaterialError> {
        if reference.trim().is_empty() {
            return Err(GitMaterialError::ReadFailed(
                "destination ref cannot be empty".to_string(),
            ));
        }
        let output = self.run_git(source_path, &["rev-parse", "--verify", reference])?;
        let value = git_text(&output.stdout)?.trim();
        if !valid_oid(value) {
            return Err(GitMaterialError::ReadFailed(
                "destination ref did not resolve to an object identity".into(),
            ));
        }
        Ok(value.to_owned())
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

        let top_level =
            self.required_git_path(&canonical_path, &["rev-parse", "--show-toplevel"])?;
        if top_level.canonicalize().map_err(cleanup_read_failure)? != canonical_path {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(format!(
                "Git top-level {} does not equal {}",
                top_level.display(),
                canonical_path.display()
            )));
        }
        let git_dir =
            self.required_git_path(&canonical_path, &["rev-parse", "--absolute-git-dir"])?;
        let common_dir =
            self.required_git_path(&canonical_path, &["rev-parse", "--git-common-dir"])?;
        let source_common =
            self.required_git_path(&canonical_source, &["rev-parse", "--git-common-dir"])?;
        let canonical_common = common_dir.canonicalize().map_err(|error| {
            GitMaterialError::ReadFailed(error.to_string())
                .with_cause(sdable_core::error::ErrorInput::source(error))
        })?;
        let canonical_source_common = source_common.canonicalize().map_err(|error| {
            GitMaterialError::ReadFailed(error.to_string())
                .with_cause(sdable_core::error::ErrorInput::source(error))
        })?;
        if canonical_common != canonical_source_common {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "worktree belongs to a different Git common directory".to_string(),
            ));
        }
        worktree_git::Target::require_initialized::<GitMaterialError>(
            &canonical_common, &canonical_path,
        )?;
        let registration = self.registered_worktree_entry(&canonical_source, &canonical_path)?
            .ok_or_else(|| GitMaterialError::WorkspaceIdentityMismatch(
                "path is not registered by git worktree list".to_string(),
            ))?;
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

    pub(super) fn required_git_path(
        &self,
        source_path: &Path,
        args: &[&str],
    ) -> Result<PathBuf, GitMaterialError> {
        let output = self.run_git(source_path, args)?;
        let value = git_text(&output.stdout)?.trim();
        if value.is_empty() {
            return Err(GitMaterialError::ReadFailed(
                "Git returned an empty path".to_string(),
            ));
        }
        let path = PathBuf::from(value);
        Ok(if path.is_absolute() {
            path
        } else {
            source_path.join(path)
        })
    }

    pub(super) fn symbolic_branch(
        &self,
        path: &Path,
        short: bool,
    ) -> Result<Option<String>, GitMaterialError> {
        let mut args = vec!["symbolic-ref", "--quiet"];
        if short {
            args.push("--short");
        }
        args.push("HEAD");
        let output = self.git_output(path, &args)?;
        match output.status.code() {
            Some(0) => {
                let branch = git_text(&output.stdout)?.trim();
                if branch.is_empty()
                    || branch
                        .bytes()
                        .any(|byte| byte.is_ascii_whitespace() || byte == 0)
                {
                    return Err(GitMaterialError::ReadFailed(
                        "Git returned an empty symbolic HEAD".into(),
                    ));
                }
                Ok(Some(branch.to_owned()))
            }
            Some(1) => Ok(None),
            _ => Err(command_failure(&output)),
        }
    }

    pub(super) fn registered_worktree(
        &self,
        source: &Path,
        expected: &Path,
    ) -> Result<bool, GitMaterialError> {
        Ok(self.registered_worktree_entry(source, expected)?.is_some())
    }

    fn registered_worktree_entry(
        &self,
        source: &Path,
        expected: &Path,
    ) -> Result<Option<super::observation::WorktreeRegistration>, GitMaterialError> {
        let mut registrations = self.worktree_registrations(source)?;
        if let Some(position) = registrations.iter().position(|entry| entry.path == expected) {
            return Ok(Some(registrations.swap_remove(position)));
        }
        for entry in registrations {
            match entry.path.canonicalize() {
                Ok(path) if path == expected => return Ok(Some(entry)),
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(cleanup_read_failure(error)),
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
