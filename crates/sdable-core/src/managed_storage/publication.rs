use super::StorageError;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

impl From<writer_lock::LockError> for StorageError {
    fn from(error: writer_lock::LockError) -> Self {
        match error {
            writer_lock::LockError::InvalidIdentity => Self::InvalidIdentity,
            writer_lock::LockError::Busy => Self::Busy,
            writer_lock::LockError::Io(error) => Self::Io(error),
        }
    }
}

pub fn lock_path_for(target: &Path) -> Result<PathBuf, StorageError> {
    Ok(writer_lock::lock_path_for(target)?)
}

#[derive(Debug)]
pub struct WriterLease(writer_lock::WriterLease);

impl WriterLease {
    pub fn try_acquire(target: &Path) -> Result<Self, StorageError> {
        Ok(Self(writer_lock::WriterLease::try_acquire(target)?))
    }

    pub fn target(&self) -> &Path {
        self.0.target()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicationMode {
    Replace,
    CreateNew,
}

pub fn publish_bytes(
    lease: &WriterLease,
    target: &Path,
    bytes: &[u8],
    mode: PublicationMode,
) -> Result<(), StorageError> {
    publish_bytes_inner(lease, target, bytes, mode, NoFault)
}

pub(super) trait FaultHook {
    fn before_write(&self) -> Result<(), StorageError> {
        Ok(())
    }
    fn after_publish(&self) -> Result<(), StorageError> {
        Ok(())
    }
}

pub(super) struct NoFault;
impl FaultHook for NoFault {}

pub(super) fn publish_bytes_inner<F: FaultHook>(
    lease: &WriterLease,
    target: &Path,
    bytes: &[u8],
    mode: PublicationMode,
    fault: F,
) -> Result<(), StorageError> {
    if writer_lock::normalized_target(target)? != lease.target() {
        return Err(StorageError::InvalidIdentity);
    }
    if mode == PublicationMode::Replace {
        match fs::symlink_metadata(target) {
            Ok(metadata) if metadata.is_file() && !native_filesystem::is_link(&metadata) => {}
            _ => {
                return Err(StorageError::KnownUncommitted(
                    "target missing or not a regular file".into(),
                ));
            }
        }
    }
    let directory = prepare_parent(target).map_err(known)?;
    let (temporary, mut file) = Temporary::create(target)?;
    fault.before_write()?;
    file.write_all(bytes).map_err(known)?;
    file.sync_all().map_err(known)?;
    temporary.verify(&temporary.path).map_err(known)?;
    match mode {
        PublicationMode::Replace => fs::rename(&temporary.path, target).map_err(known)?,
        PublicationMode::CreateNew => fs::hard_link(&temporary.path, target).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                StorageError::AlreadyExists
            } else {
                known(error)
            }
        })?,
    }
    fault.after_publish()?;
    temporary.verify(target).map_err(|error| {
        StorageError::CommitUncertain("published file identity changed".into()).with_cause(error)
    })?;
    directory.sync_all().map_err(|error| {
        StorageError::CommitUncertain("directory sync failed".into()).with_cause(error)
    })?;
    Ok(())
}

fn known(error: std::io::Error) -> StorageError {
    StorageError::KnownUncommitted("managed publication failed".into()).with_cause(error)
}

pub(super) fn sync_parent(target: &Path) -> std::io::Result<()> {
    prepare_parent(target)?.sync_all()
}

fn prepare_parent(target: &Path) -> std::io::Result<File> {
    native_filesystem::prepare_directory_sync(
        target
            .parent()
            .ok_or_else(|| std::io::Error::other("target has no parent"))?,
    )
}

struct Temporary {
    path: PathBuf,
    identity: native_filesystem::Identity,
}

impl Temporary {
    fn verify(&self, path: &Path) -> std::io::Result<()> {
        if native_filesystem::file_identity(path)? != self.identity {
            return Err(std::io::Error::other("managed file identity changed"));
        }
        Ok(())
    }

    fn create(target: &Path) -> Result<(Self, File), StorageError> {
        let name = target.file_name().ok_or(StorageError::InvalidIdentity)?;
        let parent = target.parent().ok_or(StorageError::InvalidIdentity)?;
        for _ in 0..8 {
            let mut temp_name = name.to_os_string();
            temp_name.push(format!(".{}.tmp", super::Revision::fresh()?.as_str()));
            let path = parent.join(temp_name);
            match native_filesystem::create_private(&path) {
                Ok(file) => {
                    let identity = native_filesystem::identity(&file).map_err(known)?;
                    return Ok((Self { path, identity }, file));
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(known(error)),
            }
        }
        Err(StorageError::KnownUncommitted(
            "unique temporary name exhausted".into(),
        ))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        if self.verify(&self.path).is_ok() {
            let _ = fs::remove_file(&self.path);
        }
    }
}
