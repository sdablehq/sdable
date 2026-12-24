use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum LockError {
    InvalidIdentity,
    Busy,
    Io(std::io::Error),
}

impl From<std::io::Error> for LockError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for LockError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for LockError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

pub fn lock_path_for(target: &Path) -> Result<PathBuf, LockError> {
    Ok(lock_path(&normalized_target(target)?))
}

fn lock_path(target: &Path) -> PathBuf {
    let mut path = target.as_os_str().to_owned();
    path.push(".lock");
    path.into()
}

#[derive(Debug)]
pub struct WriterLease {
    target: PathBuf,
    file: File,
    released: bool,
}

impl WriterLease {
    pub fn try_acquire(target: &Path) -> Result<Self, LockError> {
        let parent = target.parent().ok_or(LockError::InvalidIdentity)?;
        fs::create_dir_all(parent)?;
        let target = normalized_target(target)?;
        let lock_path = lock_path(&target);
        if fs::symlink_metadata(&lock_path)
            .is_ok_and(|meta| !meta.is_file() || native_filesystem::is_link(&meta))
        {
            return Err(LockError::InvalidIdentity);
        }
        let file = native_filesystem::open_lock(&lock_path, false)?;
        match file.try_lock() {
            Ok(()) => {
                if native_filesystem::identity(&file)?
                    != native_filesystem::file_identity(&lock_path)?
                {
                    return Err(LockError::InvalidIdentity);
                }
                Ok(Self {
                    target,
                    file,
                    released: false,
                })
            }
            Err(std::fs::TryLockError::WouldBlock) => Err(LockError::Busy),
            Err(std::fs::TryLockError::Error(error)) => Err(LockError::Io(error)),
        }
    }

    pub fn release(mut self) -> std::io::Result<()> {
        self.file.unlock()?;
        self.released = true;
        Ok(())
    }

    pub fn target(&self) -> &Path {
        &self.target
    }
}

impl Drop for WriterLease {
    fn drop(&mut self) {
        if !self.released {
            let _ = self.file.unlock();
        }
    }
}

pub fn normalized_target(target: &Path) -> Result<PathBuf, LockError> {
    let parent = target.parent().ok_or(LockError::InvalidIdentity)?;
    let name = target.file_name().ok_or(LockError::InvalidIdentity)?;
    Ok(parent.canonicalize()?.join(name))
}

#[cfg(all(test, unix))]
mod tests;
