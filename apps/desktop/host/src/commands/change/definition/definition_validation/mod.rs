use super::*;
use sdable_core::authority::{
    DefinitionDocuments, RequirementDefinition, RequirementOperation, SpecImpact, SpecImpactKind,
};
use sdable_core::error::ErrorInput;
use sdable_core::openspec::OpenSpecCatalog;
use sha2::{Digest, Sha256};

pub(super) fn rejection(message: impl Into<String>) -> ErrorInput {
    rejection_at("definition", message)
}

pub(super) fn rejection_at(path: &str, message: impl Into<String>) -> ErrorInput {
    let message = message.into();
    agents::tool_rejection_data(
        message.clone(),
        serde_json::json!({"issues":[{"path":path,"message":message}]}),
    )
}

#[cfg(test)]
mod tests;

pub(super) fn rejection_source(error: ErrorInput) -> ErrorInput {
    if error.is_rejection() {
        return error;
    }
    let mut rejection = sdable_core::error::OperationRejection::from_input(error);
    rejection.data =
        Some(serde_json::json!({"issues":[{"path":"definition","message":rejection.message}]}));
    ErrorInput::source(rejection)
}

pub(super) fn requirement_definitions(
    values: Vec<sdable_core::openspec::OpenSpecRequirementDelta>,
) -> Vec<RequirementDefinition> {
    values
        .into_iter()
        .filter_map(|requirement| {
            use sdable_core::openspec::OpenSpecDeltaOperation;
            let operation = match requirement.operation {
                OpenSpecDeltaOperation::Added => RequirementOperation::Added,
                OpenSpecDeltaOperation::Modified => RequirementOperation::Modified,
                OpenSpecDeltaOperation::Removed => RequirementOperation::Removed,
                OpenSpecDeltaOperation::Renamed => return None,
            };
            Some(RequirementDefinition {
                kind: sdable_core::authority::RequirementKind::OpenSpec,
                spec: requirement.spec,
                operation,
                content: requirement.content,
                scenarios: requirement
                    .scenarios
                    .into_iter()
                    .map(|scenario| scenario.body().to_string())
                    .collect(),
            })
        })
        .collect()
}

pub(super) fn spec_impacts(
    workspace: &std::path::Path,
    ids: &std::collections::BTreeSet<String>,
    documents: &DefinitionDocuments,
) -> Result<Vec<SpecImpact>, ErrorInput> {
    documents
        .specs
        .iter()
        .map(|spec| {
            let capability = spec.capability.trim();
            let key = format!("{capability}/spec");
            let (kind, title) = if ids.contains(capability) {
                let file = OpenSpecCatalog::locate_document(workspace, &key)
                    .map_err(ErrorInput::source)?;
                let title = file.read_title().map_err(ErrorInput::source)?;
                (SpecImpactKind::Modified, title)
            } else {
                (SpecImpactKind::Added, capability.to_owned())
            };
            Ok(SpecImpact { key, title, kind })
        })
        .collect()
}

pub(super) fn regular_tree(
    path: &std::path::Path,
    root: &std::path::Path,
    files: &mut Vec<(PathBuf, Vec<u8>)>,
) -> Result<(), ErrorInput> {
    let metadata = std::fs::symlink_metadata(path).map_err(ErrorInput::from)?;
    if metadata.is_symlink() {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Definition validation does not follow symlinks: {}",
            path.display()
        )));
    }
    if metadata.is_dir() {
        for entry in std::fs::read_dir(path).map_err(ErrorInput::from)? {
            regular_tree(&entry.map_err(ErrorInput::from)?.path(), root, files)?;
        }
    } else if metadata.is_file() {
        files.push((
            path.strip_prefix(root)
                .map_err(ErrorInput::source)?
                .to_path_buf(),
            std::fs::read(path).map_err(ErrorInput::from)?,
        ));
    } else {
        return Err("Definition contains a non-regular file".into());
    }
    Ok(())
}

pub(super) fn revision_proposal(
    preparation: &sdable_core::session::DefinitionPreparation,
    input: sdable_core::session::DefinitionRevisionInput,
) -> Result<sdable_core::authority::definition_revision::DefinitionRevisionProposal, ErrorInput> {
    input.validate().map_err(rejection_source)?;
    Ok(
        sdable_core::authority::definition_revision::DefinitionRevisionProposal {
            source_context_files: None,
            preparation: Some(preparation.clone()),
            title: input.title,
            description: input.description,
            documents: input.documents,
            source_documents_fingerprint: String::new(),
            source_document_files: None,
            projection_metadata: None,
            requirements: vec![],
            spec_impacts: vec![],
            review: None,
            source_directory_exists: None,
        },
    )
}

pub(super) fn validate_revision(
    git: &crate::git::GitSession,
    resource_dir: &std::path::Path,
    node: Option<&std::path::Path>,
    source: &std::path::Path,
    workspace: Option<&std::path::Path>,
    change: &ChangeRecord,
    material_context: &super::definition_materials::temporary::MaterialContext<'_>,
    locale: &str,
    mut proposal: sdable_core::authority::definition_revision::DefinitionRevisionProposal,
    pin: Option<&[u8]>,
) -> Result<sdable_core::authority::definition_revision::DefinitionRevisionProposal, ErrorInput> {
    if !proposal.impact(change).documents_changed {
        return Ok(proposal);
    }
    let preparation = proposal
        .preparation
        .as_ref()
        .ok_or_else(|| rejection("Revision preparation is missing; prepare again"))?;
    let input = sdable_core::session::DefinitionReviewBundle {
        version: 1,
        locale: locale.into(),
        title: None,
        destination_ref: None,
        description: proposal
            .description
            .clone()
            .unwrap_or_else(|| change.description.clone()),
        documents: proposal
            .documents
            .clone()
            .ok_or("Changed documents are missing")?,
        schema_binding: None,
    };
    let source_targets = workspace
        .map(|path| {
            super::definition_revision::definition_projection_target::observe_targets(path, change)
        })
        .transpose()?;
    let source_contexts = workspace
        .map(super::definition_revision::definition_projection_target::observe_context_files)
        .transpose()?;
    if change.definition_documents.is_some()
        && source_targets
            .as_ref()
            .is_some_and(|target| !target.directory_exists)
    {
        return Err(rejection(
            "Existing Definition documents have no target directory; restore the current plan before proposing a revision",
        ));
    }
    let source_documents_fingerprint = format!(
        "sha256:{:x}",
        Sha256::digest(
            serde_json::to_vec(&source_targets.as_ref().map(|target| &target.files))
                .map_err(ErrorInput::from)?,
        )
    );
    let name = change
        .open_spec_change_name
        .as_deref()
        .ok_or("OpenSpec Change name is unavailable")?;
    let source_ref = preparation
        .source_ref
        .as_deref()
        .ok_or_else(|| rejection("Revision preparation has no source reference; prepare again"))?;
    let validated = super::definition_materials::temporary::with_material(
        git,
        source,
        material_context,
        &preparation.material_commit,
        source_ref,
        |_git, material, executor| {
            let change_root = material.join("openspec/changes").join(name);
            let local_context = if change_root.is_dir() {
                crate::commands::context_governance::change_uses_local_context(
                    material,
                    &change_root,
                )?
            } else if pin.is_some() {
                true
            } else {
                matches!(
                    sdable_core::openspec::project_context_mode(material)
                        .map_err(ErrorInput::source)?,
                    sdable_core::openspec::ContextGovernanceMode::Local
                )
            };
            if !local_context && !input.documents.contexts.is_empty() {
                return Err(rejection_at(
                    "documents.contexts",
                    "This Change's fixed workflow does not accept Context declarations; submit proposal, design, tasks and Spec deltas only",
                ));
            }
            let validated = super::definition_materials::validate_with_steps(
                executor,
                material,
                resource_dir,
                node,
                name,
                proposal.title.as_deref().unwrap_or(&change.title),
                &input,
                &super::definition_materials::DirectSteps,
                pin,
            )?;
            if super::trial_archive::has_material_delta(&input.documents) {
                let capabilities = input
                    .documents
                    .specs
                    .iter()
                    .map(|spec| spec.capability.trim().to_owned())
                    .collect::<Vec<_>>();
                super::trial_archive::archive_and_read_back(
                    executor,
                    material,
                    resource_dir,
                    node,
                    name,
                    &capabilities,
                    &input.documents.contexts,
                )?;
            }
            Ok(validated)
        },
    )?;
    if let (Some(workspace), Some(targets)) = (workspace, source_targets.as_ref()) {
        if super::definition_revision::definition_projection_target::observe_targets(
            workspace, change,
        )? != *targets
        {
            return Err(rejection(
                "Definition target directory or files changed while validating; read the current plan and retry",
            ));
        }
    }
    if let (Some(workspace), Some(contexts)) = (workspace, source_contexts.as_ref()) {
        if super::definition_revision::definition_projection_target::observe_context_files(
            workspace,
        )? != *contexts
        {
            return Err(rejection(
                "Context declarations changed while validating; read the current plan and retry",
            ));
        }
    }
    proposal.source_documents_fingerprint = source_documents_fingerprint;
    proposal.source_directory_exists = source_targets
        .as_ref()
        .map(|target| target.directory_exists);
    proposal.source_document_files = source_targets.map(|target| target.files);
    proposal.source_context_files = source_contexts;
    proposal.projection_metadata = Some(validated.projection_metadata);
    proposal.documents = Some(validated.documents);
    proposal.requirements = validated.requirements;
    proposal.spec_impacts = validated.spec_impacts;
    Ok(proposal)
}
