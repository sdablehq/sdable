use super::*;
use std::{
    ffi::CString,
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
};

pub fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

pub(super) fn entry(path: &Path) -> io::Result<Metadata> {
    fs::symlink_metadata(path)
}

pub(super) fn metadata(entry: &Metadata) -> io::Result<Metadata> {
    Ok(entry.clone())
}

pub(super) fn entry_identity(entry: &Metadata) -> io::Result<Identity> {
    Ok((entry.dev(), entry.ino().into()))
}

pub fn identity(file: &File) -> io::Result<Identity> {
    entry_identity(&file.metadata()?)
}

pub fn receipt((device, inode): Identity) -> (String, String) {
    (device.to_string(), inode.to_string())
}

pub fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
}

pub(super) fn no_follow(options: &mut OpenOptions) {
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
}

fn c_path(path: &Path) -> io::Result<CString> {
    Ok(CString::new(path.as_os_str().as_bytes())?)
}

pub fn available_space(path: &Path) -> io::Result<u64> {
    let path = c_path(path)?;
    let mut report = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(path.as_ptr(), report.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let report = unsafe { report.assume_init() };
    let bytes = u128::from(report.f_bavail) * u128::from(report.f_frsize);
    u64::try_from(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Filesystem free-space report overflowed",
        )
    })
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    let source = c_path(source)?;
    let destination = c_path(destination)?;
    #[cfg(target_os = "macos")]
    let result =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn rename_exclusive(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn prepare_directory_sync(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY)
        .open(path)
}

pub fn sync_file(path: &Path) -> io::Result<()> {
    open_regular(path)?.sync_all()
}
