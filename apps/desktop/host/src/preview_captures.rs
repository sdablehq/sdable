use crate::preview_capture_files::CaptureDirectory;
pub(crate) use crate::preview_capture_files::CreatedCapture;
use sdable_core::{
    ProjectId,
    authority::AttemptId,
    error::{ErrorInput, ErrorScope},
    runtime::{AttemptServiceBinding, PreviewCapture, RuntimeStore, ServiceId},
};
use std::{fs, path::Path};

const SCOPE: ErrorScope = ErrorScope::named("previewCaptureFailed");

fn directory(
    root: &Path,
    attempt: &AttemptId,
    service: &ServiceId,
) -> Result<CaptureDirectory, ErrorInput> {
    // Validate logical components before Windows encodes them for storage.
    for id in [attempt.as_str(), service.as_str()] {
        if id.is_empty() || matches!(id, "." | "..") || id.contains(['/', '\\', '\0']) {
            return Err("Invalid Preview capture owner".into());
        }
    }
    let run = sdable_core::runtime_instance::scoped_run_id(attempt.as_str(), service.as_str());
    CaptureDirectory::bind(root, "attempts", &native_filesystem::run_component(&run))
}

pub(crate) fn begin_create(
    root: &Path,
    binding: &AttemptServiceBinding,
) -> Result<CreatedCapture, ErrorInput> {
    owned(
        directory(root, &binding.attempt_id, &binding.service_id)
            .and_then(CaptureDirectory::begin_create),
    )
}

pub(crate) fn publish(created: &CreatedCapture) -> Result<(), ErrorInput> {
    owned(created.publish())
}

pub(crate) fn stage_delete(
    root: &Path,
    attempt: &AttemptId,
    service: &ServiceId,
    capture: &PreviewCapture,
) -> Result<(), ErrorInput> {
    owned(
        directory(root, attempt, service)
            .and_then(|dir| dir.stage_delete(&capture.id, &capture.file_path)),
    )
}

pub(crate) fn recover_scope(
    root: &Path,
    runtime: &RuntimeStore,
    project: &ProjectId,
    attempt: &AttemptId,
    service: &ServiceId,
) -> Result<(), ErrorInput> {
    owned(directory(root, attempt, service).and_then(|dir| {
        dir.recover(|id, path| {
            let Some(record) = runtime.capture(project, attempt, id) else {
                return Ok(false);
            };
            if &record.source_service_id != service {
                return Err("Capture pending file has another source scope".into());
            }
            if record.capture.file_path != path {
                return Err("Capture pending file does not match its formal record".into());
            }
            Ok(true)
        })
    }))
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
            let Some(run) = name.to_str().and_then(native_filesystem::run_identity) else {
                continue;
            };
            let (attempt, service) = run.rsplit_once("::").ok_or("Invalid capture owner")?;
            let service =
                ServiceId::parse(service).map_err(sdable_core::error::ErrorInput::message)?;
            let attempt = AttemptId::from(attempt.to_owned());
            recover_scope(root, runtime, project, &attempt, &service)?;
        }
        Ok(())
    })())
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
