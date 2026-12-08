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

pub(super) fn revision_schema(
    state: &RegistryState,
    source: &Path,
    change: &sdable_core::authority::ChangeRecord,
) -> Result<Option<sdable_core::openspec::OpenSpecSchema>, ErrorInput> {
    use sdable_core::authority::WorkspaceState;
    use sdable_core::openspec as spec;

    let node = selected_node_command(state)?;
    let executor = crate::control_plane::process::command_executor();
    let (workspace, pin) = state.git.execute_sync(|git| {
        let workspace = (change.workspace.state == WorkspaceState::Active)
            .then(|| verified_definition_projection_workspace(git, source, change))
            .transpose()?;
        let pin = creation_pin(
            git,
            source,
            &state.change,
            &change.project_id,
            Some(&change.id),
        )?;
        Ok((workspace, pin))
    })?;
    let material = workspace
        .as_ref()
        .map_or(source, |workspace| workspace.path.as_path());
    let binding_required = workspace.is_some()
        && (pin.is_some()
            || (change.definition_documents.is_some() && change.definition_fingerprint.is_some()));
    let resolve = |root, schema| {
        spec::resolve_schema(
            executor.as_ref(),
            root,
            &state.resource_dir,
            node.as_deref(),
            schema,
        )
        .map_err(ErrorInput::source)
    };
    if let Some(name) = change.open_spec_change_name.as_deref() {
        let relative = super::definition_revision::definition_projection_target::change_root(
            material, change,
        )?;
        let root = material.join(relative);
        if binding_required || binding_present(&root)? {
            let resolution = spec::verify_change_governance(
                executor.as_ref(),
                material,
                &state.resource_dir,
                node.as_deref(),
                name,
            )
            .map_err(ErrorInput::source)?;
            if let Some(pin) = pin.as_deref() {
                spec::verify_draft_pin(&resolution, pin).map_err(ErrorInput::source)?;
            }
            return Ok(Some(resolution.workflow().clone()));
        }
        if pin.is_none() && file_entry_exists(&root.join(".openspec.yaml"))? {
            let schema = spec::read_change_schema(material, name).map_err(ErrorInput::source)?;
            return Ok(Some(resolve(material, &schema)?.workflow().clone()));
        }
    }
    if let Some(pin) = pin {
        let resolution = resolve(material, spec::SDABLE_SCHEMA_NAME)?;
        spec::verify_draft_pin(&resolution, &pin).map_err(ErrorInput::source)?;
        return Ok(Some(resolution.workflow().clone()));
    }
    if change.definition_documents.is_some() {
        return saved_definition_schema(state, source, change, node.as_deref());
    }
    let resolution = spec::resolve_project_schema(
        executor.as_ref(),
        source,
        &state.resource_dir,
        node.as_deref(),
    )
    .map_err(ErrorInput::source)?;
    Ok(Some(resolution.workflow().clone()))
}

fn saved_definition_schema(
    state: &RegistryState,
    source: &Path,
    change: &sdable_core::authority::ChangeRecord,
    node: Option<&Path>,
) -> Result<Option<sdable_core::openspec::OpenSpecSchema>, ErrorInput> {
    use sdable_core::openspec as spec;
    let database =
        super::definition_instructions::project_database_path(state, &change.project_id)?;
    let plans = sdable_core::session::DefinitionPlanRepository::open(&database, &change.project_id)
        .map_err(ErrorInput::source)?;
    if let Some(creation) = plans
        .project_plan_confirmation_for_change(&change.id)
        .map_err(ErrorInput::source)?
        && let Some(binding) = creation.version.schema_binding.as_ref()
        && state
            .change
            .authority
            .read_owned(&change.project_id, |authority| {
                authority.definition_execution_receipt(
                    creation.action_execution_id.as_str(),
                    &change.project_id,
                    &change.id,
                )
            })?
            .is_some()
    {
        let basis = creation.basis().map_err(ErrorInput::source)?;
        let schema = schema_at_commit(state, source, node, &binding.schema, &basis.workspace_head)?;
        if binding != schema.binding() {
            return Err(ErrorInput::source(spec::OpenSpecRuntimeError::Governance(
                format!(
                    "Confirmed Project Plan schema {} differs from its recorded identity",
                    binding.schema
                ),
            )));
        }
        return Ok(Some(schema));
    }
    let Some(first) = plans
        .first_accepted_revision_with_documents(&change.id)
        .map_err(ErrorInput::source)?
    else {
        return Ok(None);
    };
    let metadata = first
        .content
        .proposal
        .projection_metadata
        .as_deref()
        .ok_or("Accepted revision is missing OpenSpec metadata")?;
    let schema = spec::parse_project_schema(metadata.as_bytes(), Path::new(".openspec.yaml"))
        .map_err(ErrorInput::source)?
        .ok_or("Accepted revision OpenSpec metadata has no schema")?;
    let commit = first
        .material_commit
        .as_deref()
        .ok_or("Accepted revision has no material commit")?;
    schema_at_commit(state, source, node, &schema, commit).map(Some)
}

fn schema_at_commit(
    state: &RegistryState,
    source: &Path,
    node: Option<&Path>,
    schema: &str,
    commit: &str,
) -> Result<sdable_core::openspec::OpenSpecSchema, ErrorInput> {
    use sdable_core::openspec as spec;
    spec::require_available_workflow(schema).map_err(ErrorInput::source)?;
    let root = tempfile::tempdir()?;
    fs::create_dir(root.path().join("openspec"))?;
    if spec::is_external_schema(schema) {
        let directory = Path::new("openspec/schemas").join(schema);
        let files = state.git.execute_sync(|git| {
            git.read_commit_files(source, commit, &directory)
                .map_err(ErrorInput::source)
        })?;
        if files.is_empty() {
            return Err(ErrorInput::source(spec::OpenSpecRuntimeError::Governance(
                format!("Recorded schema {schema} is absent from its material commit {commit}"),
            )));
        }
        for (path, bytes) in files {
            let target = root.path().join(path);
            fs::create_dir_all(
                target
                    .parent()
                    .ok_or("Schema file has no parent directory")?,
            )?;
            fs::write(target, bytes)?;
        }
    }
    let executor = crate::control_plane::process::command_executor();
    spec::resolve_schema(
        executor.as_ref(),
        root.path(),
        &state.resource_dir,
        node,
        schema,
    )
    .map(|resolution| resolution.workflow().clone())
    .map_err(ErrorInput::source)
}

fn file_entry_exists(path: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn binding_present(change_root: &Path) -> Result<bool, ErrorInput> {
    file_entry_exists(&change_root.join(sdable_core::openspec::CHANGE_GOVERNANCE_FILE))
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
) -> Result<
    (
        sdable_core::openspec::OpenSpecArchiveResult,
        sdable_core::openspec::GovernanceResolution,
    ),
    ErrorInput,
> {
    sdable_core::openspec::archive_openspec_change_with_workflow(
        executor,
        project_root,
        resource_dir,
        node,
        change_name,
    )
    .map_err(ErrorInput::source)
}

pub(super) fn verify_merged_archive(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    root: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    original: &sdable_core::openspec::GovernanceResolution,
) -> Result<(), ErrorInput> {
    sdable_core::openspec::verify_archived_change_material(
        executor,
        root,
        resources,
        node,
        name,
        Some(original.workflow().binding()),
    )
    .map(|_| ())
    .map_err(ErrorInput::source)
}

fn plain_file(path: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.is_file() && !metadata.file_type().is_symlink()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}
