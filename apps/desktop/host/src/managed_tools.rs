use sdable_core::error::ErrorInput;
use sdable_core::openspec::{
    OpenSpecBundleManifest, OpenSpecRuntimeError, read_runtime_manifest,
    read_runtime_manifest_file, verify_runtime_files,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn openspec_cli(workspace: &Path) -> PathBuf {
    let root = workspace.join(".runtime/sdable-tools/openspec");
    let manifest = owned_snapshot(&root);
    let cli_entry = manifest
        .as_ref()
        .and_then(|manifest| manifest.cli_entry.strip_prefix("openspec/package/").ok())
        .filter(|entry| {
            !entry.as_os_str().is_empty()
                && Path::new(entry)
                    .components()
                    .all(|component| matches!(component, std::path::Component::Normal(_)))
        })
        .unwrap_or(Path::new(".invalid-openspec-manifest"));
    root.join("package").join(cli_entry)
}

pub(crate) fn prepare_openspec(
    resource_dir: &Path,
    workspace: &Path,
) -> Result<PathBuf, ErrorInput> {
    let source = resource_dir.join("openspec");
    let manifest = fs::read(source.join("openspec-bundle.json")).map_err(ErrorInput::from)?;
    let validated =
        read_runtime_manifest(resource_dir).map_err(OpenSpecRuntimeError::into_definition_error)?;
    verify_runtime_files(resource_dir, &validated)
        .map_err(OpenSpecRuntimeError::into_definition_error)?;
    let runtime = workspace.join(".runtime");
    if fs::symlink_metadata(&runtime).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err("Workspace runtime directory cannot be a symlink".into());
    }
    let runtime = runtime.join("sdable-tools");
    if fs::symlink_metadata(&runtime).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err("Managed tools directory cannot be a symlink".into());
    }
    fs::create_dir_all(&runtime).map_err(ErrorInput::from)?;
    let destination = runtime.join("openspec");
    if destination.exists() || fs::symlink_metadata(&destination).is_ok() {
        if fs::symlink_metadata(&destination)
            .map_err(ErrorInput::from)?
            .file_type()
            .is_symlink()
        {
            return Err("Managed OpenSpec destination cannot be a symlink".into());
        }
        let owned =
            owned_snapshot(&destination).ok_or("Refusing to replace unowned OpenSpec directory")?;
        let copied = openspec_cli(workspace);
        if owned.digest() == validated.digest() && snapshot_matches(&destination, &validated) {
            return Ok(copied);
        }
    }
    let staging = tempfile::Builder::new()
        .prefix("openspec-prepare-")
        .tempdir_in(&runtime)
        .map_err(ErrorInput::from)?;
    let staged_root = staging.path().join("openspec");
    copy_tool_tree(&source.join("package"), &staged_root.join("package"), false)?;
    copy_tool_tree(
        &source.join("node_modules"),
        &staged_root.join("node_modules"),
        false,
    )?;
    crate::file_publication::publish_artifact(
        &staged_root.join("openspec-bundle.json"),
        &manifest,
    )?;
    if !snapshot_matches(&staged_root, &validated) {
        return Err("Managed OpenSpec snapshot does not match its manifest".into());
    }
    crate::file_publication::publish_artifact(
        &staged_root.join("sdable-managed.json"),
        validated.digest().as_bytes(),
    )?;
    fs::write(staged_root.join(".gitignore"), "*\n").map_err(ErrorInput::from)?;
    let backup = runtime.join("openspec-previous");
    if fs::symlink_metadata(&backup).is_ok() {
        let metadata = fs::symlink_metadata(&backup).map_err(ErrorInput::from)?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || owned_snapshot(&backup).is_none()
        {
            return Err("Refusing to recover or delete unowned OpenSpec backup".into());
        }
        if !destination.exists() {
            fs::rename(&backup, &destination).map_err(ErrorInput::from)?;
        } else {
            fs::remove_dir_all(&backup).map_err(ErrorInput::from)?;
        }
    }
    if destination.exists() {
        fs::rename(&destination, &backup).map_err(ErrorInput::from)?;
    }
    if let Err(error) = fs::rename(&staged_root, &destination) {
        if backup.exists() {
            if let Err(restore) = fs::rename(&backup, &destination) {
                return Err(ErrorInput::combined(
                    "OpenSpec publication and restoration failed",
                    vec![error.into(), restore.into()],
                ));
            }
        }
        return Err(ErrorInput::from(error));
    }
    if backup.exists() {
        fs::remove_dir_all(backup).map_err(ErrorInput::from)?;
    }
    Ok(openspec_cli(workspace))
}

fn owned_snapshot(root: &Path) -> Option<OpenSpecBundleManifest> {
    let manifest = read_runtime_manifest_file(&root.join("openspec-bundle.json")).ok()?;
    let marker = fs::read_to_string(root.join("sdable-managed.json")).ok()?;
    (marker == manifest.digest()).then_some(manifest)
}

fn snapshot_matches(root: &Path, manifest: &OpenSpecBundleManifest) -> bool {
    file_matches(&root.join("openspec-bundle.json"), manifest.digest())
        && root
            .parent()
            .is_some_and(|resource_dir| verify_runtime_files(resource_dir, manifest).is_ok())
}

fn file_matches(path: &Path, expected: &str) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    format!("sha256:{:x}", Sha256::digest(bytes)) == expected
}

pub(crate) fn prepare(resource_dir: &Path, workspace: &Path) -> Result<PathBuf, ErrorInput> {
    prepare_openspec(resource_dir, workspace)
}

fn copy_tool_tree(
    source: &Path,
    destination: &Path,
    omit_dependencies: bool,
) -> Result<(), ErrorInput> {
    fs::create_dir_all(destination).map_err(ErrorInput::from)?;
    for entry in fs::read_dir(source).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        if omit_dependencies && entry.file_name() == "node_modules" {
            continue;
        }
        let kind = entry.file_type().map_err(ErrorInput::from)?;
        if kind.is_symlink() {
            continue;
        }
        let target = destination.join(entry.file_name());
        if kind.is_dir() {
            copy_tool_tree(&entry.path(), &target, false)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target).map_err(ErrorInput::from)?;
        } else {
            return Err("Unsupported file in managed tool bundle".into());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/managed_tools/tests.rs"]
mod tests;
