use super::*;
use sdable_core::git_material::{DirectoryIdentity, OwnedWorkspaceCleanup};

fn entry(path: &Path) -> Result<Option<fs::Metadata>, GitMaterialError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(cleanup_read_failure(error)),
    }
}

struct CleanupObservation {
    source: PathBuf,
    path: PathBuf,
    common: PathBuf,
    branch_ref: String,
    private: Option<worktree::WorktreeRegistrationIdentity>,
    metadata: Option<fs::Metadata>,
}

impl CleanupObservation {
    fn identities(
        &self,
    ) -> Result<(Option<DirectoryIdentity>, Option<DirectoryIdentity>), GitMaterialError> {
        fn directory_identity(
            metadata: &fs::Metadata,
        ) -> Result<DirectoryIdentity, GitMaterialError> {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                Ok(DirectoryIdentity {
                    device: metadata.dev(),
                    inode: metadata.ino(),
                })
            }
            #[cfg(not(unix))]
            {
                let _ = metadata;
                Err(GitMaterialError::ReadFailed(
                    "Workspace directory identity is unsupported".into(),
                ))
            }
        }
        let workspace = self.metadata.as_ref().map(directory_identity).transpose()?;
        let registration = self
            .private
            .as_ref()
            .map(|private| {
                let metadata =
                    fs::symlink_metadata(&private.git_dir).map_err(cleanup_read_failure)?;
                if !metadata.is_dir() || metadata.file_type().is_symlink() {
                    return Err(GitMaterialError::WorktreeCollision(private.git_dir.clone()));
                }
                directory_identity(&metadata)
            })
            .transpose()?;
        Ok((workspace, registration))
    }
}

#[derive(Clone, Copy)]
enum CleanupBasis<'a> {
    Exact(&'a str),
    Owned(Option<&'a OwnedWorkspaceCleanup>),
}

impl CleanupBasis<'_> {
    fn registration(
        self,
        operation: &Operation,
        source: &Path,
        common: &Path,
        path: &Path,
        branch: &str,
    ) -> Result<Option<worktree::WorktreeRegistrationIdentity>, GitMaterialError> {
        match self {
            Self::Exact(_) => {
                worktree::inspect_workspace_registration(operation, source, common, path, branch)
            }
            Self::Owned(_) => {
                worktree::inspect_owned_registration(operation, source, common, path, branch)
            }
        }
    }

    fn branch_head(
        self,
        operation: &Operation,
        source: &Path,
        reference: &str,
    ) -> Result<Option<String>, GitMaterialError> {
        match self {
            Self::Exact(commit) => operation.verify_cleanup_branch(source, reference, commit),
            Self::Owned(_) => operation.branch_head(source, reference),
        }
    }
}

impl Operation {
    pub(super) fn verify_workspace_cleanup_eligible(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.verify_workspace_basis(source, basis)?;
        self.observe_workspace_cleanup(
            source,
            &basis.workspace_id,
            CleanupBasis::Exact(&basis.commit),
        )?;
        Ok(())
    }

    fn observe_workspace_cleanup(
        &self,
        source: &Path,
        id: &str,
        basis: CleanupBasis<'_>,
    ) -> Result<CleanupObservation, GitMaterialError> {
        if let CleanupBasis::Exact(commit) = basis
            && commit != UNBORN_HEAD
            && !valid_oid(commit)
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace cleanup requires its original complete commit identity".into(),
            ));
        }
        let (source, path, common) = worktree::validated_paths(self, source, id)?;
        let branch = workspace_branch(id)?;
        let branch_ref = format!("refs/heads/{branch}");
        let private = basis.registration(self, &source, &common, &path, &branch)?;
        if let CleanupBasis::Exact(commit) = basis {
            self.verify_cleanup_registration(&source, &path, &branch_ref, commit)?;
            self.verify_cleanup_branch(&source, &branch_ref, commit)?;
        }
        let metadata = entry(&path)?;
        if let Some(metadata) = &metadata {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(GitMaterialError::ManagedPathOutsideRoot(path));
            }
            if private.is_none() {
                if matches!(basis, CleanupBasis::Owned(_))
                    || fs::read_dir(&path)
                        .map_err(cleanup_read_failure)?
                        .next()
                        .transpose()
                        .map_err(cleanup_read_failure)?
                        .is_some()
                {
                    return Err(GitMaterialError::WorktreeCollision(path));
                }
            } else if let CleanupBasis::Exact(commit) = basis {
                let verified =
                    self.verify_workspace_for(&source, id, WorkspaceUse::SettledMaterial)?;
                if verified.head.as_deref().unwrap_or(UNBORN_HEAD) != commit
                    || Some(
                        verified
                            .git_dir
                            .canonicalize()
                            .map_err(cleanup_read_failure)?,
                    ) != private.as_ref().map(|identity| identity.git_dir.clone())
                {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(
                        "workspace cleanup identity changed; retaining material".into(),
                    ));
                }
            } else {
                self.verify_workspace_backlink(
                    &path,
                    private.as_ref().expect("registration checked"),
                )?;
            }
        }
        let observed = CleanupObservation {
            source,
            path,
            common,
            branch_ref,
            private,
            metadata,
        };
        if let CleanupBasis::Owned(Some(original)) = basis {
            let (workspace, registration) = observed.identities()?;
            if observed.common != original.common_directory
                || workspace.is_some_and(|identity| Some(identity) != original.workspace)
                || registration.is_some_and(|identity| Some(identity) != original.registration)
            {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "workspace resource identity differs from its original cleanup receipt".into(),
                ));
            }
        }
        Ok(observed)
    }
    pub(super) fn verify_temporary_workspace_removed(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        self.verify_workspace_basis(source, basis)?;
        let (source, path, common) = worktree::validated_paths(self, source, &basis.workspace_id)?;
        let branch = workspace_branch(&basis.workspace_id)?;
        if entry(&path)?.is_some()
            || worktree::inspect_workspace_registration(self, &source, &common, &path, &branch)?
                .is_some()
            || self
                .branch_head(&source, &format!("refs/heads/{branch}"))?
                .is_some()
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Original workspace cleanup is not complete".into(),
            ));
        }
        Ok(())
    }
    pub(super) fn git_common_directory(
        &self,
        source: &Path,
    ) -> Result<std::path::PathBuf, GitMaterialError> {
        self.required_git_path(source, &["rev-parse", "--git-common-dir"])?
            .canonicalize()
            .map_err(cleanup_read_failure)
    }

    pub(super) fn verify_workspace_basis(
        &self,
        source: &Path,
        basis: &sdable_core::git_material::WorkspaceCleanupBasis,
    ) -> Result<(), GitMaterialError> {
        basis
            .validate()
            .map_err(GitMaterialError::WorkspaceIdentityMismatch)?;
        if self.git_common_directory(source)? != basis.common_directory {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace repository differs from its original owner".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn remove_temporary_workspace(
        &self,
        source: &Path,
        id: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        self.remove_workspace(source, id, CleanupBasis::Exact(commit))
    }

    pub(super) fn owned_cleanup_basis(
        &self,
        source: &Path,
        id: &str,
    ) -> Result<OwnedWorkspaceCleanup, GitMaterialError> {
        let observed = self.observe_workspace_cleanup(source, id, CleanupBasis::Owned(None))?;
        let (workspace, registration) = observed.identities()?;
        let branch_head = match observed.private {
            Some(_) => {
                if !self.owns_cleanup_branch(&observed, id)? {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(
                        "original workspace registration ownership is unconfirmed".into(),
                    ));
                }
                self.branch_head(&observed.source, &observed.branch_ref)?
            }
            None => None,
        };
        Ok(OwnedWorkspaceCleanup {
            workspace_id: id.to_owned(),
            common_directory: observed.common,
            workspace,
            registration,
            branch_head,
            remaining_failure: None,
        })
    }

    fn owns_cleanup_branch(
        &self,
        observed: &CleanupObservation,
        id: &str,
    ) -> Result<bool, GitMaterialError> {
        if self
            .registration(&observed.source, &observed.path)?
            .is_some_and(|(reference, _)| reference == observed.branch_ref)
        {
            return Ok(true);
        }
        let Some(private) = &observed.private else {
            return Ok(false);
        };
        let Ok(operation @ GitWorktreeOperation::Rebase { .. }) =
            operation::observe_operation_at(&private.git_dir)
        else {
            return Ok(false);
        };
        Ok(self
            .owned_workspace_branch(&observed.path, id, &operation)
            .is_ok())
    }

    pub(super) fn remove_owned_workspace(
        &self,
        source: &Path,
        basis: &OwnedWorkspaceCleanup,
    ) -> Result<(), GitMaterialError> {
        self.remove_workspace(
            source,
            &basis.workspace_id,
            CleanupBasis::Owned(Some(basis)),
        )
    }

    fn verify_workspace_backlink(
        &self,
        path: &Path,
        private: &worktree::WorktreeRegistrationIdentity,
    ) -> Result<(), GitMaterialError> {
        let pointer = worktree::read_state(&path.join(".git"))?;
        let destination = pointer
            .trim_end_matches(['\r', '\n'])
            .strip_prefix("gitdir: ")
            .map(|pointer| path.join(pointer))
            .ok_or_else(|| GitMaterialError::WorktreeCollision(path.to_owned()))?;
        if destination.canonicalize().map_err(cleanup_read_failure)? != private.git_dir {
            return Err(GitMaterialError::WorktreeCollision(path.to_owned()));
        }
        Ok(())
    }

    fn remove_workspace(
        &self,
        source: &Path,
        id: &str,
        basis: CleanupBasis<'_>,
    ) -> Result<(), GitMaterialError> {
        let CleanupObservation {
            source,
            path,
            common,
            branch_ref,
            private,
            metadata,
        } = self.observe_workspace_cleanup(source, id, basis)?;
        let owned_head = match basis {
            CleanupBasis::Owned(Some(original)) => original.branch_head.clone(),
            _ => None,
        };
        self.provider_resources.invalidate(&path)?;
        let branch = workspace_branch(id)?;
        if let Some(metadata) = metadata {
            if private.is_none() {
                fs::remove_dir(&path).map_err(cleanup_read_failure)?;
            } else {
                self.remove_workspace_contents(&path, &metadata)?;
                if let Some(progress) = &self.cleanup_progress {
                    progress
                        .stage(CleanupStage::GitFinalization)
                        .map_err(execution::owner_failure)?;
                }
                let after = self.observe_workspace_cleanup(&source, id, basis)?;
                if after.private != private {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(
                        "workspace registration changed after file deletion".into(),
                    ));
                }
                for child in fs::read_dir(&path).map_err(cleanup_read_failure)? {
                    let child = child.map_err(cleanup_read_failure)?;
                    if child.file_name() != ".git" {
                        return Err(GitMaterialError::WorkspaceIdentityMismatch(
                            "workspace gained content before Git finalization".into(),
                        ));
                    }
                }
            }
        }
        if let Some(progress) = &self.cleanup_progress {
            progress
                .stage(CleanupStage::GitFinalization)
                .map_err(execution::owner_failure)?;
        }
        if private.is_some() {
            self.run_git(
                &source,
                &[
                    "worktree",
                    "remove",
                    "--force",
                    path.to_string_lossy().as_ref(),
                ],
            )?;
        }
        if basis
            .registration(self, &source, &common, &path, &branch)?
            .is_some()
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace registration remains after removal; retry its original owner".into(),
            ));
        }
        let branch_head = match basis {
            CleanupBasis::Exact(_) => basis.branch_head(self, &source, &branch_ref)?,
            CleanupBasis::Owned(_) => {
                let current = self.branch_head(&source, &branch_ref)?;
                if current.is_some() && current != owned_head {
                    return Err(GitMaterialError::WorkspaceIdentityMismatch(
                        "remaining workspace ref ownership is unconfirmed; retaining the ref"
                            .into(),
                    ));
                }
                current
            }
        };
        if let Some(commit) = branch_head {
            self.run_git(
                &source,
                &["update-ref", "--no-deref", "-d", &branch_ref, &commit],
            )?;
        }
        if let Some(progress) = &self.cleanup_progress {
            progress
                .stage(CleanupStage::Verification)
                .map_err(execution::owner_failure)?;
        }
        if entry(&path)?.is_some()
            || basis
                .registration(self, &source, &common, &path, &branch)?
                .is_some()
            || self.branch_head(&source, &branch_ref)?.is_some()
        {
            return Err(GitMaterialError::ReadFailed(
                "workspace cleanup is incomplete; retry the same owner and commit".into(),
            ));
        }
        if let Some(progress) = &self.cleanup_progress {
            progress
                .stage(CleanupStage::Complete)
                .map_err(execution::owner_failure)?;
        }
        Ok(())
    }

    fn remove_workspace_contents(
        &self,
        path: &Path,
        metadata: &fs::Metadata,
    ) -> Result<(), GitMaterialError> {
        use sdable_core::command_execution::CommandObserver;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let progress = self.cleanup_progress.clone().ok_or_else(|| {
                GitMaterialError::ReadFailed("cleanup requires an observed execution owner".into())
            })?;
            progress
                .stage(CleanupStage::Deleting)
                .map_err(execution::owner_failure)?;
            progress.check().map_err(execution::owner_failure)?;
            (self.check)().map_err(execution::owner_failure)?;
            let timeout = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or(GitMaterialError::TimedOut("cleanup"))?;
            let mut command = Command::new(std::env::current_exe().map_err(cleanup_read_failure)?);
            #[cfg(test)]
            if std::env::var_os("SDABLE_CLEANUP_WORKER_BIN").is_none() {
                command
                    .args([
                        "--exact",
                        "git::cleanup_worker::tests::worker_subprocess",
                        "--nocapture",
                        "--quiet",
                    ])
                    .env("SDABLE_TEST_CLEANUP_CHILD", "1")
                    .env("SDABLE_TEST_CLEANUP_PATH", path)
                    .env("SDABLE_TEST_CLEANUP_DEV", metadata.dev().to_string())
                    .env("SDABLE_TEST_CLEANUP_INO", metadata.ino().to_string());
            } else {
                command
                    .arg("--sdable-cleanup-worker")
                    .arg(path)
                    .arg(metadata.dev().to_string())
                    .arg(metadata.ino().to_string());
            }
            #[cfg(not(test))]
            command
                .arg("--sdable-cleanup-worker")
                .arg(path)
                .arg(metadata.dev().to_string())
                .arg(metadata.ino().to_string());
            let output = self
                .executor
                .output_observed(
                    command,
                    None,
                    timeout,
                    Box::new((self.permit.clone(), self.workspace_write.clone())),
                    progress.clone(),
                )
                .map_err(|error| execution::owner_failure(progress.stop(error)))?;
            if !output.status.success() {
                return Err(GitMaterialError::CommandFailed(format!(
                    "workspace cleanup worker failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                )));
            }
            (self.check)().map_err(execution::owner_failure)?;
            progress
                .finish_deletion()
                .map_err(execution::owner_failure)?;
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = (path, metadata);
            Err(GitMaterialError::ReadFailed(
                "observed workspace cleanup is unavailable on this platform".into(),
            ))
        }
    }

    fn verify_cleanup_registration(
        &self,
        source: &Path,
        path: &Path,
        branch_ref: &str,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        if let Some((branch, head)) = self.registration(source, path)? {
            if branch != branch_ref || head.as_deref().unwrap_or(UNBORN_HEAD) != commit {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "workspace registration differs from the original cleanup basis".into(),
                ));
            }
        }
        Ok(())
    }

    fn verify_cleanup_branch(
        &self,
        source: &Path,
        reference: &str,
        commit: &str,
    ) -> Result<Option<String>, GitMaterialError> {
        let head = self.branch_head(source, reference)?;
        if head.as_deref().is_some_and(|actual| actual != commit) {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "workspace branch changed; retaining the new branch value".into(),
            ));
        }
        Ok(head)
    }

    pub(super) fn registration(
        &self,
        source: &Path,
        path: &Path,
    ) -> Result<Option<(String, Option<String>)>, GitMaterialError> {
        let mut found = None;
        for entry in self.worktree_registrations(source)? {
            if resolve_cleanup_path(&entry.path)? != path {
                continue;
            }
            if found.is_some() {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "multiple Git registrations claim the cleanup path".into(),
                ));
            }
            found = Some((entry.branch.unwrap_or_default(), entry.head));
        }
        Ok(found)
    }
}

#[cfg(test)]
#[path = "temporary_cleanup/tests.rs"]
mod tests;
