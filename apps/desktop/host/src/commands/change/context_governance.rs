use super::*;
use crate::RegistryState;
use sdable_core::openspec::{
    inspect_local_context_map, is_local_context_model, project_requires_context_governance,
    read_change_model, verify_change_root,
};
use sdable_core::{
    action::{ActionExecutionId, GovernanceBindingAnchor},
    authority::ChangeId,
    error::ErrorInput,
};
use std::{fs, path::Path};

pub(crate) fn creation_pin(
    git: &crate::git::GitSession,
    source: &Path,
    controller: &crate::control_plane::change::ChangeController,
    project: &ProjectId,
    change: Option<&ChangeId>,
) -> Result<Option<Vec<u8>>, ErrorInput> {
    let Some(change) = change else {
        return Ok(None);
    };
    controller
        .authority
        .read_owned(project, |repository| {
            repository
                .draft_governance_object(project, change)
                .map_err(ErrorInput::from)
        })?
        .map(|object| git.read_blob(source, &object).map_err(ErrorInput::source))
        .transpose()
}

pub(crate) fn bind_definition_action_digest(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    action_id: &str,
    digest: &str,
    continuation: Option<&control_plane::project_handle::ProjectContinuation>,
) -> Result<Option<GovernanceBindingAnchor>, ErrorInput> {
    let id = ActionExecutionId::from(action_id.to_owned());
    let receipt = match continuation {
        Some(permit) => state
            .change
            .bind_definition_governance_with_continuation(project, change, &id, &digest, permit)?,
        None => state
            .change
            .bind_definition_governance(project, change, &id, &digest)?,
    };
    receipt
        .governance_binding()
        .map_err(ErrorInput::message)?
        .ok_or_else(|| ErrorInput::message("Definition governance binding was not persisted"))
        .map(Some)
}

pub(crate) fn change_uses_local_context(
    project_root: &Path,
    change_root: &Path,
) -> Result<bool, ErrorInput> {
    verify_change_root(project_root, change_root).map_err(ErrorInput::from)?;
    let pin = change_root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE);
    if !plain_file(&pin)? {
        if project_requires_context_governance(project_root).map_err(ErrorInput::from)? {
            return Err("Context-governed Change has no managed governance pin".into());
        }
        return Ok(false);
    }
    let model = read_change_model(project_root, change_root).map_err(ErrorInput::source)?;
    Ok(is_local_context_model(model.as_ref()))
}

pub(crate) fn validate_change_local_context(
    project_root: &Path,
    change_root: &Path,
) -> Result<bool, ErrorInput> {
    let local = change_uses_local_context(project_root, change_root)?;
    if local {
        inspect_local_context_map(project_root).map_err(ErrorInput::source)?;
    }
    Ok(local)
}

pub(super) fn archive_change(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    project_root: &Path,
    resource_dir: &Path,
    node: Option<&Path>,
    change_name: &str,
) -> Result<(sdable_core::openspec::OpenSpecArchiveResult, bool), ErrorInput> {
    let result = sdable_core::openspec::archive_openspec_change(
        executor,
        project_root,
        resource_dir,
        node,
        change_name,
    )
    .map_err(ErrorInput::source)?;
    let local = validate_change_local_context(project_root, &result.path)?;
    Ok((result, local))
}

fn plain_file(path: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.is_file() && !metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}
