use super::*;
use sdable_core::{
    authority::AttemptId, authority_storage::AuthorityRepository, error::ErrorInput,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const TERMINAL_DIRECTORY: &str = ".sdable/tmp/terminal";

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PreparedTerminalCapture {
    pub(super) capture_id: String,
    pub(super) output_path: String,
}

/// Reserves the unique log file for this Attempt before a verification command runs.
pub(super) fn prepare(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    request_key: &str,
) -> Result<PreparedTerminalCapture, ErrorInput> {
    let request_key = canonical_request_key(request_key)?;
    let runtime = load_bound_running_runtime(state, project, change)?;
    let attempt = runtime
        .attempt
        .as_ref()
        .ok_or_else(|| agents::tool_rejection("Terminal capture requires a bound Attempt"))?
        .id
        .clone();
    let source = registered_project_source(state, project)?;
    let workspace = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source, &runtime.change))?;
    let workspace_id = runtime
        .change
        .workspace
        .id
        .as_ref()
        .ok_or_else(|| agents::tool_rejection("Change has no Workspace identity"))?
        .clone();
    state.change.authority.write_owned(project, |repository| {
        prepare_registered(
            repository,
            project,
            &attempt,
            request_key,
            &workspace.path,
            workspace_id.as_str(),
        )
    })
}

pub(super) fn prepare_registered(
    repository: &mut AuthorityRepository,
    project: &ProjectId,
    attempt: &AttemptId,
    request_key: &str,
    workspace_root: &Path,
    workspace_id: &str,
) -> Result<PreparedTerminalCapture, ErrorInput> {
    let capture_id = capture_id(attempt, request_key);
    let registration = repository.reserve_terminal_capture(
        project,
        attempt,
        request_key,
        workspace_id,
        &capture_id,
    )?;
    let path = terminal_path(workspace_root, &registration.capture_id);
    if registration.ready {
        require_registered_file(workspace_root, &path)?;
    } else {
        allocate(workspace_root, &path)?;
        repository.mark_terminal_capture_ready(project, attempt, request_key)?;
    }
    Ok(PreparedTerminalCapture {
        capture_id: registration.capture_id,
        output_path: path.to_string_lossy().into_owned(),
    })
}

/// Reads a log file through its registration, so an unregistered or removed file never becomes Evidence.
pub(super) fn read(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    workspace_root: &Path,
    workspace_id: &str,
    capture_id: &str,
) -> Result<Vec<u8>, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        read_registered(
            repository,
            project,
            attempt,
            workspace_root,
            workspace_id,
            capture_id,
        )
    })
}

pub(super) fn read_registered(
    repository: &AuthorityRepository,
    project: &ProjectId,
    attempt: &AttemptId,
    workspace_root: &Path,
    workspace_id: &str,
    capture_id: &str,
) -> Result<Vec<u8>, ErrorInput> {
    let registration = repository
        .terminal_capture_by_id(project, attempt, capture_id)?
        .ok_or_else(|| {
            agents::tool_rejection("Terminal log is not registered in the current Attempt")
        })?;
    if !registration.ready {
        return Err(agents::tool_rejection(
            "Terminal log registration did not finish; request it again",
        ));
    }
    if registration.workspace_id != workspace_id {
        return Err(agents::tool_rejection(
            "Terminal log belongs to another Workspace",
        ));
    }
    let path = terminal_path(workspace_root, &registration.capture_id);
    read_registered_file(workspace_root, &path)
}

/// Removes only the files and registrations owned by one retired Attempt.
pub(super) fn release(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<(), ErrorInput> {
    let source = registered_project_source(state, project)?;
    state.change.authority.write_owned(project, |repository| {
        release_registered(repository, project, attempt, &source)
    })
}

pub(super) fn release_registered(
    repository: &mut AuthorityRepository,
    project: &ProjectId,
    attempt: &AttemptId,
    source: &Path,
) -> Result<(), ErrorInput> {
    let registrations = repository.terminal_captures_for_attempt(project, attempt)?;
    if registrations.is_empty() {
        return Ok(());
    }
    let mut removed = Vec::new();
    let mut failures = Vec::new();
    for registration in registrations {
        let path = match crate::git::workspace_path(source, &registration.workspace_id) {
            Ok(workspace) => terminal_path(&workspace, &registration.capture_id),
            Err(error) => {
                failures.push(ErrorInput::source(error));
                continue;
            }
        };
        match std::fs::remove_file(&path) {
            Ok(()) => removed.push(registration.capture_id),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                removed.push(registration.capture_id);
            }
            Err(error) => failures.push(ErrorInput::from(error).context(format!(
                "could not remove terminal log {}",
                registration.capture_id
            ))),
        }
    }
    if !removed.is_empty() {
        repository.remove_terminal_captures(project, attempt, &removed)?;
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined(
            "One or more terminal logs remain in cleanup",
            failures,
        ))
    }
}

fn capture_id(attempt: &AttemptId, request_key: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(b"terminal-capture|");
    digest.update(attempt.as_str().as_bytes());
    digest.update(b"|");
    digest.update(request_key.as_bytes());
    format!("{:x}", digest.finalize())
}

fn canonical_request_key(value: &str) -> Result<&str, ErrorInput> {
    if value.is_empty() || value.len() > 128 || value.trim() != value {
        return Err(agents::tool_rejection(
            "Terminal capture requires a canonical requestKey of at most 128 bytes",
        ));
    }
    Ok(value)
}

fn terminal_path(workspace: &Path, capture_id: &str) -> PathBuf {
    workspace
        .join(TERMINAL_DIRECTORY)
        .join(format!("{capture_id}.log"))
}

fn allocate(workspace: &Path, path: &Path) -> Result<(), ErrorInput> {
    let directory = path
        .parent()
        .ok_or_else(|| agents::tool_rejection("Terminal log has no staging directory"))?;
    std::fs::create_dir_all(directory).map_err(|error| {
        ErrorInput::from(error).context("could not prepare terminal log directory")
    })?;
    let root = std::fs::canonicalize(workspace).map_err(ErrorInput::source)?;
    let staging = std::fs::canonicalize(directory).map_err(ErrorInput::source)?;
    if !staging.starts_with(&root) {
        return Err(agents::tool_rejection(
            "Terminal log staging escapes the current Workspace",
        ));
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => {
            file.sync_all().map_err(ErrorInput::source)?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            require_regular_file(path)?;
            std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(|error| {
                    ErrorInput::from(error).context("registered terminal log is not writable")
                })?;
        }
        Err(error) => {
            return Err(ErrorInput::from(error).context("could not create terminal log"));
        }
    }
    Ok(())
}

fn require_registered_file(workspace: &Path, path: &Path) -> Result<(), ErrorInput> {
    require_regular_file(path)?;
    let root = std::fs::canonicalize(workspace).map_err(ErrorInput::source)?;
    let target = std::fs::canonicalize(path).map_err(|error| {
        ErrorInput::from(error).context("registered terminal log is unavailable")
    })?;
    if !target.starts_with(&root) {
        return Err(agents::tool_rejection(
            "Terminal log resolves outside the current Workspace",
        ));
    }
    Ok(())
}

fn read_registered_file(workspace: &Path, path: &Path) -> Result<Vec<u8>, ErrorInput> {
    require_registered_file(workspace, path)?;
    std::fs::read(path)
        .map_err(|error| ErrorInput::from(error).context("could not read registered terminal log"))
}

fn require_regular_file(path: &Path) -> Result<(), ErrorInput> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            agents::tool_rejection(
                "Registered terminal log is missing; request a new log with another requestKey",
            )
        } else {
            ErrorInput::from(error).context("registered terminal log is unavailable")
        }
    })?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(agents::tool_rejection(
            "Registered terminal log is not a regular file",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "terminal_capture/tests.rs"]
mod tests;
