use crate::project_storage::ProjectStorageError;
use std::path::Path;

pub fn preflight_storage_space(
    root: &Path,
    required_bytes: u64,
) -> Result<(), ProjectStorageError> {
    let available =
        native_filesystem::available_space(root).map_err(|error| match error.kind() {
            std::io::ErrorKind::InvalidInput => ProjectStorageError::UnsafePath(root.into()),
            std::io::ErrorKind::InvalidData => ProjectStorageError::Invalid(error.to_string()),
            _ => ProjectStorageError::from(error),
        })?;
    if available < required_bytes {
        return Err(ProjectStorageError::Conflict(format!(
            "Insufficient Project preparation space on target volume: estimated need {required_bytes} bytes, currently available {available} bytes"
        )));
    }
    Ok(())
}
