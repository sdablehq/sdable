use super::PreviewBundleId;
sdable_core::module_failure!(pub(super) MaterialsFailure, "previewBundleMaterialsInvalid");
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BundleMaterials {
    schema_version: u32,
    id: String,
    entry: String,
    required_files: Vec<String>,
}

pub(super) fn validate(
    directory: &Path,
    id: PreviewBundleId,
    entry: &str,
) -> Result<(), MaterialsFailure> {
    let bytes = fs::read(directory.join("bundle-materials.json")).map_err(|error| {
        sdable_core::error::ErrorInput::from(error)
            .context("Preview Bundle materials declaration is unavailable")
    })?;
    let material: BundleMaterials = serde_json::from_slice(&bytes).map_err(|error| {
        sdable_core::error::ErrorInput::from(error)
            .context("Preview Bundle materials declaration is invalid")
    })?;
    if material.schema_version != 1 {
        return Err("Preview Bundle materials declaration version is incompatible".into());
    }
    if material.id != id.as_str() || material.entry != entry {
        return Err(
            "Preview Bundle materials identity or entry does not match its signed identity".into(),
        );
    }
    let mut paths = BTreeSet::new();
    for file in &material.required_files {
        if !safe_path(file) || !paths.insert(file.as_str()) {
            return Err("Preview Bundle materials contain an invalid or duplicate path".into());
        }
        let metadata = fs::symlink_metadata(directory.join(file)).map_err(|error| {
            sdable_core::error::ErrorInput::from(error).context(format!(
                "Preview Bundle required material is missing: {file}"
            ))
        })?;
        if !metadata.is_file() || native_filesystem::is_link(&metadata) {
            return Err(MaterialsFailure::message(format!(
                "Preview Bundle required material is not a file: {file}"
            )));
        }
    }
    if !safe_path(entry) || !paths.contains(entry) {
        return Err("Preview Bundle materials omit their declared entry".into());
    }
    Ok(())
}

fn safe_path(value: &str) -> bool {
    !value.is_empty()
        && !value.contains('\\')
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && Path::new(value)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests;
