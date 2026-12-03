use super::OpenSpecRuntimeError;
use crate::error::ErrorInput;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const OPENSPEC_PACKAGE: &str = "@fission-ai/openspec";

#[derive(Debug, Deserialize)]
struct OpenSpecPackageIdentity {
    name: String,
    version: String,
    engines: OpenSpecPackageEngines,
}

#[derive(Debug, Deserialize)]
struct OpenSpecPackageEngines {
    node: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecBundleManifest {
    pub package: String,
    pub version: String,
    pub node: String,
    pub workflow_profile: String,
    pub integrity: String,
    pub cli_entry: PathBuf,
    pub cli_digest: String,
    pub package_digest: String,
    pub runtime_tree_digest: String,
    #[serde(skip)]
    digest: String,
}

impl OpenSpecBundleManifest {
    pub fn minimum_node_version(&self) -> Result<(u64, u64, u64), OpenSpecRuntimeError> {
        parse_minimum_node(&self.node).ok_or_else(|| {
            OpenSpecRuntimeError::Manifest(format!(
                "Managed OpenSpec manifest has an unsupported Node requirement: {}",
                self.node
            ))
        })
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }
}

pub fn read_runtime_manifest(
    resource_dir: &Path,
) -> Result<OpenSpecBundleManifest, OpenSpecRuntimeError> {
    read_runtime_manifest_file(&resource_dir.join("openspec/openspec-bundle.json"))
}

pub fn read_runtime_manifest_file(
    manifest_path: &Path,
) -> Result<OpenSpecBundleManifest, OpenSpecRuntimeError> {
    let bytes = fs::read(&manifest_path).map_err(|error| {
        OpenSpecRuntimeError::Manifest(format!(
            "Managed OpenSpec manifest unavailable at {}: {error}",
            manifest_path.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    let mut manifest =
        serde_json::from_slice::<OpenSpecBundleManifest>(&bytes).map_err(|error| {
            OpenSpecRuntimeError::Manifest(format!(
                "Managed OpenSpec manifest is invalid at {}: {error}",
                manifest_path.display()
            ))
            .with_cause(ErrorInput::source(error))
        })?;
    manifest.digest = format!("sha256:{:x}", Sha256::digest(&bytes));
    validate_runtime_manifest(&manifest)?;
    Ok(manifest)
}

pub(super) fn resolve_resource_cli_path(
    resource_dir: &Path,
    manifest: &OpenSpecBundleManifest,
) -> Result<PathBuf, OpenSpecRuntimeError> {
    if !resource_dir.is_absolute() {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec resource directory must be absolute".into(),
        ));
    }
    let resource_root = resource_dir.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Managed OpenSpec resource root is unreadable at {}: {error}",
            resource_dir.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    let package_path = resource_dir.join("openspec/package");
    if fs::symlink_metadata(&package_path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(package_path));
    }
    let package_root = package_path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Managed OpenSpec package root is unreadable at {}: {error}",
            package_path.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    if !package_root.is_dir() {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec package root is not a directory".into(),
        ));
    }
    let cli_path = resource_dir.join(&manifest.cli_entry);
    if !cli_path.is_file() {
        return Err(OpenSpecRuntimeError::CliUnavailable(cli_path));
    }
    let cli_path = cli_path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::CliUnavailable(cli_path.clone()).with_cause(ErrorInput::from(error))
    })?;
    if !cli_path.starts_with(&resource_root) || !cli_path.starts_with(&package_root) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(cli_path));
    }
    if !cli_path.is_file() {
        return Err(OpenSpecRuntimeError::CliUnavailable(cli_path));
    }
    Ok(cli_path)
}

pub fn verify_runtime_files(
    resource_dir: &Path,
    manifest: &OpenSpecBundleManifest,
) -> Result<PathBuf, OpenSpecRuntimeError> {
    let runtime_root = resource_dir.join("openspec");
    let duplicate_package = runtime_root.join("node_modules").join(OPENSPEC_PACKAGE);
    let package_manager_bin = runtime_root.join("node_modules/.bin");
    for (path, message) in [
        (
            duplicate_package,
            "Managed OpenSpec runtime contains a sibling flat package",
        ),
        (
            package_manager_bin,
            "Managed OpenSpec runtime contains package-manager bin links",
        ),
    ] {
        match fs::symlink_metadata(&path) {
            Ok(_) => return Err(OpenSpecRuntimeError::Manifest(message.into())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(ErrorInput::from(error)));
            }
        }
    }
    let cli_path = resolve_resource_cli_path(resource_dir, manifest)?;
    verify_file_digest(
        &runtime_root.join("package/package.json"),
        &manifest.package_digest,
        "package",
    )?;
    verify_package_identity(&runtime_root.join("package/package.json"), manifest)?;
    verify_file_digest(&cli_path, &manifest.cli_digest, "CLI")?;
    verify_runtime_tree(
        &runtime_root.join("package"),
        &runtime_root.join("node_modules"),
        &manifest.runtime_tree_digest,
    )?;
    Ok(cli_path)
}

fn verify_package_identity(
    path: &Path,
    manifest: &OpenSpecBundleManifest,
) -> Result<(), OpenSpecRuntimeError> {
    let bytes = fs::read(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Managed OpenSpec package identity is unreadable at {}: {error}",
            path.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    let package: OpenSpecPackageIdentity = serde_json::from_slice(&bytes).map_err(|error| {
        OpenSpecRuntimeError::Manifest(format!(
            "Managed OpenSpec package identity is invalid at {}: {error}",
            path.display()
        ))
        .with_cause(ErrorInput::source(error))
    })?;
    if package.name != manifest.package
        || package.version != manifest.version
        || package.engines.node != manifest.node
    {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest disagrees with its package identity".into(),
        ));
    }
    Ok(())
}

pub fn verify_runtime_tree(
    package_root: &Path,
    dependencies_root: &Path,
    expected: &str,
) -> Result<(), OpenSpecRuntimeError> {
    let actual = digest_runtime_tree(package_root, dependencies_root)?;
    if actual != expected {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec runtime tree digest mismatch".into(),
        ));
    }
    Ok(())
}

pub fn digest_runtime_tree(
    package_root: &Path,
    dependencies_root: &Path,
) -> Result<String, OpenSpecRuntimeError> {
    let mut files = Vec::<(String, PathBuf)>::new();
    collect_tree(package_root, "package", &mut files)?;
    collect_tree(dependencies_root, "node_modules", &mut files)?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let mut digest = Sha256::new();
    digest.update(b"sdable-openspec-runtime-tree-v1\0");
    for (relative, path) in files {
        let bytes = fs::read(&path).map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "Managed OpenSpec runtime file is unreadable at {}: {error}",
                path.display()
            ))
            .with_cause(ErrorInput::from(error))
        })?;
        digest.update(relative.as_bytes());
        digest.update(b"\0");
        digest.update(bytes);
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

fn collect_tree(
    directory: &Path,
    prefix: &str,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<(), OpenSpecRuntimeError> {
    let metadata = fs::symlink_metadata(directory).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Managed OpenSpec runtime tree is unreadable at {}: {error}",
            directory.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(OpenSpecRuntimeError::Manifest(format!(
            "Managed OpenSpec runtime tree is not a regular directory: {}",
            directory.display()
        )));
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "Managed OpenSpec runtime tree is unreadable at {}: {error}",
                directory.display()
            ))
            .with_cause(ErrorInput::from(error))
        })?
        .collect::<Result<Vec<_>, io::Error>>()
        .map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(format!(
                "Managed OpenSpec runtime tree entries are unreadable at {}: {error}",
                directory.display()
            ))
            .with_cause(ErrorInput::from(error))
        })?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if prefix == "package" && entry.file_name() == "openspec-bundle.json" {
            continue;
        }
        let file_type = entry.file_type().map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string()).with_cause(ErrorInput::from(error))
        })?;
        let path = entry.path();
        let relative = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        if file_type.is_dir() {
            collect_tree(&path, &relative, files)?;
        } else if file_type.is_file() {
            files.push((relative, path));
        } else {
            return Err(OpenSpecRuntimeError::Manifest(format!(
                "Managed OpenSpec runtime tree contains an unsupported entry: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn verify_file_digest(
    path: &Path,
    expected: &str,
    label: &str,
) -> Result<(), OpenSpecRuntimeError> {
    let bytes = fs::read(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Managed OpenSpec {label} is unreadable at {}: {error}",
            path.display()
        ))
        .with_cause(ErrorInput::from(error))
    })?;
    let actual = format!("sha256:{:x}", Sha256::digest(bytes));
    if actual != expected {
        return Err(OpenSpecRuntimeError::Manifest(format!(
            "Managed OpenSpec {label} digest mismatch at {}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_runtime_manifest(
    manifest: &OpenSpecBundleManifest,
) -> Result<(), OpenSpecRuntimeError> {
    if manifest.package != OPENSPEC_PACKAGE || !valid_manifest_version(&manifest.version) {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest has an unexpected package identity or empty version".into(),
        ));
    }
    if !valid_sha512_integrity(&manifest.integrity) {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest has no package integrity".into(),
        ));
    }
    if manifest.workflow_profile != "core" {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest has an unsupported workflow profile".into(),
        ));
    }
    if !valid_sha256_digest(&manifest.cli_digest)
        || !valid_sha256_digest(&manifest.package_digest)
        || !valid_sha256_digest(&manifest.runtime_tree_digest)
    {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest has incomplete runtime file identity".into(),
        ));
    }
    manifest.minimum_node_version()?;
    let cli_entry = manifest.cli_entry.to_string_lossy();
    let relative_cli = cli_entry.strip_prefix("openspec/package/").ok_or_else(|| {
        OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest CLI entry must stay inside its package".into(),
        )
    })?;
    if cli_entry.contains('\\')
        || relative_cli
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(OpenSpecRuntimeError::Manifest(
            "Managed OpenSpec manifest CLI entry must stay inside its package".into(),
        ));
    }
    Ok(())
}

fn valid_sha256_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    })
}

fn valid_manifest_version(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn valid_sha512_integrity(value: &str) -> bool {
    let Some(encoded) = value.strip_prefix("sha512-") else {
        return false;
    };
    if encoded.len() < 25 {
        return false;
    }
    let body = encoded.trim_end_matches('=');
    encoded.len() - body.len() <= 2
        && !body.is_empty()
        && body
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
}

fn parse_minimum_node(value: &str) -> Option<(u64, u64, u64)> {
    let version = value.strip_prefix(">=")?;
    let mut parts = version.split('.');
    let major = parse_version_component(parts.next()?)?;
    let minor = parse_version_component(parts.next()?)?;
    let patch = parse_version_component(parts.next()?)?;
    (parts.next().is_none()).then_some((major, minor, patch))
}

fn parse_version_component(value: &str) -> Option<u64> {
    const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    value
        .parse::<u64>()
        .ok()
        .filter(|value| *value <= MAX_SAFE_INTEGER)
}
