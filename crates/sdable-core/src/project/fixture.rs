#![cfg(test)]
use super::*;

pub(crate) fn prepare_project_fixture(
    selected_path: &Path,
    management_root: &Path,
    consent_confirmed: bool,
    initialize_missing_git: bool,
) -> Result<Project, RegistryError> {
    if !consent_confirmed {
        return Err(RegistryError::ConsentRequired);
    }

    let source_path = selected_path.canonicalize().map_err(|error| {
        RegistryError::SourceMissing(selected_path.to_path_buf()).with_cause(error)
    })?;
    if !source_path.is_dir() {
        return Err(RegistryError::SourceNotDirectory(source_path));
    }

    let id = project_id(&source_path);

    let existing_sdable_path = inspect_project_control(&source_path, &id)?;
    let git_status = if source_path.join(".git").exists() {
        GitStatus::Existing
    } else if initialize_missing_git {
        initialize_git(&source_path)?;
        GitStatus::Initialized
    } else {
        return Err(RegistryError::GitInitFailed(
            "missing repository and initialization was not requested".to_string(),
        ));
    };

    let sdable_path = match existing_sdable_path {
        Some(path) => path,
        None => ensure_project_control(&source_path, &id)?,
    };

    let management_path = management_root.join(id.as_str());
    fs::create_dir_all(&management_path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;

    let name = source_path
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("Project")
        .to_string();
    let project = Project {
        id,
        name,
        source_path,
        sdable_path,
        management_path,
        git_status,
    };
    Ok(project)
}
