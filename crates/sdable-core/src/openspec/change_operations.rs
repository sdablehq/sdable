use super::*;
use super::{
    change_materialization::create_openspec_change_with_gateway,
    change_name::validate_change_name,
    filesystem::{has_entries, init_project_with_gateway, verify_init_target_root},
    gateway::{OpenSpecCommand, OpenSpecGateway},
    governance::{
        governance_selection, verify_change_governance_at_with_gateway,
        verify_change_governance_with_gateway,
    },
    projection::OpenSpecRequirement,
};
use crate::command_execution::CommandExecutor;

pub fn init_project(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    language: Option<&str>,
) -> Result<OpenSpecInitResult, OpenSpecRuntimeError> {
    let openspec_root = source_path.join("openspec");
    if openspec_root.is_dir() && has_entries(&openspec_root)? {
        return Ok(OpenSpecInitResult {
            initialized: false,
            already_present: true,
            cli_version: None,
            files: Vec::new(),
        });
    }
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    verify_init_target_root(executor, source_path, &gateway)?;
    let result = init_project_with_gateway(executor, source_path, &gateway, language)?;
    verify_init_target_root(executor, source_path, &gateway)?;
    Ok(result)
}

pub fn create_openspec_change(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
    description: &str,
    goal: &str,
) -> Result<OpenSpecChangeResult, OpenSpecRuntimeError> {
    let name = name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_whitespace)
    {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "invalid OpenSpec Change name: {name}"
        )));
    }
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
    let schema = governance_selection(worktree_path)?.schema;
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    create_openspec_change_with_gateway(
        executor,
        worktree_path,
        &gateway,
        &schema,
        name,
        &description,
        &goal,
    )
}

pub fn archive_openspec_change(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<OpenSpecArchiveResult, OpenSpecRuntimeError> {
    archive_openspec_change_with_workflow(
        executor,
        worktree_path,
        resource_dir,
        selected_node_command,
        name,
    )
    .map(|(result, _)| result)
}

pub fn archive_openspec_change_with_workflow(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<(OpenSpecArchiveResult, GovernanceResolution), OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let active_path = worktree_path.join("openspec/changes").join(&name);
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    if !active_path.try_exists().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })? {
        if let Some((archive_name, path)) = find_archived_change(worktree_path, &name)? {
            let resolution = verify_change_governance_at_with_gateway(
                executor,
                worktree_path,
                &gateway,
                &path,
                &archive_name,
            )?;
            super::workflow_material::require(
                executor,
                worktree_path,
                &gateway,
                &path,
                &resolution,
            )?;
            return Ok((
                OpenSpecArchiveResult {
                    name,
                    archive_name,
                    path,
                    specs_updated: false,
                    already_archived: true,
                    cli_version: None,
                },
                resolution,
            ));
        }
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec Change does not exist: {}",
            active_path.display()
        )));
    }

    let resolution =
        verify_change_governance_with_gateway(executor, worktree_path, &gateway, &name)?;
    super::workflow_material::require(
        executor,
        worktree_path,
        &gateway,
        &active_path,
        &resolution,
    )?;
    let result = archive_openspec_change_with_gateway(executor, worktree_path, &gateway, &name)?;
    if resolution.uses_local_context() && result.specs_updated {
        super::inspect_local_context_map(worktree_path)?;
    }
    Ok((result, resolution))
}

pub fn verify_archived_change_material(
    executor: &dyn CommandExecutor,
    root: &Path,
    resource_dir: &Path,
    selected_node: Option<&Path>,
    name: &str,
    expected: Option<&SchemaBinding>,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    let (archived_name, path) = find_archived_change(root, &name)?.ok_or_else(|| {
        OpenSpecRuntimeError::Governance(format!("Missing archived Change {name}"))
    })?;
    if root
        .join("openspec/changes")
        .join(&name)
        .try_exists()
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?
    {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {name} is active as well as archived"
        )));
    }
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node)?;
    let resolution =
        verify_change_governance_at_with_gateway(executor, root, &gateway, &path, &archived_name)?;
    if expected.is_some_and(|binding| !binding.matches(&resolution)) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Archived Change {name} has a different fixed schema"
        )));
    }
    super::workflow_material::require(executor, root, &gateway, &path, &resolution)?;
    Ok(resolution)
}

pub fn verify_active_change_material(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
) -> Result<(), OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    let gateway = OpenSpecGateway::for_resource(resources, node)?;
    let resolution = verify_change_governance_with_gateway(executor, workspace, &gateway, &name)?;
    super::workflow_material::require(
        executor,
        workspace,
        &gateway,
        &workspace.join("openspec/changes").join(&name),
        &resolution,
    )
}

pub fn validate_openspec_change(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    validate_change_mode(
        executor,
        worktree_path,
        resource_dir,
        selected_node_command,
        name,
        false,
    )
}

pub fn validate_openspec_change_strict(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    validate_change_mode(
        executor,
        worktree_path,
        resource_dir,
        selected_node_command,
        name,
        true,
    )
}

pub fn validate_openspec_definition(
    executor: &dyn CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    name: &str,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    validate_change_mode(
        executor,
        workspace,
        resources,
        node,
        name,
        true,
    )
    .map(super::workflow_material::reject_archive_blockers)
}

fn validate_change_mode(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
    strict: bool,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    let resolution =
        verify_change_governance_with_gateway(executor, worktree_path, &gateway, &name)?;
    let issues = super::workflow_material::inspect(
        executor,
        worktree_path,
        &gateway,
        &worktree_path.join("openspec/changes").join(&name),
        &resolution,
    )?;
    if !issues.is_empty() {
        return Ok(OpenSpecValidationResult {
            name,
            valid: false,
            issues,
            cli_version: Some(gateway.version().to_owned()),
        });
    }
    validate_change_gateway_mode(executor, worktree_path, &gateway, &name, strict)
}

pub fn inspect_openspec_change_requirements(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<Vec<OpenSpecRequirementDelta>, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    inspect_openspec_change_requirements_with_gateway(executor, worktree_path, &gateway, &name)
}

pub fn inspect_openspec_change_instructions(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    name: &str,
) -> Result<serde_json::Value, OpenSpecRuntimeError> {
    let name = validate_change_name(name)?;
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    verify_change_governance_with_gateway(executor, worktree_path, &gateway, &name)?;
    inspect_openspec_change_instructions_with_gateway(executor, worktree_path, &gateway, &name)
}

#[cfg(test)]
pub(super) fn inspect_openspec_change_instructions_with_paths(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    name: &str,
) -> Result<serde_json::Value, OpenSpecRuntimeError> {
    inspect_openspec_change_instructions_with_gateway(
        executor,
        worktree_path,
        &OpenSpecGateway::from_paths(node_command, cli_path)?,
        name,
    )
}

fn inspect_openspec_change_instructions_with_gateway(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    name: &str,
) -> Result<serde_json::Value, OpenSpecRuntimeError> {
    let status = run_openspec_json(
        executor,
        gateway,
        worktree_path,
        OpenSpecCommand::Status { change: name },
    )?;
    if status["changeName"] != name {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec status returned an unexpected Change identity for {name}"
        )));
    }
    let artifacts = status
        .get("artifacts")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            OpenSpecRuntimeError::ProcessFailed(
                "OpenSpec status returned no artifact graph".to_string(),
            )
        })?;
    let mut instructions = serde_json::Map::new();
    for artifact in artifacts {
        let id = artifact
            .get("id")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                OpenSpecRuntimeError::ProcessFailed(
                    "OpenSpec status returned an artifact without an id".to_string(),
                )
            })?;
        let instruction = run_openspec_json(
            executor,
            gateway,
            worktree_path,
            OpenSpecCommand::Instructions {
                artifact: id,
                change: name,
            },
        )?;
        if instruction["artifactId"] != id || instruction["changeName"] != name {
            return Err(OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec instructions returned an unexpected artifact or Change identity for {name}/{id}"
            )));
        }
        instructions.insert(id.to_string(), instruction);
    }
    Ok(serde_json::json!({
        "change": name,
        "status": status,
        "instructions": instructions,
    }))
}

fn run_openspec_json(
    executor: &dyn CommandExecutor,
    gateway: &OpenSpecGateway,
    worktree_path: &Path,
    command: OpenSpecCommand<'_>,
) -> Result<serde_json::Value, OpenSpecRuntimeError> {
    let operation = command.label();
    let result = gateway.execute_json(
        executor,
        worktree_path,
        command,
        std::time::Duration::from_secs(120),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(
            operation,
            &result.output,
        ));
    }
    Ok(result.value)
}

#[cfg(test)]
pub(super) fn inspect_openspec_change_requirements_with_paths(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    name: &str,
) -> Result<Vec<OpenSpecRequirementDelta>, OpenSpecRuntimeError> {
    inspect_openspec_change_requirements_with_gateway(
        executor,
        worktree_path,
        &OpenSpecGateway::from_paths(node_command, cli_path)?,
        name,
    )
}

fn inspect_openspec_change_requirements_with_gateway(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    name: &str,
) -> Result<Vec<OpenSpecRequirementDelta>, OpenSpecRuntimeError> {
    let result = gateway.execute_json(
        executor,
        worktree_path,
        OpenSpecCommand::ShowDeltas { change: name },
        std::time::Duration::from_secs(120),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed("show", &result.output));
    }
    let envelope: OpenSpecShowChangeEnvelope =
        serde_json::from_value(result.value).map_err(|error| {
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec show returned an unsupported JSON shape: {error}"
            ))
            .with_cause(crate::error::ErrorInput::source(error))
        })?;
    if envelope.id != name || envelope.delta_count != envelope.deltas.len() {
        return Err(OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec show returned an unexpected Change identity or delta count".to_string(),
        ));
    }
    let mut projected = Vec::new();
    for delta in envelope.deltas {
        if delta.operation == OpenSpecDeltaOperation::Renamed {
            continue;
        }
        let requirements = delta
            .requirements
            .filter(|requirements| !requirements.is_empty())
            .or_else(|| delta.requirement.map(|requirement| vec![requirement]))
            .ok_or_else(|| {
                OpenSpecRuntimeError::ProcessFailed(format!(
                    "OpenSpec show returned a {:?} delta without Requirement content",
                    delta.operation
                ))
            })?;
        for requirement in requirements {
            projected.push(OpenSpecRequirementDelta {
                spec: delta.spec.clone(),
                operation: delta.operation,
                name: requirement.name,
                content: requirement.text,
                scenarios: requirement.scenarios.into_iter().collect(),
            });
        }
    }
    Ok(projected)
}

#[cfg(test)]
pub(super) fn validate_openspec_change_with_paths(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    name: &str,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    validate_change_gateway_mode(
        executor,
        worktree_path,
        &OpenSpecGateway::from_paths(node_command, cli_path)?,
        name,
        false,
    )
}

pub(super) fn validate_change_gateway_mode(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    name: &str,
    strict: bool,
) -> Result<OpenSpecValidationResult, OpenSpecRuntimeError> {
    if !worktree_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            worktree_path.to_path_buf(),
        ));
    }
    let execution = gateway.execute_json(
        executor,
        worktree_path,
        OpenSpecCommand::Validate {
            change: name,
            strict,
        },
        std::time::Duration::from_secs(120),
        Box::new(()),
    )?;
    let envelope: OpenSpecValidationEnvelope =
        serde_json::from_value(execution.value).map_err(|error| {
            if !execution.output.status.success() {
                return OpenSpecRuntimeError::command_failed("validate", &execution.output)
                    .with_cause(crate::error::ErrorInput::source(error));
            }
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec validate returned an unsupported JSON shape: {error}"
            ))
            .with_cause(crate::error::ErrorInput::source(error))
        })?;
    let item = envelope
        .items
        .into_iter()
        .find(|item| item.id == name && item.item_type == "change")
        .ok_or_else(|| {
            if !execution.output.status.success() {
                return OpenSpecRuntimeError::command_failed("validate", &execution.output);
            }
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec validate returned no result for Change {name}; cwd={}; command={} {} validate; exitCode={:?}",
                worktree_path.display(),
                gateway.node_command().display(),
                gateway.cli_path().display(),
                execution.output.status.code()
            ))
        })?;
    let validation = OpenSpecValidationResult {
        name: item.id,
        valid: item.valid,
        issues: item.issues,
        cli_version: Some(gateway.version().to_string()),
    };
    if !validation.valid
        && !validation.issues.iter().any(|issue| {
            (issue.level == "ERROR" || (strict && issue.level == "WARNING"))
                && !issue.message.trim().is_empty()
        })
    {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec validation returned an invalid result without a reason for {name}; exit: {}",
            execution.output.status
        )));
    }
    if !execution.output.status.success() && validation.valid {
        return Err(OpenSpecRuntimeError::command_failed(
            "validate",
            &execution.output,
        ));
    }
    Ok(validation)
}

#[cfg(test)]
pub(super) fn archive_openspec_change_with_paths(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    name: &str,
) -> Result<OpenSpecArchiveResult, OpenSpecRuntimeError> {
    archive_openspec_change_with_gateway(
        executor,
        worktree_path,
        &OpenSpecGateway::from_paths(node_command, cli_path)?,
        name,
    )
}

fn archive_openspec_change_with_gateway(
    executor: &dyn CommandExecutor,
    worktree_path: &Path,
    gateway: &OpenSpecGateway,
    name: &str,
) -> Result<OpenSpecArchiveResult, OpenSpecRuntimeError> {
    let preflight = run_openspec_json(
        executor,
        gateway,
        worktree_path,
        OpenSpecCommand::Status { change: name },
    )?;
    if preflight["changeName"] != name {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec status returned an unexpected Change identity before archive for {name}"
        )));
    }
    let result = gateway.execute_json(
        executor,
        worktree_path,
        OpenSpecCommand::Archive { change: name },
        std::time::Duration::from_secs(120),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(
            "archive",
            &result.output,
        ));
    }
    let parsed: OpenSpecArchiveEnvelope =
        serde_json::from_value(result.value).map_err(|error| {
            OpenSpecRuntimeError::ProcessFailed(format!(
                "OpenSpec archive returned an unsupported JSON shape: {error}"
            ))
            .with_cause(crate::error::ErrorInput::source(error))
        })?;
    let archive = parsed.archive.ok_or_else(|| {
        OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec archive returned no archive result".to_string(),
        )
    })?;
    if archive.change != name {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec archive returned an unexpected Change identity: {}",
            archive.change
        )));
    }
    let archive_root = existing_archive_root(worktree_path)?.ok_or_else(|| {
        OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec archive returned without creating its archive root".into(),
        )
    })?;
    let canonical_archive = canonical_archive_child(Path::new(&archive.path), &archive_root)?;
    if canonical_archive.file_name().and_then(|name| name.to_str())
        != Some(archive.archived_as.as_str())
    {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec archive path does not match its archive identity: {}",
            archive.path
        )));
    }
    if worktree_path.join("openspec/changes").join(name).exists() {
        return Err(OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec archive left the active Change in place: {name}"
        )));
    }
    Ok(OpenSpecArchiveResult {
        name: name.to_string(),
        archive_name: archive.archived_as,
        path: canonical_archive,
        specs_updated: archive.specs_updated,
        already_archived: false,
        cli_version: Some(gateway.version().to_string()),
    })
}

fn find_archived_change(
    worktree_path: &Path,
    name: &str,
) -> Result<Option<(String, PathBuf)>, OpenSpecRuntimeError> {
    let Some(archive_root) = existing_archive_root(worktree_path)? else {
        return Ok(None);
    };
    let entries = fs::read_dir(&archive_root)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })
        .and_then(|entries| {
            entries.collect::<Result<Vec<_>, _>>().map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::source(error))
            })
        })?;
    let mut matches = Vec::new();
    for entry in entries {
        let path = entry.path();
        let Some(directory_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !archived_change_matches(directory_name, name) {
            continue;
        }
        let file_type = entry.file_type().map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?;
        if file_type.is_symlink() {
            return Err(OpenSpecRuntimeError::UnsafeManagedPath(path));
        }
        if !file_type.is_dir() {
            continue;
        }
        matches.push((
            directory_name.to_string(),
            canonical_archive_child(&path, &archive_root)?,
        ));
    }
    matches.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(matches.pop())
}

fn existing_archive_root(worktree_path: &Path) -> Result<Option<PathBuf>, OpenSpecRuntimeError> {
    let worktree_root = worktree_path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let archive_root = worktree_path.join("openspec/changes/archive");
    let metadata = match fs::symlink_metadata(&archive_root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error)));
        }
    };
    if metadata.file_type().is_symlink() {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(archive_root));
    }
    if !metadata.is_dir() {
        return Ok(None);
    }
    let archive_root = archive_root.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if !archive_root.starts_with(&worktree_root) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(archive_root));
    }
    Ok(Some(archive_root))
}

fn canonical_archive_child(
    path: &Path,
    archive_root: &Path,
) -> Result<PathBuf, OpenSpecRuntimeError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(path.to_path_buf()));
    }
    let path = path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if path.parent() != Some(archive_root) || !path.is_dir() {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(path));
    }
    Ok(path)
}

pub fn archived_change_matches(directory_name: &str, name: &str) -> bool {
    let Some(date) = directory_name
        .strip_suffix(name)
        .and_then(|prefix| prefix.strip_suffix('-'))
    else {
        return false;
    };
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 4 | 7) || byte.is_ascii_digit())
}

#[derive(Debug, Deserialize)]
struct OpenSpecArchiveEnvelope {
    archive: Option<OpenSpecArchivePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenSpecArchivePayload {
    change: String,
    archived_as: String,
    path: String,
    specs_updated: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct OpenSpecChangeEnvelope {
    pub(super) change: OpenSpecChangePayload,
}

#[derive(Debug, Deserialize)]
pub(super) struct OpenSpecChangePayload {
    pub(super) id: String,
    pub(super) path: PathBuf,
    pub(super) schema: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct OpenSpecValidationEnvelope {
    #[serde(default)]
    pub(super) items: Vec<OpenSpecValidationItem>,
}

#[derive(Debug, Deserialize)]
pub(super) struct OpenSpecValidationItem {
    pub(super) id: String,
    #[serde(rename = "type")]
    pub(super) item_type: String,
    pub(super) valid: bool,
    #[serde(default)]
    pub(super) issues: Vec<OpenSpecValidationIssue>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenSpecShowChangeEnvelope {
    id: String,
    delta_count: usize,
    #[serde(default)]
    deltas: Vec<OpenSpecShowDelta>,
}

#[derive(Debug, Deserialize)]
struct OpenSpecShowDelta {
    spec: String,
    operation: OpenSpecDeltaOperation,
    #[serde(default)]
    requirement: Option<OpenSpecRequirement>,
    #[serde(default)]
    requirements: Option<Vec<OpenSpecRequirement>>,
}
