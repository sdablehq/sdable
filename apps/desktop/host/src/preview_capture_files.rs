use sdable_core::{
    ProjectId,
    authority::AttemptId,
    error::{ErrorInput, ErrorScope},
    runtime::{AttemptServiceBinding, PreviewCapture, RuntimeStore, ServiceId},
};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const PREFIX: &str = ".pending-capture-v1-";
const SCOPE: ErrorScope = ErrorScope::named("previewCaptureFailed");

pub(crate) struct CreatedCapture {
    pub(crate) id: String,
    pub(crate) created_at_ms: u64,
    pub(crate) staging_path: PathBuf,
    pub(crate) file_path: PathBuf,
}

impl CreatedCapture {
    pub(crate) fn publish(&self) -> Result<(), ErrorInput> {
        owned((|| {
            regular(&self.staging_path)?;
            File::open(&self.staging_path)?.sync_all()?;
            fs::hard_link(&self.staging_path, &self.file_path)?;
            sync_directory(self.file_path.parent().ok_or("Capture has no parent")?)
        })())
    }
}

pub(crate) fn begin_create(
    root: &Path,
    binding: &AttemptServiceBinding,
) -> Result<CreatedCapture, ErrorInput> {
    owned((|| {
        let directory = directory(root, &binding.attempt_id, &binding.service_id);
        validate_boundaries(root, &binding.attempt_id, &binding.service_id)?;
        fs::create_dir_all(&directory)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(ErrorInput::source)?;
        let id = format!("capture-{}-{}", now.as_nanos(), std::process::id());
        let staging_path = marker(&directory, &id)?;
        let file_path = directory.join(format!("{id}.png"));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging_path)?
            .sync_all()?;
        sync_directory(&directory)?;
        Ok(CreatedCapture {
            id,
            created_at_ms: now.as_millis() as u64,
            staging_path,
            file_path,
        })
    })())
}

pub(crate) fn stage_delete(
    root: &Path,
    attempt: &AttemptId,
    service: &ServiceId,
    capture: &PreviewCapture,
) -> Result<(), ErrorInput> {
    owned((|| {
        validate_boundaries(root, attempt, service)?;
        let directory = directory(root, attempt, service);
        let pending = marker(&directory, &capture.id)?;
        let source = directory.join(format!("{}.png", capture.id));
        if capture.file_path != source {
            return Err("Capture original is outside its owned file path".into());
        }
        match regular(&source) {
            Ok(_) => {}
            Err(error) if not_found(&error) => return Ok(()),
            Err(error) => return Err(error),
        }
        fs::hard_link(&source, &pending)?;
        sync_directory(&directory)
    })())
}

pub(crate) fn recover_scope(
    root: &Path,
    runtime: &RuntimeStore,
    project: &ProjectId,
    attempt: &AttemptId,
    service: &ServiceId,
) -> Result<(), ErrorInput> {
    owned((|| {
        let directory = directory(root, attempt, service);
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str().filter(|name| name.starts_with(PREFIX)) else {
                continue;
            };
            let id = name
                .strip_prefix(PREFIX)
                .and_then(|name| name.strip_suffix(".png"))
                .ok_or("Invalid Capture pending file")?;
            let pending = marker(&directory, id)?;
            validate_boundaries(root, attempt, service)?;
            let pending_identity = regular(&pending)?;
            let original = directory.join(format!("{id}.png"));
            let registered = runtime.capture(project, attempt, id);
            if registered
                .as_ref()
                .is_some_and(|record| &record.source_service_id != service)
            {
                return Err("Capture pending file has another source scope".into());
            }
            if registered
                .as_ref()
                .is_some_and(|record| record.capture.file_path != original)
            {
                return Err("Capture pending file does not match its formal record".into());
            }
            match regular(&original) {
                Ok(identity) => {
                    if identity != pending_identity {
                        return Err("Capture pending file does not own the original".into());
                    }
                    if registered.is_none() {
                        fs::remove_file(&original)?;
                        sync_directory(&directory)?;
                    }
                }
                Err(error) if not_found(&error) && registered.is_none() => {}
                Err(error) => return Err(error),
            }
            fs::remove_file(&pending)?;
            sync_directory(&directory)?;
        }
        Ok(())
    })())
}

pub(crate) fn recover_before_activation(
    root: &Path,
    runtime: &RuntimeStore,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    owned((|| {
        let attempts = root.join("attempts");
        let entries = match fs::read_dir(&attempts) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some((attempt, service)) = name.to_str().and_then(|name| name.rsplit_once("::"))
            else {
                continue;
            };
            let service =
                ServiceId::parse(service).map_err(sdable_core::error::ErrorInput::message)?;
            let attempt = AttemptId::from(attempt.to_owned());
            recover_scope(root, runtime, project, &attempt, &service)?;
        }
        Ok(())
    })())
}

fn directory(root: &Path, attempt: &AttemptId, service: &ServiceId) -> PathBuf {
    root.join("attempts")
        .join(format!("{}::{service}", attempt.as_str()))
        .join("captures")
}

fn marker(directory: &Path, id: &str) -> Result<PathBuf, ErrorInput> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("Invalid Capture file identity".into());
    }
    Ok(directory.join(format!("{PREFIX}{id}.png")))
}

fn validate_boundaries(
    root: &Path,
    attempt: &AttemptId,
    service: &ServiceId,
) -> Result<(), ErrorInput> {
    let directory = directory(root, attempt, service);
    for path in [
        root.to_owned(),
        root.join("attempts"),
        directory
            .parent()
            .ok_or("Capture has no instance")?
            .to_owned(),
        directory,
    ] {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => return Err("Capture directory is redirected or not a directory".into()),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

#[cfg(unix)]
fn regular(path: &Path) -> Result<(u64, u64), ErrorInput> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("Capture pending operation requires a regular file".into());
    }
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn regular(_: &Path) -> Result<(u64, u64), ErrorInput> {
    Err("Capture file operations require the supported Unix Host".into())
}

fn not_found(error: &ErrorInput) -> bool {
    error
        .find_source::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

fn sync_directory(directory: &Path) -> Result<(), ErrorInput> {
    File::open(directory)?.sync_all().map_err(ErrorInput::from)
}

fn owned<T>(result: Result<T, ErrorInput>) -> Result<T, ErrorInput> {
    result.map_err(|error| SCOPE.capture(error).into())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn test_capture(
    binding: &AttemptServiceBinding,
    capture: PreviewCapture,
) -> sdable_core::runtime::RegisteredPreviewCapture {
    sdable_core::runtime::RegisteredPreviewCapture {
        project_id: binding.project_id.clone(),
        change_id: binding.change_id.clone(),
        attempt_id: binding.attempt_id.clone(),
        source_service_id: binding.service_id.clone(),
        source_runtime_revision: None,
        source_runtime_basis_digest: None,
        source_bundle: None,
        capture,
    }
}
