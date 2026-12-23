use std::{
    fs::{self, File, OpenOptions},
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
}

impl WriterLease {
    pub fn try_acquire(target: &Path) -> Result<Self, LockError> {
        let parent = target.parent().ok_or(LockError::InvalidIdentity)?;
        fs::create_dir_all(parent)?;
        let target = normalized_target(target)?;
        let lock_path = lock_path(&target);
        if fs::symlink_metadata(&lock_path).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(LockError::InvalidIdentity);
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            #[cfg(target_os = "macos")]
            const NOFOLLOW: i32 = 0x100;
            #[cfg(target_os = "linux")]
            const NOFOLLOW: i32 = 0o400000;
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            const NOFOLLOW: i32 = 0;
            options.custom_flags(NOFOLLOW);
            options.mode(0o600);
        }
        let file = options.open(lock_path)?;
        match file.try_lock() {
            Ok(()) => Ok(Self { target, file }),
            Err(std::fs::TryLockError::WouldBlock) => Err(LockError::Busy),
            Err(std::fs::TryLockError::Error(error)) => Err(LockError::Io(error)),
        }
    }

    pub fn release(self) -> std::io::Result<()> {
        self.file.unlock()
    }

    pub fn target(&self) -> &Path {
        &self.target
    }
}

pub fn normalized_target(target: &Path) -> Result<PathBuf, LockError> {
    let parent = target.parent().ok_or(LockError::InvalidIdentity)?;
    let name = target.file_name().ok_or(LockError::InvalidIdentity)?;
    Ok(parent.canonicalize()?.join(name))
}
