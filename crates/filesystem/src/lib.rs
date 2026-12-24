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

pub use platform::{available_space, identity, is_link, receipt, rename_exclusive};

pub type Identity = (u64, u128);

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

pub fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    platform::private(&mut options);
    options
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
