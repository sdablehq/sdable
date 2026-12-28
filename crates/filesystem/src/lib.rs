use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::Path,
};

#[cfg(unix)]
#[path = "unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[cfg(windows)]
pub use platform::require_local_path;

pub use platform::{
    available_space, create_private, identity, is_link, prepare_directory_sync, receipt,
    rename_exclusive, sync_file,
};

mod run_path;
pub use run_path::{project_component, run_component, run_identity};

pub type Identity = (u64, u128);

/// Publish a prepared directory without replacing a concurrent publisher.
#[cfg(windows)]
pub use platform::publish_directory;
#[cfg(unix)]
pub fn publish_directory(source: &Path, destination: &Path, expected: Identity) -> io::Result<()> {
    if directory_identity(source)? != expected {
        return Err(io::Error::other("Staged directory was replaced"));
    }
    rename_exclusive(source, destination)
}

pub fn sync_directory(path: &Path) -> io::Result<()> {
    prepare_directory_sync(path)?.sync_all()
}

pub fn file_identity(path: &Path) -> io::Result<Identity> {
    path_identity(path, false)
}

pub fn directory_identity(path: &Path) -> io::Result<Identity> {
    path_identity(path, true)
}

fn path_identity(path: &Path, directory: bool) -> io::Result<Identity> {
    let entry = platform::entry(path)?;
    let metadata = platform::metadata(&entry)?;
    let expected = if directory {
        metadata.is_dir()
    } else {
        metadata.is_file()
    };
    if !expected || is_link(&metadata) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unexpected file type or link",
        ));
    }
    platform::entry_identity(&entry)
}

pub fn open_lock(path: &Path, existing: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    platform::no_follow(&mut options);
    let file = match options.open(path) {
        Err(error) if !existing && error.kind() == io::ErrorKind::NotFound => {
            match create_private(path) {
                Ok(created) => drop(created),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            options.open(path)?
        }
        other => other?,
    };
    if !regular(&file.metadata()?) || identity(&file)? != file_identity(path)? {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

pub fn open_regular(path: &Path) -> io::Result<File> {
    if !regular(&fs::symlink_metadata(path)?) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected regular file",
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    platform::no_follow(&mut options);
    let file = options.open(path)?;
    if !regular(&file.metadata()?) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "regular file replaced by link or special entry",
        ));
    }
    Ok(file)
}

fn regular(metadata: &Metadata) -> bool {
    metadata.is_file() && !is_link(metadata)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum DirectoryIdentity {
    Unix {
        device: u64,
        inode: u64,
    },
    Windows {
        volume: u64,
        #[serde(rename = "windowsFileIdV1")]
        file_id: [u8; 16],
    },
}

impl DirectoryIdentity {
    pub fn read(path: &Path) -> io::Result<Self> {
        let (volume, file) = directory_identity(path)?;
        #[cfg(unix)]
        {
            Ok(Self::Unix {
                device: volume,
                inode: u64::try_from(file).map_err(|_| io::ErrorKind::InvalidData)?,
            })
        }
        #[cfg(windows)]
        {
            Ok(Self::Windows {
                volume,
                file_id: file.to_le_bytes(),
            })
        }
    }

    pub fn local(self) -> io::Result<Identity> {
        match self {
            #[cfg(unix)]
            Self::Unix { device, inode } => Ok((device, inode.into())),
            #[cfg(windows)]
            Self::Windows { volume, file_id } => Ok((volume, u128::from_le_bytes(file_id))),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "foreign directory identity",
            )),
        }
    }
}
