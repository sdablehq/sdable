use super::*;
use std::{
    fs,
    io::{self, Write},
    path::Component,
};

pub(super) fn existing_directory(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || path.components().any(|p| matches!(p, Component::ParentDir)) {
        return Err(ProjectStorageError::UnsafePath(path.into()));
    }
    let metadata = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            ProjectStorageError::Missing(path.into())
        } else {
            failure(e)
        }
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(ProjectStorageError::UnsafePath(path.into()));
    }
    fs::canonicalize(path).map_err(failure)
}

pub(super) fn check_path(root: &Path, path: &Path, must_exist: bool) -> Result<()> {
    if existing_directory(root)? != root {
        return Err(ProjectStorageError::UnsafePath(root.into()));
    }
    let relative = path
        .strip_prefix(root)
        .map_err(|_| ProjectStorageError::UnsafePath(path.into()))?;
    let mut cursor = root.to_path_buf();
    for part in relative.components() {
        let Component::Normal(part) = part else {
            return Err(ProjectStorageError::UnsafePath(path.into()));
        };
        cursor.push(part);
        match fs::symlink_metadata(&cursor) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(ProjectStorageError::UnsafePath(cursor));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound && !must_exist => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(ProjectStorageError::Missing(cursor));
            }
            Err(e) => return Err(failure(e)),
        }
    }
    Ok(())
}

pub(super) fn check_tree(root: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(root).map_err(failure)?;
    if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
        return Err(ProjectStorageError::UnsafePath(root.into()));
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(root).map_err(failure)? {
            check_tree(&entry.map_err(failure)?.path())?;
        }
    }
    Ok(())
}

pub(super) fn sync_directory(path: &Path) -> Result<()> {
    fs::File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(failure)
}
pub(super) fn sync_tree(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path).map_err(failure)?;
    if metadata.file_type().is_symlink() {
        return Err(ProjectStorageError::UnsafePath(path.into()));
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(failure)? {
            sync_tree(&entry.map_err(failure)?.path())?;
        }
        sync_directory(path)
    } else if metadata.is_file() {
        fs::File::open(path)
            .and_then(|file| file.sync_all())
            .map_err(failure)
    } else {
        Err(ProjectStorageError::UnsafePath(path.into()))
    }
}

pub(super) fn write_new_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(failure)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(failure)?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(failure)?;
    sync_directory(
        path.parent()
            .ok_or_else(|| ProjectStorageError::UnsafePath(path.into()))?,
    )
}
pub(super) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).map_err(failure)?).map_err(failure)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn rename_exclusive(source: &Path, destination: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let source = CString::new(source.as_os_str().as_bytes()).map_err(failure)?;
    let destination = CString::new(destination.as_os_str().as_bytes()).map_err(failure)?;
    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        fn renamex_np(
            from: *const std::ffi::c_char,
            to: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    #[cfg(target_os = "linux")]
    unsafe extern "C" {
        fn renameat2(
            from_fd: i32,
            from: *const std::ffi::c_char,
            to_fd: i32,
            to: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }
    #[cfg(target_os = "macos")]
    let result = unsafe { renamex_np(source.as_ptr(), destination.as_ptr(), 0x4) };
    #[cfg(target_os = "linux")]
    let result = unsafe { renameat2(-100, source.as_ptr(), -100, destination.as_ptr(), 0x1) };
    if result == 0 {
        Ok(())
    } else {
        Err(failure(io::Error::last_os_error()))
    }
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(super) fn rename_exclusive(_: &Path, _: &Path) -> Result<()> {
    Err(ProjectStorageError::Unsupported(
        "atomic non-replacing directory publication".into(),
    ))
}

#[cfg(unix)]
pub(super) fn directory_identity(path: &Path) -> Result<(String, String)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path).map_err(failure)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(ProjectStorageError::UnsafePath(path.into()));
    }
    Ok((metadata.dev().to_string(), metadata.ino().to_string()))
}
#[cfg(not(unix))]
pub(super) fn directory_identity(_: &Path) -> Result<(String, String)> {
    Err(ProjectStorageError::Unsupported(
        "verified directory removal identity".into(),
    ))
}
