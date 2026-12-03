use sdable_core::error::ErrorInput;
use serde::Deserialize;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    layout_version: u32,
    entrypoint: PathBuf,
}

#[cfg(target_os = "macos")]
#[path = "codex_app_macos.rs"]
mod macos;

fn discovery_failure(error: ErrorInput) -> ErrorInput {
    sdable_core::error::ErrorScope::named("refresh_agent_availability")
        .capture(error)
        .into()
}

pub(super) fn executable() -> Result<PathBuf, ErrorInput> {
    let result = || -> Result<PathBuf, ErrorInput> {
        #[cfg(target_os = "macos")]
        return executable_in(&macos::application_path()?);
        #[cfg(not(target_os = "macos"))]
        Err("Codex App runtime discovery is only supported on macOS".into())
    };
    result().map_err(discovery_failure)
}

fn find_package_manifest(app: &Path) -> Result<PathBuf, ErrorInput> {
    let canonical_app = app.canonicalize().map_err(|error| {
        let detail = format!("Codex App is unavailable: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    let resources = app.join("Contents/Resources");
    let canonical_resources = resources.canonicalize().map_err(|error| {
        let detail = format!(
            "Codex App resources are unavailable at {}: {error}",
            resources.display()
        );
        ErrorInput::from(error).context(detail)
    })?;
    if !canonical_resources.starts_with(&canonical_app) {
        return Err("Codex App resources escape the selected application".into());
    }
    let mut pending = vec![resources.clone()];
    let mut found = Vec::new();
    while let Some(directory) = pending.pop() {
        let manifest = directory.join("codex-package.json");
        match fs::symlink_metadata(&manifest) {
            Ok(metadata) => {
                if !metadata.is_file() {
                    return Err(sdable_core::error::ErrorInput::message(format!(
                        "Codex App package metadata is not a regular file at {}",
                        manifest.display()
                    )));
                }
                found.push(manifest);
                continue;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                let detail = format!(
                    "Codex App package discovery failed at {}: {error}",
                    manifest.display()
                );
                return Err(ErrorInput::from(error).context(detail));
            }
        }
        for entry in fs::read_dir(&directory).map_err(|error| {
            let detail = format!(
                "Codex App package discovery failed at {}: {error}",
                directory.display()
            );
            ErrorInput::from(error).context(detail)
        })? {
            let entry = entry.map_err(|error| {
                let detail = format!("Codex App package discovery failed: {error}");
                ErrorInput::from(error).context(detail)
            })?;
            if entry.file_type().map_err(ErrorInput::from)?.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    match found.len() {
        0 => Err(sdable_core::error::ErrorInput::message(format!(
            "Codex App package declaration was not found under {}",
            resources.display()
        ))),
        1 => Ok(found.remove(0)),
        count => Err(sdable_core::error::ErrorInput::message(format!(
            "Codex App has {count} package declarations under {}; cannot choose an entrypoint",
            resources.display()
        ))),
    }
}

pub(crate) fn executable_in(app: &Path) -> Result<PathBuf, ErrorInput> {
    let result = || -> Result<PathBuf, ErrorInput> {
        let manifest = find_package_manifest(app)?;
        let package = manifest.parent().expect("discovered package has a parent");
        let source = fs::read(&manifest).map_err(|error| {
            let detail = format!(
                "Codex App package metadata is unavailable at {}: {error}",
                manifest.display()
            );
            ErrorInput::from(error).context(detail)
        })?;
        let metadata: Package = serde_json::from_slice(&source).map_err(|error| {
            let detail = format!(
                "Codex App package metadata is invalid at {}: {error}",
                manifest.display()
            );
            ErrorInput::from(error).context(detail)
        })?;
        if metadata.layout_version != 1 {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Codex App package layout {} is unsupported at {}",
                metadata.layout_version,
                manifest.display()
            )));
        }
        if metadata.entrypoint.as_os_str().is_empty()
            || !metadata
                .entrypoint
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Codex App entrypoint must be a non-empty package-relative path at {}",
                manifest.display()
            )));
        }
        let entrypoint = package.join(metadata.entrypoint);
        let canonical_package = package.canonicalize().map_err(|error| {
            let detail = format!(
                "Codex App package is unavailable at {}: {error}",
                package.display()
            );
            ErrorInput::from(error).context(detail)
        })?;
        let canonical_app = app.canonicalize().map_err(ErrorInput::from)?;
        if !canonical_package.starts_with(&canonical_app) {
            return Err("Codex App package escapes the selected application".into());
        }
        let canonical_entrypoint = entrypoint.canonicalize().map_err(|error| {
            let detail = format!(
                "Codex App entrypoint is unavailable at {}: {error}",
                entrypoint.display()
            );
            ErrorInput::from(error).context(detail)
        })?;
        if !canonical_entrypoint.starts_with(&canonical_package) {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Codex App entrypoint escapes its package at {}",
                entrypoint.display()
            )));
        }
        if !canonical_entrypoint.is_file() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Codex App entrypoint is not a file at {}",
                entrypoint.display()
            )));
        }
        Ok(entrypoint)
    };
    result().map_err(discovery_failure)
}

#[cfg(all(test, unix))]
mod tests;
