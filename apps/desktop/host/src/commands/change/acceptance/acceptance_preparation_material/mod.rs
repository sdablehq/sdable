use super::acceptance_preparation::{PreparationCleanup, PreparedAccept, definition_digest};
use super::*;
use sdable_core::acceptance::{AcceptIntegrationBasis, AcceptPreparation};
use sdable_core::error::ErrorInput;

pub(super) struct PreparationMaterialContext<'a> {
    pub git: &'a crate::git::GitSession,
    pub executor: &'a dyn sdable_core::command_execution::CommandExecutor,
    pub source: &'a std::path::Path,
    pub workspace: &'a crate::git::VerifiedWorkspace,
    pub change: &'a sdable_core::authority::ChangeRecord,
    pub resource_dir: &'a std::path::Path,
    pub node: Option<&'a std::path::Path>,
    pub temporary_index: &'a std::path::Path,
    pub id: &'a str,
    pub basis: &'a str,
    pub final_commit_message: &'a str,
    pub parent: &'a str,
    pub destination_ref: &'a str,
    pub current_spec_paths: &'a [PathBuf],
}
pub(super) fn prepare_material(
    context: &PreparationMaterialContext<'_>,
    validate: impl FnOnce() -> Result<(), ErrorInput>,
    mut retain_cleanup: impl FnMut(Option<PreparationCleanup>) -> Result<(), ErrorInput>,
) -> Result<(AcceptPreparation, Option<PreparedAccept>), ErrorInput> {
    let c = context;
    let git = c.git;
    let fingerprint = git
        .material_fingerprint(&c.workspace.path)
        .map_err(ErrorInput::source)?;
    let snapshot = git
        .snapshot_accept_material(&c.workspace.path, &fingerprint, c.temporary_index)
        .map_err(ErrorInput::source)?;
    let mut cleanup = PreparationCleanup {
        id: c.id.into(),
        common: c.workspace.common_dir.clone(),
        commit: Some(snapshot.clone()),
    };
    retain_cleanup(Some(cleanup.clone()))?;
    let allocation = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: c.id.into(),
        common_directory: cleanup.common.clone(),
        commit: snapshot.clone(),
    };
    let preparation = git
        .allocate_ephemeral_worktree_with_basis(c.source, &allocation, None)
        .map_err(ErrorInput::source)?;
    let result = (|| {
        let local = if c.change.definition_documents.is_some() {
            let (_, local) = crate::commands::context_governance::archive_change(
                c.executor,
                &preparation.path,
                c.resource_dir,
                c.node,
                c.change
                    .open_spec_change_name
                    .as_deref()
                    .ok_or("Change has no OpenSpec identity")?,
            )?;
            local
        } else {
            false
        };
        let archived_fingerprint = git
            .material_fingerprint(&preparation.path)
            .map_err(ErrorInput::source)?;
        let archived = git
            .snapshot_accept_material(&preparation.path, &archived_fingerprint, c.temporary_index)
            .map_err(ErrorInput::source)?;
        let mut response = AcceptPreparation {
            project_id: c.change.project_id.clone(),
            change_id: c.change.id.clone(),
            revision: c.change.revision,
            acceptance_basis: c.basis.into(),
            preparation_id: None,
            destination_ref: c.destination_ref.into(),
            destination_head: c.parent.into(),
            current_spec_paths: c.current_spec_paths.to_vec(),
            conflicts: Vec::new(),
        };
        let tree = match git
            .merge_accept_material(c.source, &archived, c.parent)
            .map_err(ErrorInput::source)?
        {
            crate::git::AcceptMergeResult::Clean { tree } => tree,
            crate::git::AcceptMergeResult::Conflicted { paths, .. } => {
                response.conflicts = paths;
                return Ok((response, None));
            }
        };
        let commit = git
            .commit_accept_tree(c.source, &tree, c.parent, c.final_commit_message)
            .map_err(ErrorInput::source)?;
        cleanup.commit = None;
        retain_cleanup(Some(cleanup.clone()))?;
        git.seal_accept_material(
            &preparation.path,
            &snapshot,
            &archived_fingerprint,
            &archived,
            c.temporary_index,
        )
        .map_err(ErrorInput::source)?;
        cleanup.commit = Some(archived.clone());
        retain_cleanup(Some(cleanup.clone()))?;
        cleanup.commit = None;
        retain_cleanup(Some(cleanup.clone()))?;
        git.install_accept_commit(&preparation.path, &archived, &commit)
            .map_err(ErrorInput::source)?;
        cleanup.commit = Some(commit.clone());
        retain_cleanup(Some(cleanup.clone()))?;
        let contexts = c
            .change
            .definition_documents
            .as_ref()
            .map(|documents| documents.contexts.as_slice())
            .unwrap_or_default();
        let declares_context = !contexts.is_empty();
        crate::commands::trial_archive::read_back_contexts(&preparation.path, contexts)?;
        if local {
            let name = c
                .change
                .open_spec_change_name
                .as_deref()
                .ok_or("Change has no OpenSpec identity")?;
            let governance = sdable_core::openspec::verify_archived_change_governance(
                c.executor,
                &preparation.path,
                c.resource_dir,
                c.node,
                name,
            )
            .map_err(ErrorInput::source)?;
            if !governance.uses_local_context() {
                return Err("Merged material changed the governing model".into());
            }
        }
        if local || declares_context {
            sdable_core::openspec::inspect_local_context_map(&preparation.path)
                .map_err(ErrorInput::source)?;
        }
        validate()?;
        if git
            .material_fingerprint(&c.workspace.path)
            .map_err(ErrorInput::source)?
            != fingerprint
        {
            return Err("Original Candidate material changed while checking".into());
        }
        response.preparation_id = Some(c.id.into());
        let integration = AcceptIntegrationBasis {
            definition_digest: definition_digest(c.change)?,
            destination_ref: c.destination_ref.into(),
            destination_parent: c.parent.into(),
            final_tree: tree,
            preparation_id: c.id.into(),
            current_spec_paths: c.current_spec_paths.to_vec(),
            original_workspace_cleanup: Some(sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: c.workspace.id.clone(),
                common_directory: c.workspace.common_dir.clone(),
                commit: c
                    .workspace
                    .head
                    .clone()
                    .unwrap_or_else(|| crate::git::UNBORN_HEAD.into()),
            }),
        };
        Ok((
            response,
            Some(PreparedAccept {
                id: c.id.into(),
                revision: c.change.revision,
                acceptance_basis: c.basis.into(),
                material_fingerprint: fingerprint,
                integration,
                cleanup: cleanup.clone(),
            }),
        ))
    })();
    match result {
        Ok((response, Some(prepared))) => Ok((response, Some(prepared))),
        Ok((response, None)) => {
            cleanup.remove(git, c.source)?;
            retain_cleanup(None)?;
            Ok((response, None))
        }
        Err(error) => {
            let removed = cleanup
                .remove(git, c.source)
                .and_then(|()| retain_cleanup(None));
            if let Err(handling) = removed {
                let mut failure =
                    sdable_core::error::ErrorScope::named("prepare_accept").capture(error);
                failure.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
                return Err(failure.into());
            }
            Err(error)
        }
    }
}
#[cfg(test)]
mod tests;
