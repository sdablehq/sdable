use super::{EvidenceError, EvidenceKind, hash};
use crate::error::ErrorInput;
#[cfg(test)]
use serde_json::Value;
use std::{fs, path::Path};

const PREFIX: &str = "sdable-image-v1:";

fn reference(content: &str) -> Result<(&str, &Path), String> {
    let (digest, path) = content
        .strip_prefix(PREFIX)
        .and_then(|value| value.split_once(':'))
        .ok_or("Invalid image resource reference")?;
    if digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Invalid image resource digest".into());
    }
    let path = Path::new(path);
    if !path.is_absolute()
        || path.file_name().and_then(|name| name.to_str()) != Some(&format!("{digest}.image"))
    {
        return Err("Image reference is outside its content-addressed resource path".into());
    }
    Ok((digest, path))
}

pub fn content_hash(kind: EvidenceKind, content: &str) -> Result<String, EvidenceError> {
    if kind == EvidenceKind::Image && content.starts_with("sdable-image-") {
        reference(content)
            .map(|(digest, _)| format!("sha256:{digest}"))
            .map_err(EvidenceError::Persistence)
    } else {
        Ok(hash(content))
    }
}

pub fn retain(directory: &Path, original: &str) -> Result<String, ErrorInput> {
    if !original.starts_with("data:image/") || !original.contains(";base64,") {
        return Err(EvidenceError::InvalidImageDataUri.into_admission_input());
    }
    fs::create_dir_all(directory).map_err(ErrorInput::source)?;
    let digest = hash(original);
    let path = directory.join(format!("{}.image", digest.trim_start_matches("sha256:")));
    if path.exists() {
        if fs::read_to_string(&path).map_err(ErrorInput::source)? != original {
            return Err("Immutable image resource digest collision or corruption".into());
        }
    } else {
        let temporary = directory.join(format!(
            ".image-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(ErrorInput::source)?
                .as_nanos()
        ));
        durable_write(&temporary, original.as_bytes())?;
        let publication = fs::hard_link(&temporary, &path);
        let _ = fs::remove_file(&temporary);
        if let Err(error) = publication {
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(ErrorInput::source(error));
            }
            if fs::read_to_string(&path).map_err(ErrorInput::source)? != original {
                return Err("Immutable image resource digest collision or corruption".into());
            }
        }
    }

    sync_directory(directory)?;
    Ok(format!(
        "{PREFIX}{}:{}",
        digest.trim_start_matches("sha256:"),
        path.display()
    ))
}

pub fn read_from(directory: &Path, reference: &str) -> Result<String, ErrorInput> {
    let (_, path) = self::reference(reference).map_err(ErrorInput::message)?;
    let path = fs::canonicalize(path)
        .map_err(|error| ErrorInput::source(error).context("Image original unavailable"))?;
    let root = fs::canonicalize(directory).map_err(ErrorInput::source)?;
    if path.parent() != Some(root.as_path()) {
        return Err("Image reference is outside the authorized resource directory".into());
    }
    read(reference)
}

pub fn read(reference: &str) -> Result<String, ErrorInput> {
    let (digest, path) = self::reference(reference).map_err(ErrorInput::message)?;
    let original = fs::read_to_string(path)
        .map_err(|error| ErrorInput::source(error).context("Image original unavailable"))?;
    if hash(&original) != format!("sha256:{digest}") {
        return Err("Image original digest mismatch".into());
    }
    if !original.starts_with("data:image/") || !original.contains(";base64,") {
        return Err("Image Evidence has no supported original data URI".into());
    }
    Ok(original)
}

#[cfg(test)]
fn upgrade_value(value: &mut Value, directory: &Path) -> Result<usize, String> {
    let mut changed = 0;
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("image") {
                if let Some(original) = object
                    .get("content")
                    .and_then(Value::as_str)
                    .filter(|value| value.starts_with("data:image/"))
                {
                    let reference = retain(directory, original)
                        .map_err(|error| error.as_error().to_string())?;
                    if object.contains_key("contentSummary") {
                        object.insert(
                            "contentSummary".into(),
                            Value::String("Original image resource".into()),
                        );
                    }
                    object.insert("content".into(), Value::String(reference));
                    changed += 1;
                }
            }
            for value in object.values_mut() {
                changed += upgrade_value(value, directory)?;
            }
        }
        Value::Array(values) => {
            for value in values {
                changed += upgrade_value(value, directory)?;
            }
        }
        _ => {}
    }
    Ok(changed)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
fn upgrade_ledgers(paths: &[std::path::PathBuf], directory: &Path) -> Result<(), String> {
    let staging = directory.join("inline-upgrade-v1");
    let marker = staging.join("prepared.json");
    if !marker.exists() {
        let mut changes = Vec::new();
        for path in paths {
            let original = match fs::read(path) {
                Ok(value) => value,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.to_string()),
            };
            let mut value: Value = serde_json::from_slice(&original).map_err(|e| e.to_string())?;
            if upgrade_value(&mut value, directory)? > 0 {
                changes.push((
                    path,
                    original,
                    serde_json::to_vec(&value).map_err(|e| e.to_string())?,
                ));
            }
        }
        if changes.is_empty() {
            if staging.exists() {
                fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        for (index, (_, original, upgraded)) in changes.iter().enumerate() {
            durable_write(&staging.join(format!("{index}.original")), original)
                .map_err(|error| error.as_error().to_string())?;
            durable_write(&staging.join(format!("{index}.next")), upgraded)
                .map_err(|error| error.as_error().to_string())?;
        }
        let destinations: Vec<_> = changes.iter().map(|(path, _, _)| path).collect();
        let marker_next = staging.join("prepared.next");
        durable_write(
            &marker_next,
            &serde_json::to_vec(&destinations).map_err(|e| e.to_string())?,
        )
        .map_err(|error| error.as_error().to_string())?;
        fs::rename(marker_next, &marker).map_err(|e| e.to_string())?;
        sync_directory(&staging).map_err(|error| error.as_error().to_string())?;
    }
    let destinations: Vec<std::path::PathBuf> =
        serde_json::from_slice(&fs::read(&marker).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if destinations.iter().any(|path| !paths.contains(path)) {
        return Err("Image upgrade destination is outside the authorized ledgers".into());
    }
    for (index, destination) in destinations.iter().enumerate() {
        let upgraded =
            fs::read(staging.join(format!("{index}.next"))).map_err(|e| e.to_string())?;
        let temporary = destination.with_extension("image-upgrade.tmp");
        durable_write(&temporary, &upgraded).map_err(|error| error.as_error().to_string())?;
        fs::rename(&temporary, destination).map_err(|e| e.to_string())?;
        sync_directory(destination.parent().ok_or("Upgrade ledger has no parent")?)
            .map_err(|error| error.as_error().to_string())?;
    }
    fs::remove_file(marker).map_err(|e| e.to_string())?;
    sync_directory(&staging).map_err(|error| error.as_error().to_string())?;
    fs::remove_dir_all(staging).map_err(|e| e.to_string())?;
    Ok(())
}

fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    fs::File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(ErrorInput::source)
}

fn durable_write(path: &Path, bytes: &[u8]) -> Result<(), ErrorInput> {
    use std::io::Write;
    let mut file = fs::File::create(path).map_err(ErrorInput::source)?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(ErrorInput::source)
}

#[cfg(test)]
mod upgrade_tests;

#[cfg(test)]
mod loading_tests;

pub(crate) fn collect_references(
    db: &rusqlite::Connection,
    table: &'static str,
    payload: &'static str,
    project: Option<&crate::ProjectId>,
    excluded_change: &crate::authority::ChangeId,
    result: &mut std::collections::BTreeSet<String>,
) -> Result<(), ErrorInput> {
    let owner = if project.is_some() {
        "AND record.project_id=?3"
    } else {
        ""
    };
    let mut statement = db.prepare(&format!(
        "SELECT DISTINCT item.atom FROM {table} record, json_tree(record.{payload}) item
         WHERE (record.change_id IS NULL OR record.change_id<>?1)
           AND item.type='text' AND instr(item.atom,?2)=1 {owner}",
    ))?;
    let rows = statement.query_map(
        rusqlite::params_from_iter(
            [excluded_change.as_str(), PREFIX]
                .into_iter()
                .chain(project.map(crate::ProjectId::as_str)),
        ),
        |row| row.get::<_, String>(0),
    )?;
    for row in rows {
        result.insert(row?);
    }
    Ok(())
}
