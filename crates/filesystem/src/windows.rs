use super::*;
use std::os::windows::{
    ffi::OsStrExt,
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_ID_INFO, FILE_READ_ATTRIBUTES, FileIdInfo, GetDiskFreeSpaceExW,
    GetFileInformationByHandleEx, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

pub fn is_link(metadata: &Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

pub(super) fn entry(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

pub(super) fn metadata(entry: &File) -> io::Result<Metadata> {
    entry.metadata()
}

pub(super) use identity as entry_identity;

pub fn identity(file: &File) -> io::Result<Identity> {
    let mut info = FILE_ID_INFO::default();
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut info as *mut FILE_ID_INFO).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = u128::from_le_bytes(info.FileId.Identifier);
    if id == 0 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "missing filesystem identifier",
        ));
    }
    Ok((info.VolumeSerialNumber, id))
}

pub fn receipt((volume, file): Identity) -> (String, String) {
    (format!("windows-v1-{volume:016x}"), format!("{file:032x}"))
}

pub fn create_private(path: &Path) -> io::Result<File> {
    use std::{os::windows::io::FromRawHandle, ptr::null_mut};
    use windows_sys::Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE, LocalFree},
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ,
            GetVolumeInformationByHandleW,
        },
        System::SystemServices::FILE_PERSISTENT_ACLS,
    };
    let name = rename_path(path)?;
    let parent = entry(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let mut flags = 0;
    if unsafe {
        GetVolumeInformationByHandleW(
            parent.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if flags & FILE_PERSISTENT_ACLS == 0 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Volume lacks persistent ACLs",
        ));
    }
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            windows_sys::core::w!("D:P(A;;FA;;;OW)(A;;FA;;;SY)"),
            SDDL_REVISION_1,
            &mut attributes.lpSecurityDescriptor,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_DELETE | FILE_SHARE_READ,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    let result = if handle == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { File::from_raw_handle(handle) })
    };
    unsafe { LocalFree(attributes.lpSecurityDescriptor) };
    result
}

pub(super) fn no_follow(options: &mut OpenOptions) {
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}

fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let mut value: Vec<_> = path.as_os_str().encode_wide().collect();
    if value.is_empty() || value.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    value.push(0);
    Ok(value)
}

pub fn available_space(path: &Path) -> io::Result<u64> {
    let directory = wide(&path.canonicalize()?.join(""))?;
    let mut available = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            directory.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(available)
    }
}

fn rename_path(path: &Path) -> io::Result<Vec<u16>> {
    let path = std::path::absolute(path)?;
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    wide(&parent.canonicalize()?.join(name))
}

pub fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    let source = rename_path(source)?;
    let destination = rename_path(destination)?;
    if unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn publish_directory(source: &Path, destination: &Path, expected: Identity) -> io::Result<()> {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};

    // A freshly extracted executable can still be open without delete sharing.
    // Keep the original object alive so its ID cannot be reused between attempts.
    let original = entry(source)?;
    if identity(&original)? != expected {
        return Err(io::Error::other("Staged directory was replaced"));
    }
    // Large Tilt binaries remained busy for over six seconds in native tests.
    let mut delays = [25, 50, 100, 200, 400, 800]
        .into_iter()
        .chain(std::iter::repeat_n(1_000, 7));
    loop {
        if directory_identity(source)? != expected {
            return Err(io::Error::other("Staged directory was replaced"));
        }
        match rename_exclusive(source, destination) {
            Err(error)
                if matches!(
                    error.raw_os_error().map(|code| code as u32),
                    Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
                ) =>
            {
                let Some(ms) = delays.next() else {
                    return Err(error);
                };
                if destination.try_exists()? {
                    return Err(error);
                }
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            result => return result,
        }
    }
}

pub fn prepare_directory_sync(path: &Path) -> io::Result<File> {
    let directory = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = directory.metadata()?;
    if !metadata.is_dir() || is_link(&metadata) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    directory.sync_all()?;
    Ok(directory)
}

pub fn sync_file(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    if !regular(&file.metadata()?) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    file.sync_all()
}

/// Reject UNC, device namespaces, mapped network drives and redirects before
/// canonicalizing a path supplied for automatic local content display.
pub fn require_local_path(path: &Path) -> io::Result<()> {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::{
        Storage::FileSystem::GetDriveTypeW,
        System::WindowsProgramming::{DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOVABLE},
    };
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter), Some(Component::RootDir)) =
        (prefix.kind(), parts.next())
    else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    if !matches!(
        unsafe { GetDriveTypeW(root.as_ptr()) },
        DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK | DRIVE_CDROM
    ) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // Check each component before looking up the next one. Inspecting just the
    // leaf would already follow a junction or symlink in a parent directory.
    let mut current = std::path::PathBuf::new();
    for part in path.components() {
        current.push(part);
        if matches!(part, Component::Normal(_)) && is_link(&fs::symlink_metadata(&current)?) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    Ok(())
}
