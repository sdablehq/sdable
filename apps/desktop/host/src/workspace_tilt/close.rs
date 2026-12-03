use super::*;
use sdable_core::{ProjectId, authority::AttemptId, error::ErrorScope};

pub(super) fn outcome(pending: bool, errors: Vec<ErrorInput>) -> Result<bool, ErrorInput> {
    let mut errors = errors.into_iter();
    if let Some(primary) = errors.next() {
        let mut primary = ErrorScope::named("previewResourceManagementFailed").capture(primary);
        for handling in errors {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
        }
        Err(primary.into())
    } else {
        Ok(!pending)
    }
}

fn frozen_spec(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    path: &Path,
    store: &ownership::Store,
) -> Result<Option<RunSpec>, ErrorInput> {
    let owner = store.verified_snapshot().map_err(ErrorInput::from)?.value;
    if owner.attempt_id != attempt.as_str() || store.path() != path {
        return Err("Tilt ownership scope mismatch; close refused".into());
    }
    let directory = owner.tiltfile.parent().ok_or("Invalid Tilt generation")?;
    if directory.parent() != path.parent() {
        return Err("Tilt generation is outside its Attempt scope".into());
    }
    if owner.phase == ownership::Phase::Stopped {
        return Ok(None);
    }
    let spec: RunSpec =
        serde_json::from_slice(&fs::read(directory.join("run.json")).map_err(ErrorInput::from)?)
            .map_err(ErrorInput::from)?;
    if spec.runtime_root != root
        || spec.directory != directory
        || spec.bindings.is_empty()
        || spec.bindings.iter().any(|binding| {
            &binding.project_id != project
                || &binding.attempt_id != attempt
                || binding.worktree_path != spec.preparation.workspace
                || binding.orchestration_directory.as_deref() != Some(directory)
        })
    {
        return Err("Frozen Tilt generation does not match this Attempt scope".into());
    }
    Ok(Some(spec))
}

pub(crate) fn close_attempt(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    mode: CloseMode,
) -> Result<bool, ErrorInput> {
    (|| {
        let path = root
            .join("tilt")
            .join(attempt_scope(project, attempt))
            .join("owner.json");
        let selected = {
            let Some(sessions) = shutdown::sessions_for_close(mode)? else {
                return Ok(false);
            };
            if let Some(session) = sessions.get(attempt.as_str()) {
                let spec = frozen_spec(root, project, attempt, &path, &session.owner)?
                    .ok_or("Live Tilt Session has a stopped owner")?;
                if spec.directory != session.directory {
                    return Err("Live Tilt Session belongs to a different generation".into());
                }
                Some(spec)
            } else {
                None
            }
        };
        let Some(spec) = selected else {
            match fs::symlink_metadata(path.parent().ok_or("Invalid Tilt scope")?) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(true),
                Err(error) => return Err(error.into()),
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
                Ok(_) => return Err("Tilt scope is not an owned directory".into()),
            }
            match fs::symlink_metadata(&path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    ownership::cleanup_unpublished(&path, root)?;
                    return Ok(true);
                }
                Err(error) => return Err(error.into()),
                Ok(_) => {}
            }
            let store = ownership::open(&path, root)?;
            return match frozen_spec(root, project, attempt, &path, &store)? {
                None => Ok(true),
                Some(spec) => ownership::recover_mode(&spec, &store, mode),
            };
        };
        let mut errors = Vec::new();
        let mut pending = false;
        for binding in spec.bindings.iter().rev() {
            match shutdown::stop_resource_mode_blocking(binding, mode) {
                Ok(closed) => pending |= !closed,
                Err(error) => errors.push(error),
            }
        }
        let tail = (|| {
            let Some(mut sessions) = shutdown::sessions_for_close(mode)? else {
                return Ok(false);
            };
            let Some(session) = sessions.get_mut(attempt.as_str()) else {
                return Ok(true);
            };
            if session.directory != spec.directory || session.owner.path() != path {
                return Err("Tilt generation changed during close".into());
            }
            if !shutdown::close_child(session, mode)? {
                return Ok(false);
            }
            if pending || !errors.is_empty() {
                return Ok(true);
            }
            ownership::stopped(&session.owner)?;
            sessions.remove(attempt.as_str());
            Ok(true)
        })();
        match tail {
            Ok(closed) => pending |= !closed,
            Err(error) => errors.push(error),
        }
        outcome(pending, errors)
    })()
    .map_err(|error| {
        sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
            .capture(error)
            .into()
    })
}

#[cfg(test)]
mod tests;
