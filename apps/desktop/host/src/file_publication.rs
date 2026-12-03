use sdable_core::error::ErrorInput;
use serde::Serialize;
use std::path::Path;

pub(crate) fn publish_cache(path: &Path, value: &impl Serialize) -> Result<(), ErrorInput> {
    use sdable_core::managed_storage::{PublicationMode, WriterLease, publish_bytes};
    let bytes = serde_json::to_vec_pretty(value).map_err(ErrorInput::from)?;
    let lease = WriterLease::try_acquire(path).map_err(ErrorInput::from)?;
    let mode = match std::fs::symlink_metadata(path) {
        Ok(_) => PublicationMode::Replace,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => PublicationMode::CreateNew,
        Err(error) => return Err(ErrorInput::from(error)),
    };
    publish_bytes(&lease, path, &bytes, mode).map_err(ErrorInput::from)
}
pub(crate) fn publish_artifact(path: &Path, bytes: &[u8]) -> Result<(), ErrorInput> {
    use sdable_core::managed_storage::{PublicationMode, WriterLease, publish_bytes};
    let lease = WriterLease::try_acquire(path).map_err(ErrorInput::from)?;
    publish_bytes(&lease, path, bytes, PublicationMode::CreateNew).map_err(ErrorInput::from)
}
