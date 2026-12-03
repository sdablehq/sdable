use super::*;
use sdable_core::{ProjectId, authority::AttemptId};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SettledTiltTarget {
    project_id: ProjectId,
    attempt_id: AttemptId,
    generation: String,
}

pub(crate) fn attempt_scope(project: &ProjectId, attempt: &AttemptId) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("{}::{}", project.as_str(), attempt.as_str()))
    )
}
impl SettledTiltTarget {
    pub(crate) fn directory(&self, root: &Path) -> PathBuf {
        root.join("tilt")
            .join(attempt_scope(&self.project_id, &self.attempt_id))
    }
    pub(crate) fn validate_for(
        &self,
        _root: &Path,
        project: &ProjectId,
        attempt: &AttemptId,
    ) -> Result<(), ErrorInput> {
        if &self.project_id != project
            || &self.attempt_id != attempt
            || self.generation.is_empty()
            || Path::new(&self.generation).components().count() != 1
            || !matches!(
                Path::new(&self.generation).components().next(),
                Some(std::path::Component::Normal(_))
            )
        {
            return Err("Settled Tilt target does not belong to this Attempt".into());
        }
        Ok(())
    }
}

pub(crate) fn settled_attempt_target(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<Option<SettledTiltTarget>, ErrorInput> {
    let directory = root.join("tilt").join(attempt_scope(project, attempt));
    match fs::symlink_metadata(&directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
        Ok(_) => return Err("Tilt removal target is not an owned directory".into()),
    }
    let sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
    if sessions.contains_key(attempt.as_str()) {
        return Err("Tilt Session has not settled; removal target withheld".into());
    }
    let owner = ownership::open(&directory.join("owner.json"), root)?;
    let record = owner.verified_snapshot().map_err(ErrorInput::from)?.value;
    let generation_directory = record.tiltfile.parent().ok_or("Invalid Tilt generation")?;
    if record.phase != ownership::Phase::Stopped
        || record.attempt_id != attempt.as_str()
        || generation_directory.parent() != Some(directory.as_path())
    {
        return Err("Tilt owner has not settled in this exact Attempt scope".into());
    }
    let target = SettledTiltTarget {
        project_id: project.clone(),
        attempt_id: attempt.clone(),
        generation: generation_directory
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Invalid Tilt generation identity")?
            .to_owned(),
    };
    target.validate_for(root, project, attempt)?;
    Ok(Some(target))
}

#[cfg(test)]
mod tests;
