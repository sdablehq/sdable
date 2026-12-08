use super::change_name::validate_change_name;
use super::change_operations::OpenSpecChangeEnvelope;
use super::gateway::{OpenSpecCommand, OpenSpecGateway};
use super::governance::{
    GovernanceResolution, SchemaBinding, bind_change_governance, resolve_schema_with_gateway,
    verify_change_governance_with_gateway,
};
use super::*;
use crate::command_execution::CommandExecutor;

#[cfg(test)]
pub(super) fn create_openspec_change_with_paths(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    name: &str,
    description: &str,
    goal: &str,
) -> Result<OpenSpecChangeResult, OpenSpecRuntimeError> {
    let schema = super::governance::governance_selection(worktree_path)?.schema;
    create_openspec_change_with_gateway(
        executor,
        worktree_path,
        &OpenSpecGateway::from_paths(node_command, cli_path)?,
        &schema,
        name,
        description,
        goal,
    )
}

pub(super) fn create_openspec_change_with_gateway(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    schema: &str,
    name: &str,
    description: &str,
    goal: &str,
) -> Result<OpenSpecChangeResult, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let description = if description.trim().is_empty() {
        format!("Sdable Change {name}")
    } else {
        description.trim().to_string()
    };
    let goal = if goal.trim().is_empty() {
        description.clone()
    } else {
        goal.trim().to_string()
    };
    let resolution = resolve_schema_with_gateway(executor, worktree_path, gateway, schema)?;
    create_openspec_change_with_resolution(
        executor,
        worktree_path,
        gateway,
        &resolution,
        &name,
        &description,
        &goal,
    )
}

pub fn prepare_pinned_change(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    description: &str,
    title: &str,
    pin: &[u8],
) -> Result<(), OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    let gateway = OpenSpecGateway::for_resource(resources, node)?;
    let exists = workspace
        .join("openspec/changes")
        .join(&name)
        .try_exists()
        .map_err(|e| {
            OpenSpecRuntimeError::ReadFailed(e.to_string())
                .with_cause(crate::error::ErrorInput::from(e))
        })?;
    let resolution = if exists {
        verify_change_governance_with_gateway(executor, workspace, &gateway, &name)?
    } else {
        resolve_schema_with_gateway(executor, workspace, &gateway, SDABLE_SCHEMA_NAME)?
    };
    verify_draft_pin(&resolution, pin)?;
    if !exists {
        create_openspec_change_with_resolution(
            executor,
            workspace,
            &gateway,
            &resolution,
            &name,
            description,
            title,
        )?;
    }
    Ok(())
}

pub fn verify_draft_pin(
    resolution: &GovernanceResolution,
    pin: &[u8],
) -> Result<(), OpenSpecRuntimeError> {
    if resolution.schema() != SDABLE_SCHEMA_NAME
        || governance_pin_yaml(resolution.identity())?.as_bytes() != pin
    {
        return Err(OpenSpecRuntimeError::Governance(
            "Governance identity differs from the Draft creation binding".into(),
        ));
    }
    Ok(())
}

pub fn prepare_change_for_schema(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
    description: &str,
    title: &str,
    binding: &SchemaBinding,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    let gateway = OpenSpecGateway::for_resource(resources, node)?;
    let root = workspace.join("openspec/changes").join(&name);
    let exists = match fs::symlink_metadata(&root) {
        Ok(_) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    };
    let resolution = if exists {
        verify_change_governance_with_gateway(executor, workspace, &gateway, &name)?
    } else {
        resolve_schema_with_gateway(executor, workspace, &gateway, &binding.schema)?
    };
    if !binding.matches(&resolution) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {name} governance identity differs from its fixed schema"
        )));
    }
    if !exists {
        create_openspec_change_with_resolution(
            executor,
            workspace,
            &gateway,
            &resolution,
            &name,
            description,
            title,
        )?;
    }
    Ok(resolution)
}

fn create_openspec_change_with_resolution(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    resolution: &GovernanceResolution,
    name: &str,
    description: &str,
    goal: &str,
) -> Result<OpenSpecChangeResult, OpenSpecRuntimeError> {
    let path = worktree_path.join("openspec/changes").join(name);
    if path.is_dir() {
        if existing_change_matches(&path, name, resolution.schema(), description, goal)? {
            verify_change_governance_with_gateway(executor, worktree_path, gateway, name)?;
            return Ok(OpenSpecChangeResult {
                name: name.to_string(),
                path,
                schema: resolution.schema().to_owned(),
                cli_version: None,
            });
        }
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec Change already exists with different content: {}",
            path.display()
        )));
    }
    let changes_root = worktree_path.join("openspec/changes");
    fs::create_dir_all(&changes_root).map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "could not anchor the OpenSpec root in the managed worktree: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let result = gateway.execute_json(
        executor,
        worktree_path,
        OpenSpecCommand::NewChange {
            name,
            description: &description,
            goal: &goal,
            schema: resolution.schema(),
        },
        std::time::Duration::from_secs(120),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(
            "new change",
            &result.output,
        ));
    }
    let envelope: OpenSpecChangeEnvelope =
        serde_json::from_value(result.value).map_err(|error| {
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec new change returned an unsupported JSON shape: {error}"
            ))
            .with_cause(crate::error::ErrorInput::source(error))
        })?;
    if envelope.change.id != name || envelope.change.schema != resolution.schema() {
        return Err(OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec new change returned an unexpected Change identity or schema".to_string(),
        ));
    }
    if !path.is_dir() {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec did not create the expected Change directory: {}",
            path.display()
        )));
    }
    let reported_path = envelope.change.path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec new change returned an unreadable path: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let expected_path = path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec created an unreadable Change directory: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if reported_path != expected_path {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec new change returned a different path: {}",
            envelope.change.path.display()
        )));
    }
    let observed =
        resolve_schema_with_gateway(executor, worktree_path, gateway, resolution.schema())?;
    if observed.identity() != resolution.identity() {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema {} changed while creating Change {name}",
            resolution.schema()
        )));
    }
    bind_change_governance(worktree_path, name, &observed)?;
    Ok(OpenSpecChangeResult {
        name: name.to_string(),
        path,
        schema: resolution.schema().to_owned(),
        cli_version: Some(gateway.version().to_string()),
    })
}

pub(super) fn existing_change_matches(
    path: &Path,
    name: &str,
    schema: &str,
    description: &str,
    goal: &str,
) -> Result<bool, OpenSpecRuntimeError> {
    let metadata = fs::read_to_string(path.join(".openspec.yaml")).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let readme = fs::read_to_string(path.join("README.md")).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let expected_metadata = format!("schema: {schema}\ncreated: ");
    let expected_readme = format!("# {name}\n\n{description}\n");
    Ok(metadata.starts_with(&expected_metadata)
        && metadata.lines().any(|line| line == format!("goal: {goal}"))
        && readme == expected_readme)
}
