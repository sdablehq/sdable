use crate::project_storage::ProjectStorageError;
use std::{ffi::CString, path::Path};

pub fn preflight_storage_space(
    root: &Path,
    required_bytes: u64,
) -> Result<(), ProjectStorageError> {
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(root.as_os_str().as_bytes())
        .map_err(|_| ProjectStorageError::UnsafePath(root.into()))?;
    let mut information = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), information.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let information = unsafe { information.assume_init() };
    let available = (information.f_bavail as u64)
        .checked_mul(information.f_frsize as u64)
        .ok_or_else(|| {
            ProjectStorageError::Invalid("Filesystem free-space report overflowed".into())
        })?;
    if available < required_bytes {
        return Err(ProjectStorageError::Conflict(format!(
            "Insufficient Project preparation space on target volume: estimated need {required_bytes} bytes, currently available {available} bytes"
        )));
    }
    Ok(())
}
