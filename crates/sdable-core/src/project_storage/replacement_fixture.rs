#![cfg(test)]
use std::path::Path;

// SQLite opens Windows database handles without FILE_SHARE_DELETE. A failed
// rename must be a sharing violation, not an unrelated path or access error.
pub(crate) fn displace_open(path: &Path, backup: &Path) -> bool {
    let before = native_filesystem::file_identity(path).unwrap();
    match std::fs::rename(path, backup) {
        Ok(()) => {
            assert_eq!(native_filesystem::file_identity(backup).unwrap(), before);
            true
        }
        #[cfg(windows)]
        Err(error) if error.raw_os_error() == Some(32) => {
            assert!(!backup.try_exists().unwrap());
            assert_eq!(native_filesystem::file_identity(path).unwrap(), before);
            false
        }
        Err(error) => panic!("unexpected database rename failure: {error}"),
    }
}

// Exercise the same stale repository against a real replacement after all
// pooled handles have been drained, without leaving admission fenced.
pub(crate) fn displace_cached(path: &Path, backup: &Path) {
    if !displace_open(path, backup) {
        super::close_project_storage(path).unwrap();
        std::fs::rename(path, backup).unwrap();
        super::activate_project_storage(path).unwrap();
    }
}

// On Windows reopen the low-level connection after a real file swap, keeping
// the repository's original generation so the write still has to reject it.
pub(crate) fn replace_authority(
    repository: &mut crate::authority_storage::AuthorityRepository,
    path: &Path,
    project: &crate::ProjectId,
) {
    let backup = path.with_extension("replaced");
    let pinned = !displace_open(path, &backup);
    if pinned {
        super::close_project_storage(path).unwrap();
        repository.db = rusqlite::Connection::open_in_memory().unwrap();
        std::fs::rename(path, &backup).unwrap();
        super::activate_project_storage(path).unwrap();
    }
    super::ProjectDatabase::create(path, project).unwrap();
    if pinned {
        repository.db = rusqlite::Connection::open(path).unwrap();
    }
    assert_ne!(
        super::database_identity(path).unwrap(),
        repository.database_identity.unwrap()
    );
}
