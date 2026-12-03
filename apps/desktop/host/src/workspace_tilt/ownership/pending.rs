use sdable_core::error::ErrorInput;
use serde::Deserialize;
use std::{collections::HashSet, fs, io::ErrorKind, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    schema_version: u32,
    plan_id: String,
    status: String,
    entries: Vec<Entry>,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    relative_path: String,
    instance_key: String,
    kind: String,
    action: Option<String>,
    source_digest: String,
    backup_name: String,
    candidate_digest: String,
    candidate_base64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Step {
    relative_path: String,
    kind: String,
    step: FormatStep,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormatStep {
    id: String,
    from: serde_json::Value,
    to: serde_json::Value,
    checksum: String,
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn regular_directory(path: &Path) -> Result<Option<()>, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(Some(())),
        Ok(_) => Err(sdable_core::error::ErrorInput::message(format!(
            "Preview storage upgrade directory is redirected: {}",
            path.display()
        ))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ErrorInput::from(error)),
    }
}

fn valid_entry(entry: &Entry) -> bool {
    if !digest(&entry.source_digest)
        || !digest(&entry.candidate_digest)
        || entry
            .backup_name
            .strip_suffix(".legacy.json")
            .is_none_or(|s| !digest(s))
    {
        return false;
    }
    let _ = &entry.candidate_base64;
    safe_relative_path(&entry.relative_path)
        && nonempty(&entry.instance_key)
        && nonempty(&entry.kind)
        && entry.action.as_deref().is_none_or(nonempty)
}

fn nonempty(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}

fn safe_relative_path(value: &str) -> bool {
    !value.starts_with('/')
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

fn version_scalar(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => nonempty(value),
        serde_json::Value::Number(value) => {
            value.as_u64().is_some_and(|v| v <= 9_007_199_254_740_991)
        }
        _ => false,
    }
}

fn valid_steps(receipt: &Receipt) -> bool {
    if receipt.entries.is_empty() || receipt.steps.len() != receipt.entries.len() {
        return false;
    }
    let mut paths = HashSet::new();
    if !receipt
        .entries
        .iter()
        .all(|entry| paths.insert(entry.relative_path.as_str()))
    {
        return false;
    }
    let mut expected = receipt.entries.iter().collect::<Vec<_>>();
    expected.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    receipt.steps.iter().zip(expected).all(|(step, entry)| {
        step.relative_path == entry.relative_path
            && step.kind == entry.kind
            && nonempty(&step.step.id)
            && version_scalar(&step.step.from)
            && version_scalar(&step.step.to)
            && digest(&step.step.checksum)
    })
}

pub(super) fn require_tilt_ready(root: &Path, target: &Path) -> Result<(), ErrorInput> {
    let relative = target
        .strip_prefix(root)
        .map_err(|error| ErrorInput::source(error).context("Tilt owner is outside runtimeRoot"))?;
    let relative = relative
        .to_str()
        .ok_or("Tilt owner path is not UTF-8")?
        .replace('\\', "/");
    let upgrades = root.join("storage-upgrades");
    if regular_directory(&upgrades)?.is_none() {
        return Ok(());
    }
    let mut pending = false;
    for directory in fs::read_dir(&upgrades).map_err(ErrorInput::from)? {
        let directory = directory.map_err(ErrorInput::from)?;
        let path = directory.path();
        regular_directory(&path)?.ok_or("Preview storage upgrade directory disappeared")?;
        let name = directory.file_name();
        let name = name
            .to_str()
            .ok_or("Unknown Preview storage upgrade identity")?;
        if !digest(name) {
            return Err("Unknown Preview storage upgrade identity".into());
        }
        let receipt_path = path.join("receipt.json");
        let meta = match fs::symlink_metadata(&receipt_path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(ErrorInput::from(error)),
        };
        if !meta.is_file() {
            return Err("Preview storage upgrade receipt is redirected".into());
        }
        let bytes = fs::read(&receipt_path).map_err(ErrorInput::from)?;
        let receipt: Receipt = serde_json::from_slice(&bytes).map_err(|error| {
            ErrorInput::from(error).context("Unknown Preview storage upgrade receipt")
        })?;
        if receipt.schema_version != 1
            || receipt.plan_id != name
            || !matches!(receipt.status.as_str(), "pending" | "completed")
            || !receipt.entries.iter().all(valid_entry)
            || !valid_steps(&receipt)
        {
            return Err("Unknown Preview storage upgrade receipt".into());
        }
        if receipt.status == "pending" {
            if pending {
                return Err(
                    "Multiple unfinished Preview storage upgrades require maintenance".into(),
                );
            }
            pending = true;
            if receipt
                .entries
                .iter()
                .any(|entry| entry.relative_path == relative)
            {
                return Err("Preview storage upgrade is pending for this Tilt owner; resume the original maintenance request".into());
            }
        }
    }
    Ok(())
}
