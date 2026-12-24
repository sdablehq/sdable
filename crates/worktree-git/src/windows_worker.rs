use super::progress::Progress;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::{
    Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FileDispositionInfo, SetFileInformationByHandle,
    },
    System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
};

pub fn monotonic_ns() -> io::Result<u64> {
    let mut ticks = 0;
    let mut frequency = 0;
    if unsafe { QueryPerformanceFrequency(&mut frequency) } == 0
        || unsafe { QueryPerformanceCounter(&mut ticks) } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if frequency <= 0 || ticks < 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    u64::try_from(i128::from(ticks) * 1_000_000_000 / i128::from(frequency))
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

fn pin(path: &Path, deleting: bool) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | if deleting { DELETE } else { 0 })
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if native_filesystem::is_link(&file.metadata()?) {
        return Err(io::Error::other("workspace contains a reparse point"));
    }
    Ok(file)
}

fn walk(path: &Path, root: bool, inspect: bool, progress: &mut Progress<'_>) -> io::Result<()> {
    let entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    if !root
        && entries.iter().any(|entry| {
            entry
                .file_name()
                .eq_ignore_ascii_case(std::ffi::OsStr::new(".git"))
        })
    {
        return Err(io::Error::other(
            "nested Git repository requires manual review",
        ));
    }
    for entry in entries {
        if root
            && entry
                .file_name()
                .eq_ignore_ascii_case(std::ffi::OsStr::new(".git"))
        {
            continue;
        }
        let child = entry.path();
        let pinned = pin(&child, true)?;
        let meta = pinned.metadata()?;
        if meta.is_dir() {
            walk(&child, false, inspect, progress)?;
        } else if !meta.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if inspect {
            continue;
        }
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        if unsafe {
            SetFileInformationByHandle(
                pinned.as_raw_handle(),
                FileDispositionInfo,
                (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        drop(pinned);
        if child.try_exists()? {
            return Err(io::Error::other("workspace entry still present"));
        }
        progress.removed()?;
    }
    Ok(())
}

pub fn remove_contents(
    path: &Path,
    volume: u64,
    file: u128,
    output: &mut dyn Write,
) -> io::Result<()> {
    remove_checked(path, volume, file, output, None)
}

#[path = "windows_registration.rs"]
mod registration;
pub(crate) use registration::require_native_path;

pub(super) fn remove_checked(
    path: &Path,
    volume: u64,
    file: u128,
    output: &mut dyn Write,
    removal: Option<&crate::Removal>,
) -> io::Result<()> {
    registration::require_native_path(path)?;
    if !path.is_absolute() || path.file_name().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut ancestors = Vec::new();
    for parent in path
        .ancestors()
        .skip(1)
        .filter(|p| p.file_name().is_some())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        ancestors.push(pin(parent, false)?);
    }
    let root = pin(path, false)?;
    let expected = (volume, file);
    if !root.metadata()?.is_dir() || native_filesystem::identity(&root)? != expected {
        return Err(io::Error::other("workspace identity changed"));
    }
    let mut progress = Progress::new(output);
    walk(path, true, true, &mut progress)?;
    // Scanning a large checkout may have taken minutes. Re-authorize after it,
    // hold metadata through the destructive pass and leave .git to Git itself.
    let _registration = removal.map(registration::protect).transpose()?;
    let result = walk(path, true, false, &mut progress);
    let report = progress.publish();
    result.and(report)?;
    if native_filesystem::directory_identity(path)? != expected {
        return Err(io::Error::other("workspace changed before finalization"));
    }
    Ok(())
}
