use super::{RegistryState, acceptance_closing, acceptance_execution, acceptance_recovery};
use crate::git::{GitSession, UNBORN_HEAD, VerifiedWorkspace};
use sdable_core::acceptance::{
    AcceptProgress, AcceptStep, AcceptStepState, IsolatedArchiveReceipt,
};
use sdable_core::authority::{ChangeRecord, WriterLease};
use sdable_core::error::ErrorInput;
use sdable_core::git_material::WorkspaceCleanupBasis;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(super) struct ArchiveWorkspace {
    id: String,
    receipt: IsolatedArchiveReceipt,
}

impl ArchiveWorkspace {
    pub(super) fn new(change: &ChangeRecord, command: &str, original: &VerifiedWorkspace) -> Self {
        Self::for_command(
            change,
            command,
            WorkspaceCleanupBasis {
                workspace_id: original.id.clone(),
                common_directory: original.common_dir.clone(),
                commit: original.head.clone().unwrap_or_else(|| UNBORN_HEAD.into()),
            },
        )
    }

    fn for_command(change: &ChangeRecord, command: &str, original: WorkspaceCleanupBasis) -> Self {
        let identity = format!(
            "{}\0{}\0{command}",
            change.project_id.as_str(),
            change.id.as_str()
        );
        let id = format!("accept-archive-{:x}", Sha256::digest(identity));
        Self {
            id,
            receipt: IsolatedArchiveReceipt {
                command: command.into(),
                original,
            },
        }
    }

    pub(super) fn description(&self) -> Result<String, ErrorInput> {
        self.receipt.description().map_err(ErrorInput::from)
    }

    pub(super) fn read(
        state: &RegistryState,
        change: &ChangeRecord,
        progress: &AcceptProgress,
    ) -> Result<Option<Self>, ErrorInput> {
        let Some(id) = progress
            .step(AcceptStep::ArchiveOpenSpec)
            .and_then(|step| step.receipt_id.as_ref())
        else {
            return Ok(None);
        };
        let receipt =
            acceptance_execution::read_authority(&state.change, &change.project_id, |authority| {
                authority
                    .effect_receipt(id)?
                    .ok_or_else(|| "Archive receipt is unavailable".into())
            })?;
        let Some(basis) = IsolatedArchiveReceipt::from_description(&receipt.description)? else {
            return Ok(None);
        };
        basis.original.validate().map_err(ErrorInput::message)?;
        if receipt.project_id != change.project_id
            || receipt.lease.project_id != change.project_id
            || receipt.change_id.as_ref() != Some(&change.id)
            || basis.command != progress.command_id
            || change.workspace.id.as_ref().map(|id| id.as_str())
                != Some(basis.original.workspace_id.as_str())
        {
            return Err("Isolated archive receipt belongs to another Workspace".into());
        }
        Ok(Some(Self::for_command(
            change,
            &progress.command_id,
            basis.original,
        )))
    }

    pub(super) fn path(&self, source: &Path) -> Result<PathBuf, ErrorInput> {
        crate::git::workspace_path(source, &self.id).map_err(ErrorInput::source)
    }

    pub(super) fn branch(&self) -> Result<String, ErrorInput> {
        crate::git::workspace_branch(&self.id).map_err(ErrorInput::source)
    }

    pub(super) fn verify_original(
        &self,
        state: &RegistryState,
        git: &GitSession,
        change: &ChangeRecord,
        progress: &AcceptProgress,
    ) -> Result<(), ErrorInput> {
        let basis = acceptance_execution::basis_for_change_with_git(state, git, change)?;
        acceptance_recovery::verify_current_input(&state.change, change, progress, &basis)
    }

    pub(super) fn execute(
        &self,
        runtime: &ArchiveRuntime<'_>,
        lease: &WriterLease,
    ) -> Result<(), super::acceptance_effects::AcceptFailure> {
        let c = runtime;
        let progress = acceptance_closing::read(c.state, &c.change.project_id, &c.change.id)?;
        self.verify_original(c.state, c.git, c.change, &progress)?;
        let replay = progress
            .step(AcceptStep::ArchiveOpenSpec)
            .is_some_and(|step| step.state == AcceptStepState::Active);
        super::acceptance_effects::execute_isolated_archive(c.state, lease, &c.change.id, || {
            c.git
                .verify_workspace_cleanup_eligible(c.source, &self.receipt.original)
                .map_err(ErrorInput::source)?;
            if replay {
                let previous = c
                    .git
                    .owned_cleanup_basis(c.source, &self.id)
                    .map_err(ErrorInput::source)?;
                c.git
                    .remove_owned_workspace(c.source, &previous)
                    .map_err(ErrorInput::source)?;
            }
            let temporary =
                tempfile::tempdir_in(&c.state.management_root).map_err(ErrorInput::source)?;
            let index = temporary.path().join("index");
            let fingerprint = c
                .git
                .material_fingerprint(c.candidate)
                .map_err(ErrorInput::source)?;
            let snapshot = c
                .git
                .snapshot_accept_material(c.candidate, &fingerprint, &index)
                .map_err(ErrorInput::source)?;
            let worktree = c
                .git
                .allocate_ephemeral_worktree_with_basis(
                    c.source,
                    &self.archive_basis(&snapshot),
                    None,
                )
                .map_err(ErrorInput::source)?;
            let name = c
                .change
                .open_spec_change_name
                .as_deref()
                .ok_or("Change has no OpenSpec identity")?;
            let node = super::selected_node_command(c.state)?;
            crate::commands::context_governance::archive_change(
                c.executor,
                &worktree.path,
                &c.state.resource_dir,
                node.as_deref(),
                name,
            )?;
            let archived_fingerprint = c
                .git
                .material_fingerprint(&worktree.path)
                .map_err(ErrorInput::source)?;
            let archived = c
                .git
                .snapshot_accept_material(&worktree.path, &archived_fingerprint, &index)
                .map_err(ErrorInput::source)?;
            c.git
                .seal_accept_material(
                    &worktree.path,
                    &snapshot,
                    &archived_fingerprint,
                    &archived,
                    &index,
                )
                .map_err(ErrorInput::source)?;
            self.verify_original(c.state, c.git, c.change, &progress)?;
            Ok(archived)
        })?;
        Ok(())
    }

    pub(super) fn verify_sealed(
        &self,
        state: &RegistryState,
        git: &GitSession,
        source: &Path,
        change: &ChangeRecord,
    ) -> Result<(), ErrorInput> {
        let progress = acceptance_closing::read(state, &change.project_id, &change.id)?;
        if progress
            .step(AcceptStep::CommitWorktree)
            .is_some_and(|step| step.receipt_id.is_some())
        {
            return Ok(());
        }
        let expected = progress
            .step(AcceptStep::ArchiveOpenSpec)
            .filter(|step| step.state == AcceptStepState::Completed)
            .and_then(|step| step.result.as_deref())
            .ok_or("Sealed archive result is missing")?;
        let current = git
            .observe_settled_checkout(&self.path(source)?)
            .map_err(ErrorInput::source)?;
        if current.dirty()
            || current.head.as_deref() != Some(expected)
            || current.branch.as_deref() != Some(self.branch()?.as_str())
        {
            return Err("The isolated archive differs from its settled receipt".into());
        }
        Ok(())
    }

    fn archive_basis(&self, commit: &str) -> WorkspaceCleanupBasis {
        WorkspaceCleanupBasis {
            workspace_id: self.id.clone(),
            common_directory: self.receipt.original.common_directory.clone(),
            commit: commit.into(),
        }
    }

    pub(super) fn cleanup_bases(&self, commit: &str) -> [WorkspaceCleanupBasis; 2] {
        [self.receipt.original.clone(), self.archive_basis(commit)]
    }
}

pub(super) struct ArchiveRuntime<'a> {
    pub state: &'a RegistryState,
    pub git: &'a GitSession,
    pub executor: &'a dyn sdable_core::command_execution::CommandExecutor,
    pub change: &'a ChangeRecord,
    pub source: &'a Path,
    pub candidate: &'a Path,
}

pub(super) fn cleanup_worktrees(
    git: &GitSession,
    owner: &mut crate::control_plane::managed_execution::ManagedExecution<'_>,
    state: &RegistryState,
    change: &ChangeRecord,
    source: &Path,
    bases: &[WorkspaceCleanupBasis],
) -> Result<String, ErrorInput> {
    let original = bases
        .first()
        .ok_or("Accept cleanup has no original Workspace")?;
    let path =
        crate::git::workspace_path(source, &original.workspace_id).map_err(ErrorInput::source)?;
    for (index, basis) in bases.iter().enumerate() {
        acceptance_closing::remove_worktree(
            git,
            owner,
            state,
            &change.project_id,
            &change.id,
            source,
            &basis.workspace_id,
            &basis.commit,
            Some(&basis.common_directory),
            if index == 0 {
                "removeChangeWorktree"
            } else {
                "removeArchiveWorktree"
            },
        )?;
    }
    Ok(path.to_string_lossy().into_owned())
}
