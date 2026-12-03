use super::*;
use sdable_core::managed_storage::{PublicationMode, publish_bytes};
use sha2::{Digest, Sha256};

pub(super) fn regular(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(error)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(ApplicationStorageFailure::message(format!(
            "Unsafe storage file: {}",
            path.display()
        )));
    }
    Ok(())
}
pub(super) fn digest_file(path: &Path) -> Result<String> {
    regular(path)?;
    Ok(format!(
        "sha256:{:x}",
        Sha256::digest(fs::read(path).map_err(error)?)
    ))
}
pub(super) fn publish_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let lease = WriterLease::try_acquire(path).map_err(error)?;
    publish_bytes(&lease, path, bytes, PublicationMode::CreateNew).map_err(error)
}
pub(super) fn read_receipt(path: &Path) -> Result<Option<Receipt>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(error(e)),
        Ok(_) => {
            regular(path)?;
            serde_json::from_slice(&fs::read(path).map_err(error)?)
                .map(Some)
                .map_err(error)
        }
    }
}
pub(super) fn save_receipt(path: &Path, receipt: &Receipt) -> Result<()> {
    let lease = WriterLease::try_acquire(path).map_err(error)?;
    let mode = if path.try_exists().map_err(error)? {
        PublicationMode::Replace
    } else {
        PublicationMode::CreateNew
    };
    publish_bytes(
        &lease,
        path,
        &serde_json::to_vec_pretty(receipt).map_err(error)?,
        mode,
    )
    .map_err(error)
}
pub(super) fn sync(path: &Path) -> Result<()> {
    fs::File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(error)
}

pub(super) fn backup_database(source: &Connection, target: &Path) -> Result<()> {
    source
        .backup(
            rusqlite::MAIN_DB,
            target,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .map_err(error)?;
    sync(target)
}
