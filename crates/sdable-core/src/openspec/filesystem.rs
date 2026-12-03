use super::gateway::{OpenSpecCommand, OpenSpecGateway, verify_json_root};
use super::*;
use crate::command_execution::CommandExecutor;
use crate::project::{
    lease_sdable_manifest, publish_sdable_manifest_with_lease, read_sdable_manifest_with_basis,
};
use std::time::Duration;

#[cfg(test)]
pub(super) fn init_project_with_paths(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    node_command: &Path,
    cli_path: &Path,
    language: Option<&str>,
) -> Result<OpenSpecInitResult, OpenSpecRuntimeError> {
    if !source_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            source_path.to_path_buf(),
        ));
    }
    let openspec_root = source_path.join("openspec");
    if openspec_root.is_dir() && has_entries(&openspec_root)? {
        return Ok(OpenSpecInitResult {
            initialized: false,
            already_present: true,
            cli_version: None,
            files: Vec::new(),
        });
    }
    let gateway = OpenSpecGateway::from_paths(node_command, cli_path)?;
    init_project_with_gateway(executor, source_path, &gateway, language)
}

pub(super) fn init_project_with_gateway(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    gateway: &OpenSpecGateway,
    language: Option<&str>,
) -> Result<OpenSpecInitResult, OpenSpecRuntimeError> {
    if !source_path.is_dir() {
        return Err(OpenSpecRuntimeError::SourceMissing(
            source_path.to_path_buf(),
        ));
    }
    let openspec_root = source_path.join("openspec");
    if openspec_root.is_dir() && has_entries(&openspec_root)? {
        return Ok(OpenSpecInitResult {
            initialized: false,
            already_present: true,
            cli_version: None,
            files: Vec::new(),
        });
    }
    let manifest_lease = lease_sdable_manifest(source_path).map_err(|error| {
        OpenSpecRuntimeError::Manifest(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let (mut manifest, manifest_basis) =
        read_sdable_manifest_with_basis(source_path, &manifest_lease).map_err(|error| {
            OpenSpecRuntimeError::Manifest(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?;
    if openspec_root.is_dir() && has_entries(&openspec_root)? {
        return Ok(OpenSpecInitResult {
            initialized: false,
            already_present: true,
            cli_version: None,
            files: Vec::new(),
        });
    }
    let output = gateway.execute_non_json(
        executor,
        source_path,
        OpenSpecCommand::Init { language },
        Duration::from_secs(120),
        Box::new(()),
    )?;
    if !output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed("init", &output));
    }

    let files = collect_managed_files(source_path, &openspec_root)?;
    manifest.open_spec = Some(OpenSpecOwnership {
        initialized_by_sdable: true,
        cli_version: Some(gateway.version().to_string()),
        files: files.clone(),
    });
    publish_sdable_manifest_with_lease(
        source_path,
        &manifest,
        Some(&manifest_basis),
        &manifest_lease,
    )
    .map_err(|error| {
        OpenSpecRuntimeError::Manifest(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;

    Ok(OpenSpecInitResult {
        initialized: true,
        already_present: false,
        cli_version: manifest
            .open_spec
            .as_ref()
            .and_then(|ownership| ownership.cli_version.clone()),
        files: files.into_iter().map(|file| file.path).collect(),
    })
}

pub(super) fn verify_init_target_root(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    gateway: &OpenSpecGateway,
) -> Result<(), OpenSpecRuntimeError> {
    let output = gateway.execute_non_json(
        executor,
        source_path,
        OpenSpecCommand::Context,
        Duration::from_secs(30),
        Box::new(()),
    )?;
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        if !output.status.success() {
            return OpenSpecRuntimeError::command_failed("context", &output)
                .with_cause(crate::error::ErrorInput::source(error));
        }
        OpenSpecRuntimeError::ProcessFailed(format!(
            "OpenSpec context returned invalid JSON during init root validation: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let no_root = value
        .get("status")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| {
            items.iter().any(|item| {
                item.get("code").and_then(serde_json::Value::as_str) == Some("no_openspec_root")
            })
        });
    if !output.status.success()
        && value.get("root").is_some_and(serde_json::Value::is_null)
        && no_root
    {
        return Ok(());
    }
    if !output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed("context", &output));
    }
    verify_json_root(&value, source_path)
}

pub fn uninstall_project(
    source_path: &Path,
) -> Result<OpenSpecUninstallResult, OpenSpecRuntimeError> {
    let manifest_lease = lease_sdable_manifest(source_path).map_err(|error| {
        OpenSpecRuntimeError::Manifest(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let (mut manifest, manifest_basis) =
        read_sdable_manifest_with_basis(source_path, &manifest_lease).map_err(|error| {
            OpenSpecRuntimeError::Manifest(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?;
    let ownership = manifest
        .open_spec
        .take()
        .ok_or(OpenSpecRuntimeError::NotManaged)?;
    if !ownership.initialized_by_sdable {
        return Err(OpenSpecRuntimeError::NotManaged);
    }

    for managed_file in &ownership.files {
        let path = safe_managed_path(source_path, &managed_file.path)?;
        if !path.exists() {
            continue;
        }
        let actual = hash_file(&path)?;
        if actual != managed_file.sha256 {
            return Err(OpenSpecRuntimeError::UserModified(path));
        }
    }

    let mut removed_files = Vec::new();
    for managed_file in &ownership.files {
        let path = safe_managed_path(source_path, &managed_file.path)?;
        if path.is_file() {
            fs::remove_file(&path).map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::source(error))
            })?;
            removed_files.push(managed_file.path.clone());
        }
    }
    remove_empty_directories(&source_path.join("openspec"))?;
    manifest.open_spec = None;
    publish_sdable_manifest_with_lease(
        source_path,
        &manifest,
        Some(&manifest_basis),
        &manifest_lease,
    )
    .map_err(|error| {
        OpenSpecRuntimeError::Manifest(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;

    Ok(OpenSpecUninstallResult {
        removed_files,
        open_spec_root_remaining: source_path.join("openspec").exists(),
    })
}

pub(super) fn has_entries(path: &Path) -> Result<bool, OpenSpecRuntimeError> {
    fs::read_dir(path)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })
        .map(|mut entries| entries.next().is_some())
}

fn collect_managed_files(
    source_path: &Path,
    root: &Path,
) -> Result<Vec<OpenSpecManagedFile>, OpenSpecRuntimeError> {
    let mut files = Vec::new();
    collect_files_recursive(source_path, root, &mut files)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

fn collect_files_recursive(
    source_path: &Path,
    directory: &Path,
    files: &mut Vec<OpenSpecManagedFile>,
) -> Result<(), OpenSpecRuntimeError> {
    let entries = fs::read_dir(directory).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    for entry in entries {
        let path = entry
            .map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::source(error))
            })?
            .path();
        if path.is_dir() {
            collect_files_recursive(source_path, &path, files)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let relative = path
            .strip_prefix(source_path)
            .map_err(|error| OpenSpecRuntimeError::ReadFailed(error.to_string()))?
            .to_path_buf();
        files.push(OpenSpecManagedFile {
            path: relative,
            sha256: hash_file(&path)?,
        });
    }
    Ok(())
}

fn safe_managed_path(source_path: &Path, relative: &Path) -> Result<PathBuf, OpenSpecRuntimeError> {
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(
            relative.to_path_buf(),
        ));
    }
    let path = source_path.join(relative);
    if !path.starts_with(source_path.join("openspec")) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(
            relative.to_path_buf(),
        ));
    }
    Ok(path)
}

fn hash_file(path: &Path) -> Result<String, OpenSpecRuntimeError> {
    let contents = fs::read(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    let mut digest = Sha256::new();
    digest.update(contents);
    Ok(format!("{:x}", digest.finalize()))
}

fn remove_empty_directories(root: &Path) -> Result<(), OpenSpecRuntimeError> {
    if !root.is_dir() {
        return Ok(());
    }
    let entries: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?
        .map(|entry| {
            entry.map(|entry| entry.path()).map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::source(error))
            })
        })
        .collect::<Result<_, _>>()?;
    for path in entries {
        if path.is_dir() {
            remove_empty_directories(&path)?;
        }
    }
    if fs::read_dir(root)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?
        .next()
        .is_none()
    {
        fs::remove_dir(root).map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::source(error))
        })?;
    }
    Ok(())
}
