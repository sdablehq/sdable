use super::*;

pub(super) fn matches_unborn_ref(observation: &GitObservation, reference: &str) -> bool {
    let Some(branch) = observation.branch.as_deref() else {
        return false;
    };
    reference == "HEAD" || reference == branch || reference == format!("refs/heads/{branch}")
}

pub(super) fn resolve_cleanup_path(path: &Path) -> Result<PathBuf, GitMaterialError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => path.canonicalize().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                GitMaterialError::ManagedPathOutsideRoot(path.to_path_buf())
            } else {
                cleanup_read_failure(error)
            }
        }),
        Ok(_) => path.canonicalize().map_err(cleanup_read_failure),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .ok_or_else(|| GitMaterialError::ManagedPathOutsideRoot(path.to_path_buf()))?;
            let name = path
                .file_name()
                .ok_or_else(|| GitMaterialError::ManagedPathOutsideRoot(path.to_path_buf()))?;
            Ok(resolve_cleanup_path(parent)?.join(name))
        }
        Err(error) => Err(cleanup_read_failure(error)),
    }
}

pub(super) fn cleanup_read_failure(error: std::io::Error) -> GitMaterialError {
    GitMaterialError::ReadFailed(error.to_string())
        .with_cause(sdable_core::error::ErrorInput::source(error))
}

const DEFINITION_GENERATION_PREFIX: &str = "definition-generation-";

pub(crate) fn definition_workspace_id(generation: &str) -> Result<String, GitMaterialError> {
    if generation.len() != 48
        || !generation
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(GitMaterialError::InvalidAttemptId(generation.to_owned()));
    }
    Ok(format!("{DEFINITION_GENERATION_PREFIX}{generation}"))
}

pub(super) fn definition_generation(id: &str) -> Result<Option<&str>, GitMaterialError> {
    let Some(generation) = id.strip_prefix(DEFINITION_GENERATION_PREFIX) else {
        return Ok(None);
    };
    if definition_workspace_id(generation)? != id {
        return Err(GitMaterialError::InvalidAttemptId(id.to_owned()));
    }
    Ok(Some(generation))
}

pub(super) fn workspace_boundaries(
    source: &Path,
    id: &str,
) -> Result<Vec<PathBuf>, GitMaterialError> {
    validate_attempt_id(id)?;
    let mut paths = vec![source.join(".sdable")];
    if let Some(generation) = definition_generation(id)? {
        paths.extend([
            source.join(".sdable/runtime"),
            source.join(".sdable/runtime/definition"),
            source.join(".sdable/runtime/definition").join(generation),
        ]);
    } else {
        paths.push(source.join(".sdable/worktree"));
    }
    Ok(paths)
}

pub(crate) fn workspace_path(
    source_path: &Path,
    workspace_id: &str,
) -> Result<PathBuf, GitMaterialError> {
    validate_attempt_id(workspace_id)?;
    if let Some(generation) = definition_generation(workspace_id)? {
        Ok(source_path
            .join(".sdable/runtime/definition")
            .join(generation)
            .join("workspace"))
    } else {
        Ok(source_path.join(".sdable/worktree").join(workspace_id))
    }
}

pub(crate) fn workspace_branch(workspace_id: &str) -> Result<String, GitMaterialError> {
    validate_attempt_id(workspace_id)?;
    Ok(managed_branch_name(workspace_id))
}

pub(super) fn is_sdable_owned(path: &Path) -> bool {
    path.components()
        .next()
        .is_some_and(|component| component == std::path::Component::Normal(".sdable".as_ref()))
}

pub(super) fn managed_branch_name(attempt_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let readable = attempt_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let mut digest = Sha256::new();
    digest.update(attempt_id.as_bytes());
    let suffix = format!("{:x}", digest.finalize());
    format!("sdable/{readable}-{}", &suffix[..12])
}

pub(super) fn safe_relative_path(path: &Path) -> Result<PathBuf, GitMaterialError> {
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(GitMaterialError::UnsafeMaterialPath(path.to_path_buf()));
    }
    Ok(path.to_path_buf())
}

pub(super) fn validate_attempt_id(attempt_id: &str) -> Result<(), GitMaterialError> {
    if attempt_id.is_empty()
        || attempt_id == "."
        || attempt_id == ".."
        || attempt_id.contains('/')
        || attempt_id.contains('\\')
        || attempt_id.chars().any(char::is_whitespace)
    {
        return Err(GitMaterialError::InvalidAttemptId(attempt_id.to_string()));
    }
    Ok(())
}

pub(super) fn command_failure(output: &std::process::Output) -> GitMaterialError {
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if message.contains("index.lock': File exists") && !message.contains("Permission denied") {
        return GitMaterialError::IndexLocked(message);
    }
    GitMaterialError::CommandFailed(if message.is_empty() {
        format!("process exited with {}", output.status)
    } else {
        message
    })
}

pub(super) fn git_text(bytes: &[u8]) -> Result<&str, GitMaterialError> {
    std::str::from_utf8(bytes).map_err(|error| {
        GitMaterialError::ReadFailed("Git returned unreadable text".into())
            .with_cause(sdable_core::error::ErrorInput::source(error))
    })
}

pub(crate) fn valid_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        && value.bytes().any(|byte| byte != b'0')
}
