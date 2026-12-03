use super::*;
use std::io::Write;

pub fn upgrade_project_managed_ignore(
    source_path: &Path,
    project_id: &ProjectId,
) -> Result<(), RegistryError> {
    let root = project_sdable_path(source_path);
    let metadata = fs::symlink_metadata(&root)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(RegistryError::ProjectControlConflict(root));
    }
    let _lease = lease_sdable_manifest(source_path)?;
    let manifest = load_sdable_manifest(source_path)?;
    if manifest.schema_version != SDABLE_SCHEMA_VERSION
        || &manifest.project_id != project_id
        || manifest.worktree_directory != SDABLE_WORKTREE_DIRECTORY
    {
        return Err(RegistryError::ProjectControlConflict(root));
    }
    let path = root.join(SDABLE_GITIGNORE);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(RegistryError::ProjectControlConflict(path));
    }
    let bytes = fs::read(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if bytes == SDABLE_GITIGNORE_CONTENTS.as_bytes() {
        return Ok(());
    }
    if bytes != b"/worktree/\n" {
        return Err(RegistryError::ProjectControlConflict(path));
    }
    let mut temp = tempfile::NamedTempFile::new_in(&root)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    temp.write_all(SDABLE_GITIGNORE_CONTENTS.as_bytes())
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    temp.persist(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error.error))?;
    fs::File::open(&root)
        .and_then(|dir| dir.sync_all())
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?;
    if fs::read(&path)
        .map_err(|error| RegistryError::from_cause(RegistryError::Persistence, error))?
        != SDABLE_GITIGNORE_CONTENTS.as_bytes()
    {
        return Err(RegistryError::ProjectControlConflict(path));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
