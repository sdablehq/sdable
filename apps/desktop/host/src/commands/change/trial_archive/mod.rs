use crate::git::{AcceptMergeResult, GitSession};
use sdable_core::authority::{ChangeRecord, DefinitionContextDocument, DefinitionDocuments};
use sdable_core::command_execution::CommandExecutor;
use sdable_core::error::{ErrorInput, OperationRejection};
use sdable_core::git_material::WorkspaceCleanupBasis;
use sdable_core::openspec::{ContextDiagnostic, OpenSpecCatalog};
use std::path::{Path, PathBuf};

pub(super) fn has_spec_delta(documents: &DefinitionDocuments) -> bool {
    !documents.specs.is_empty() || !documents.file_spec_documents().is_empty()
}

pub(super) fn has_context_declaration(documents: &DefinitionDocuments) -> bool {
    !documents.contexts.is_empty()
}

pub(super) fn has_material_delta(documents: &DefinitionDocuments) -> bool {
    has_spec_delta(documents) || has_context_declaration(documents)
}

pub(super) fn spec_capabilities(documents: &DefinitionDocuments) -> Vec<String> {
    if documents.uses_files() {
        return documents
            .file_spec_documents()
            .into_iter()
            .map(|spec| spec.capability)
            .collect();
    }
    documents
        .specs
        .iter()
        .map(|spec| spec.capability.trim().to_owned())
        .collect()
}

pub(crate) fn read_back_contexts(
    workspace: &Path,
    contexts: &[DefinitionContextDocument],
) -> Result<(), ErrorInput> {
    for context in contexts {
        let id = context.context.trim();
        let relative = format!("openspec/specs/{id}/context.yaml");
        let path = workspace.join(&relative);
        let content = std::fs::read_to_string(&path).map_err(|error| {
            crate::agents::tool_rejection_data(
                format!("Context declaration is missing after trial archive: {relative}"),
                serde_json::json!({"issues":[{"path":relative,"message":format!("Trial archive did not leave this declaration readable: {error}")}]}),
            )
        })?;
        if content != context.content {
            return Err(crate::agents::tool_rejection_data(
                format!("Context declaration differs from the submitted version: {relative}"),
                serde_json::json!({"issues":[{"path":relative,"message":"Candidate declaration differs from the frozen plan version"}]}),
            ));
        }
    }
    Ok(())
}

pub(super) fn archive_and_read_back(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resource_dir: &Path,
    node: Option<&Path>,
    change_name: &str,
    capabilities: &[String],
    contexts: &[DefinitionContextDocument],
) -> Result<(), ErrorInput> {
    let (_, local) = crate::commands::context_governance::archive_change(
        executor,
        workspace,
        resource_dir,
        node,
        change_name,
    )
    .map_err(context_rejection)?;
    read_back_specs(workspace, capabilities)?;
    if local || !contexts.is_empty() {
        sdable_core::openspec::inspect_local_context_map(workspace)
            .map_err(|diagnostic| context_rejection(ErrorInput::source(diagnostic)))?;
    }
    read_back_contexts(workspace, contexts)
}

fn context_rejection(error: ErrorInput) -> ErrorInput {
    let Some(data) = error
        .find_source::<ContextDiagnostic>()
        .and_then(ContextDiagnostic::definition_rejection_data)
    else {
        return error;
    };
    let mut rejection = OperationRejection::from_input(error);
    rejection.data = Some(data);
    ErrorInput::source(rejection)
}

fn read_back_specs(workspace: &Path, capabilities: &[String]) -> Result<(), ErrorInput> {
    for capability in capabilities {
        let path = format!("openspec/specs/{capability}/spec.md");
        let key = format!("{capability}/spec");
        let document = OpenSpecCatalog::find_document(workspace, &key)
            .map_err(ErrorInput::source)?
            .ok_or_else(|| {
                crate::agents::tool_rejection_data(
                    format!("Archived Spec is missing after trial archive: {path}"),
                    serde_json::json!({"issues":[{
                        "path": path,
                        "message": "Trial archive did not leave this Spec readable",
                    }]}),
                )
            })?;
        let source = document.read_source().map_err(ErrorInput::source)?;
        if source.trim().is_empty() {
            return Err(crate::agents::tool_rejection_data(
                format!("Archived Spec is empty after trial archive: {path}"),
                serde_json::json!({"issues":[{"path":path,"message":"Trial archive left this Spec empty"}]}),
            ));
        }
    }
    Ok(())
}

pub(crate) struct ReadyTrial<'a> {
    pub git: &'a GitSession,
    pub executor: &'a dyn CommandExecutor,
    pub source: &'a Path,
    pub workspace: &'a Path,
    pub change: &'a ChangeRecord,
    pub resource_dir: &'a Path,
    pub node: Option<&'a Path>,
    pub destination_head: &'a str,
    pub expected_fingerprint: &'a str,
    pub temporary_index: &'a Path,
    pub id: &'a str,
}

struct TrialWorkspace {
    id: String,
    common: PathBuf,
    commit: String,
}

impl TrialWorkspace {
    fn remove(&self, git: &GitSession, source: &Path) -> Result<(), ErrorInput> {
        git.remove_workspace_with_basis(
            source,
            &WorkspaceCleanupBasis {
                workspace_id: self.id.clone(),
                common_directory: self.common.clone(),
                commit: self.commit.clone(),
            },
        )
        .map_err(ErrorInput::source)
    }
}

pub(crate) fn trial_ready(context: &ReadyTrial<'_>) -> Result<(), ErrorInput> {
    let Some(documents) = context.change.definition_documents.as_ref() else {
        return Ok(());
    };
    if !has_material_delta(documents) {
        return Ok(());
    }
    let name = context
        .change
        .open_spec_change_name
        .as_deref()
        .ok_or("Change has no OpenSpec identity for its trial archive")?;
    let capabilities = spec_capabilities(documents);
    let snapshot = context
        .git
        .snapshot_accept_material(
            context.workspace,
            context.expected_fingerprint,
            context.temporary_index,
        )
        .map_err(ErrorInput::source)?;
    let common = context
        .git
        .git_common_directory(context.source)
        .map_err(ErrorInput::source)?;
    let mut workspace = TrialWorkspace {
        id: context.id.to_owned(),
        common: common.clone(),
        commit: snapshot.clone(),
    };
    let allocation = WorkspaceCleanupBasis {
        workspace_id: workspace.id.clone(),
        common_directory: workspace.common.clone(),
        commit: snapshot.clone(),
    };
    let preparation = match context
        .git
        .allocate_ephemeral_worktree_with_basis(context.source, &allocation, None)
        .map_err(ErrorInput::source)
    {
        Ok(preparation) => preparation,
        Err(error) => {
            return match workspace.remove(context.git, context.source) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(ErrorInput::combined(
                    "Ready trial archive could not allocate its isolated workspace",
                    vec![error, cleanup],
                )),
            };
        }
    };
    let result = (|| -> Result<(), ErrorInput> {
        let (_, local) = crate::commands::context_governance::archive_change(
            context.executor,
            &preparation.path,
            context.resource_dir,
            context.node,
            name,
        )?;
        read_back_specs(&preparation.path, &capabilities)?;
        if local || has_context_declaration(documents) {
            sdable_core::openspec::inspect_local_context_map(&preparation.path)
                .map_err(ErrorInput::source)?;
        }
        read_back_contexts(&preparation.path, &documents.contexts)?;
        let archived_fingerprint = context
            .git
            .material_fingerprint(&preparation.path)
            .map_err(ErrorInput::source)?;
        let archived = context
            .git
            .snapshot_accept_material(
                &preparation.path,
                &archived_fingerprint,
                context.temporary_index,
            )
            .map_err(ErrorInput::source)?;
        context
            .git
            .seal_accept_material(
                &preparation.path,
                &snapshot,
                &archived_fingerprint,
                &archived,
                context.temporary_index,
            )
            .map_err(ErrorInput::source)?;
        workspace.commit = archived.clone();
        let tree = match context
            .git
            .merge_accept_material(context.source, &archived, context.destination_head)
            .map_err(ErrorInput::source)?
        {
            AcceptMergeResult::Clean { tree } => tree,
            AcceptMergeResult::Conflicted { paths, diagnostics } => {
                return Err(merge_conflict(paths, diagnostics));
            }
        };
        let merged = context
            .git
            .commit_accept_tree(
                context.source,
                &tree,
                context.destination_head,
                "Sdable Ready trial archive merge",
            )
            .map_err(ErrorInput::source)?;
        context
            .git
            .install_accept_commit(&preparation.path, &archived, &merged)
            .map_err(ErrorInput::source)?;
        workspace.commit = merged;
        read_back_specs(&preparation.path, &capabilities)?;
        read_back_contexts(&preparation.path, &documents.contexts)?;
        if local {
            let governance = sdable_core::openspec::verify_archived_change_governance(
                context.executor,
                &preparation.path,
                context.resource_dir,
                context.node,
                name,
            )
            .map_err(ErrorInput::source)?;
            if !governance.uses_local_context() {
                return Err("The merged material changed the governing Context model".into());
            }
        }
        if local || has_context_declaration(documents) {
            sdable_core::openspec::inspect_local_context_map(&preparation.path)
                .map_err(ErrorInput::source)?;
        }
        Ok(())
    })();
    match (result, workspace.remove(context.git, context.source)) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(error)) => Err(error),
        (Err(primary), Ok(())) => Err(primary),
        (Err(primary), Err(cleanup)) => Err(ErrorInput::combined(
            "Ready trial archive has an additional cleanup failure",
            vec![primary, cleanup],
        )),
    }
}

fn merge_conflict(paths: Vec<PathBuf>, diagnostics: String) -> ErrorInput {
    let issues = paths
        .iter()
        .map(|path| {
            serde_json::json!({
                "path": path,
                "message": "Trial archive conflicts with the current target material",
            })
        })
        .collect::<Vec<_>>();
    let listed = paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    crate::agents::tool_rejection_data(
        format!("Trial archive merge conflicts with the current target at: {listed}"),
        serde_json::json!({"issues": issues, "diagnostics": diagnostics}),
    )
}

#[cfg(test)]
mod tests;
