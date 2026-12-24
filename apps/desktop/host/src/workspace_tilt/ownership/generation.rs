use super::*;
use sdable_core::{ProjectId, authority::AttemptId};

fn directory(owner: &Owner, path: &Path, attempt: &AttemptId) -> Result<PathBuf, ErrorInput> {
    let directory = owner.tiltfile.parent().ok_or("Invalid Tilt generation")?;
    if owner.attempt_id != attempt.as_str() || directory.parent() != path.parent() {
        return Err("Recorded Tilt generation does not belong to this Attempt scope".into());
    }
    Ok(directory.to_owned())
}

pub(crate) fn recorded_generation(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<Option<PathBuf>, ErrorInput> {
    (|| -> Result<Option<PathBuf>, ErrorInput> {
        let path = root
            .join("tilt")
            .join(super::super::removal::attempt_scope(project, attempt))
            .join("owner.json");
        pending::require_tilt_ready(root, &path)?;
        {
            let sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
            if let Some(session) = sessions.get(attempt.as_str()) {
                if session.owner.path() != path {
                    return Err("Live Tilt owner belongs to another Project scope".into());
                }
                let owner = session
                    .owner
                    .verified_snapshot()
                    .map_err(ErrorInput::from)?
                    .value;
                let current = directory(&owner, &path, attempt)?;
                if current != session.directory {
                    return Err("Live Tilt owner points to another generation".into());
                }
                return Ok(Some(current));
            }
        }
        recorded_observation(root, project, attempt)
            .map(|receipt| receipt.map(|receipt| receipt.directory))
    })()
    .map_err(|error| {
        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
            .capture(error)
            .into()
    })
}

pub(crate) fn active_generation(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<bool, ErrorInput> {
    (|| -> Result<bool, ErrorInput> {
        let path = root
            .join("tilt")
            .join(super::super::removal::attempt_scope(project, attempt))
            .join("owner.json");
        {
            let sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
            if let Some(session) = sessions.get(attempt.as_str()) {
                if session.owner.path() != path {
                    return Err("Live Tilt owner belongs to another Project scope".into());
                }
                return Ok(true);
            }
        }
        Ok(recorded_observation(root, project, attempt)?
            .is_some_and(|receipt| receipt.phase != Phase::Stopped))
    })()
    .map_err(|error| {
        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
            .capture(error)
            .into()
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace_tilt) struct RecordedObservation {
    pub directory: PathBuf,
    pub phase: Phase,
    pub pid: Option<u32>,
    #[cfg(windows)]
    pub job: Option<String>,
}

pub(in crate::workspace_tilt) fn recorded_observation(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<Option<RecordedObservation>, ErrorInput> {
    (|| -> Result<Option<RecordedObservation>, ErrorInput> {
        let path = root
            .join("tilt")
            .join(super::super::removal::attempt_scope(project, attempt))
            .join("owner.json");
        pending::require_tilt_ready(root, &path)?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("Recorded Tilt owner is not a regular file".into()),
        }
        let owner = read_current::<Owner>(&path, &identity_for(&path)?, validate)
            .map_err(ErrorInput::from)?
            .value;
        Ok(Some(RecordedObservation {
            directory: directory(&owner, &path, attempt)?,
            phase: owner.phase,
            pid: owner.pid,
            #[cfg(windows)]
            job: owner.job.map(|j| j.receipt),
        }))
    })()
    .map_err(|error| {
        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
            .capture(error)
            .into()
    })
}

#[cfg(test)]
mod tests;
