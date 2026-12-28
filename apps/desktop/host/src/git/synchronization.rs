use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SynchronizationBasis {
    pub workspace: PathBuf,
    pub common_directory: PathBuf,
    pub git_directory: PathBuf,
    pub branch: String,
    pub target: String,
    pub material_reference: String,
    pub head: Option<String>,
}
#[derive(Debug, Clone)]
pub(crate) enum ManagedWorktreeSynchronization {
    Current,
    Synchronized,
    Precondition(GitPreconditionResult),
}
impl GitSession {
    pub(crate) fn synchronization_basis(
        &self,
        workspace: &VerifiedWorkspace,
        target: &str,
    ) -> Result<SynchronizationBasis, GitMaterialError> {
        let basis = SynchronizationBasis {
            workspace: workspace.path.clone(),
            common_directory: workspace.common_dir.clone(),
            git_directory: workspace.git_dir.clone(),
            branch: workspace.branch.clone(),
            target: target.into(),
            material_reference: String::new(),
            head: workspace.head.clone(),
        };
        let material = self.observe_synchronization(&basis)?;
        if material.head != workspace.head {
            return Err(exact_material::changed());
        }
        Ok(SynchronizationBasis {
            material_reference: material.reference,
            ..basis
        })
    }

    pub(crate) fn observe_synchronization(
        &self,
        basis: &SynchronizationBasis,
    ) -> Result<MaterialRead, GitMaterialError> {
        let resources = self.workspace_resources(&basis.workspace)?.ok_or_else(|| {
            GitMaterialError::WorkspaceIdentityMismatch(
                "Original synchronization repository is unavailable".into(),
            )
        })?;
        if resources.workspace != basis.workspace
            || resources.common_dir != basis.common_directory
            || resources.git_dir != basis.git_directory
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Original synchronization repository identity changed".into(),
            ));
        }
        let material = self.read_material(&basis.workspace)?;
        match &material.operation {
            GitWorktreeOperation::Rebase {
                branch,
                original_head,
                onto,
            } if (branch == &basis.branch || branch == &format!("refs/heads/{}", basis.branch))
                && Some(original_head) == basis.head.as_ref()
                && onto == &basis.target => {}
            _ => require_sync_branch(&material, basis)?,
        }
        Ok(material)
    }

    #[cfg(test)]
    pub(crate) fn synchronize_managed_worktree(
        &self,
        workspace: &Path,
        target: &str,
    ) -> Result<ManagedWorktreeSynchronization, GitMaterialError> {
        let material = self.read_material(workspace)?;
        if material.operation != GitWorktreeOperation::None {
            return Ok(ManagedWorktreeSynchronization::Precondition(
                if material.conflicts.is_empty() {
                    GitPreconditionResult::in_progress(
                        workspace,
                        material.operation,
                        material.conflicts,
                    )
                } else {
                    GitPreconditionResult::conflict(workspace, material.conflicts)
                },
            ));
        }
        let resources = self
            .workspace_resources(workspace)?
            .ok_or_else(|| GitMaterialError::ReadFailed("Fixture workspace disappeared".into()))?;
        let verified = VerifiedWorkspace {
            id: "fixture".into(),
            path: resources.workspace,
            common_dir: resources.common_dir,
            git_dir: resources.git_dir,
            branch: material.branch.ok_or_else(|| {
                GitMaterialError::WorkspaceIdentityMismatch("Fixture branch is missing".into())
            })?,
            head: material.head,
        };
        let basis = self.synchronization_basis(&verified, target)?;
        self.with_operation("synchronize_workspace")
            .with_write(&basis.workspace, |operation| {
                operation.synchronize_workspace(&basis)
            })
    }
}
impl Operation {
    pub(crate) fn synchronize_workspace(
        &self,
        basis: &SynchronizationBasis,
    ) -> Result<ManagedWorktreeSynchronization, GitMaterialError> {
        match self.synchronize_workspace_once(basis) {
            Err(error) => {
                match GitPreconditionResult::from_direct_failure(&error, &basis.workspace) {
                    Some(precondition) => {
                        Ok(ManagedWorktreeSynchronization::Precondition(precondition))
                    }
                    None => Err(error),
                }
            }
            Ok(result) => Ok(result),
        }
    }

    fn synchronize_workspace_once(
        &self,
        basis: &SynchronizationBasis,
    ) -> Result<ManagedWorktreeSynchronization, GitMaterialError> {
        let resources =
            self.required_git_path(&basis.workspace, &["rev-parse", "--show-toplevel"])?;
        if resources != basis.workspace {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Original synchronization worktree identity changed".into(),
            ));
        }
        let before = self.read_material(&basis.workspace)?;
        if before.reference != basis.material_reference
            || self.git_common_directory(&basis.workspace)? != basis.common_directory
            || self.required_git_path(&basis.workspace, &["rev-parse", "--absolute-git-dir"])?
                != basis.git_directory
        {
            return Err(exact_material::changed());
        }
        require_sync_branch(&before, basis)?;
        if before.operation != GitWorktreeOperation::None {
            return Ok(ManagedWorktreeSynchronization::Precondition(
                if before.conflicts.is_empty() {
                    GitPreconditionResult::in_progress(
                        &basis.workspace,
                        before.operation,
                        before.conflicts,
                    )
                } else {
                    GitPreconditionResult::conflict(&basis.workspace, before.conflicts)
                },
            ));
        }
        require_sync_branch(&before, basis)?;
        if self.candidate_contains_destination(
            &basis.workspace,
            &basis.target,
            before.head.as_deref(),
        )? {
            return Ok(ManagedWorktreeSynchronization::Current);
        }
        let result = self.synchronize_bound(&before, basis);
        let after = self.read_material(&basis.workspace);
        match (result, after) {
            (Ok(()), Ok(after)) => {
                self.verify_synchronized_material(&after, basis, true)?;
                Ok(ManagedWorktreeSynchronization::Synchronized)
            }
            (Err(error), Ok(after))
                if matches!(error.root_failure(), GitMaterialError::ConflictSource(_))
                    && !after.conflicts.is_empty() =>
            {
                Ok(ManagedWorktreeSynchronization::Precondition(
                    GitPreconditionResult::conflict(&basis.workspace, after.conflicts),
                ))
            }
            (Err(primary), Err(handling)) => {
                Err(primary.with_handling_failure(ErrorInput::source(handling)))
            }
            (Err(error), _) | (_, Err(error)) => Err(error),
        }
    }

    pub(super) fn is_ancestor(
        &self,
        repository: &Path,
        ancestor: &str,
        descendant: &str,
    ) -> Result<bool, GitMaterialError> {
        if ancestor == UNBORN_HEAD || descendant == UNBORN_HEAD {
            return Ok(false);
        }
        let output = self.git_output(
            repository,
            &["merge-base", "--is-ancestor", ancestor, descendant],
        )?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(command_failure(&output)),
        }
    }

    pub(super) fn candidate_contains_destination(
        &self,
        repository: &Path,
        destination: &str,
        candidate: Option<&str>,
    ) -> Result<bool, GitMaterialError> {
        if destination == UNBORN_HEAD {
            return Ok(true);
        }
        match candidate {
            Some(candidate) => self.is_ancestor(repository, destination, candidate),
            None => Ok(false),
        }
    }

    pub(super) fn synchronize_bound(
        &self,
        before: &MaterialRead,
        plan: &SynchronizationBasis,
    ) -> Result<(), GitMaterialError> {
        if before.operation != GitWorktreeOperation::None {
            return Err(GitMaterialError::WorkspaceOperationInProgress(
                before.operation.clone(),
            ));
        }
        require_sync_branch(before, plan)?;
        let target = plan.target.as_str();
        if target == UNBORN_HEAD && before.head.is_none() {
            return Ok(());
        }
        let head = before.head.as_deref().ok_or_else(|| {
            GitMaterialError::ReadFailed(
                "An unborn workspace cannot be rebased onto a committed destination".into(),
            )
        })?;
        if self.is_ancestor(&plan.workspace, target, head)? {
            return Ok(());
        }
        let observation = self.observe(&plan.workspace)?;
        if observation.dirty() {
            return Err(GitMaterialError::DirtySource(observation));
        }
        self.verify_exact_commit(&plan.workspace, target)?;
        self.check_checkout_filters(&plan.workspace, target)?;
        self.check_extensions(&plan.workspace, &["rebase", target])?;
        self.check_extensions(&plan.workspace, &["update-ref", "HEAD"])?;
        if self.read_material(&plan.workspace)?.reference != before.reference {
            return Err(exact_material::changed());
        }
        let wait_until = (Instant::now() + Duration::from_secs(2)).min(self.deadline);
        loop {
            let execute = self
                .git_output(&plan.workspace, &["rebase", target])
                .and_then(|output| {
                    if output.status.success() {
                        return Ok(());
                    }
                    let primary = command_failure(&output);
                    if output.status.code() == Some(1) {
                        let paused = match self.read_material(&plan.workspace) {
                            Ok(paused) => paused,
                            Err(handling) => {
                                return Err(primary
                                    .classified()
                                    .with_handling_failure(ErrorInput::source(handling)));
                            }
                        };
                        if !paused.conflicts.is_empty()
                            && matches!(paused.operation, GitWorktreeOperation::Rebase { .. })
                        {
                            return Err(GitMaterialError::ConflictSource(paused.conflicts)
                                .with_cause(ErrorInput::source(primary)));
                        }
                    }
                    Err(primary)
                });
            match execute {
                Ok(_) => break,
                Err(primary) => {
                    if !matches!(primary.root_failure(), GitMaterialError::IndexLocked(_))
                        || Instant::now() >= wait_until
                    {
                        return Err(primary);
                    }
                    if let Err(handling) = self.recover_new_lock_pause(before, plan, target) {
                        return Err(primary.with_handling_failure(ErrorInput::source(handling)));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                    (self.check)().map_err(execution::owner_failure)?;
                    if self.read_material(&plan.workspace)?.reference != before.reference {
                        return Err(primary
                            .with_handling_failure(ErrorInput::source(exact_material::changed())));
                    }
                }
            }
        }
        let after = self.read_material(&plan.workspace)?;
        self.verify_synchronized_material(&after, plan, true)
    }

    pub(super) fn verify_synchronized_material(
        &self,
        after: &MaterialRead,
        plan: &SynchronizationBasis,
        require_clean: bool,
    ) -> Result<(), GitMaterialError> {
        require_sync_branch(after, plan)?;
        if require_clean && let Some(head) = &after.head {
            self.verify_lfs_checkout(&plan.workspace, head)?;
        }
        let target = plan.target.as_str();
        let contains_target = if target == UNBORN_HEAD {
            after.head.is_none()
        } else {
            self.candidate_contains_destination(&plan.workspace, target, after.head.as_deref())?
        };
        if after.operation != GitWorktreeOperation::None
            || (require_clean && !after.changed_paths.is_empty())
            || !contains_target
        {
            return Err(GitMaterialError::ReadFailed("Synchronization exited but target, operation and clean-material postconditions are not confirmed".into()));
        }
        Ok(())
    }

    fn recover_new_lock_pause(
        &self,
        before: &MaterialRead,
        plan: &SynchronizationBasis,
        target: &str,
    ) -> Result<(), GitMaterialError> {
        let current = self.read_material(&plan.workspace)?;
        if current.head != before.head
            || current.branch != before.branch
            || current.index != before.index
            || !current.changed_paths.is_empty()
            || !current.conflicts.is_empty()
        {
            return Err(exact_material::changed());
        }
        match &current.operation {
            GitWorktreeOperation::None => Ok(()),
            GitWorktreeOperation::Rebase {
                branch,
                original_head,
                onto,
            } if Some(original_head) == before.head.as_ref()
                && onto == target
                && before.branch.as_ref().is_some_and(|original| {
                    branch == original || branch == &format!("refs/heads/{original}")
                }) =>
            {
                if ["rebase-merge/autostash", "rebase-apply/autostash"]
                    .iter()
                    .any(|name| plan.git_directory.join(name).exists())
                {
                    return Err(GitMaterialError::ReadFailed("The newly paused rebase has an unowned autostash; preserve it for explicit recovery".into()));
                }
                // Only the newly paused step belongs to this retry. Never quit
                // a stop that another client has already changed or resolved.
                let now = self.read_material(&plan.workspace)?;
                if now.reference != current.reference
                    || now.operation_reference != current.operation_reference
                    || now.index != current.index
                    || now.operation != current.operation
                {
                    return Err(exact_material::changed());
                }
                self.run_git(&plan.workspace, &["rebase", "--quit"])?;
                if self.read_material(&plan.workspace)?.reference != before.reference {
                    return Err(exact_material::changed());
                }
                Ok(())
            }
            _ => Err(GitMaterialError::WorkspaceOperationInProgress(
                current.operation,
            )),
        }
    }
}

fn require_sync_branch(
    material: &MaterialRead,
    plan: &SynchronizationBasis,
) -> Result<(), GitMaterialError> {
    let branch = &plan.branch;
    operation::require_branch_binding(material.branch.as_deref(), &format!("refs/heads/{branch}"))
}
