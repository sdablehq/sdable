use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(super) fn extract(archive: &Path, directory: &Path) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(archive)?)?;
    let names = ["tilt.exe", "README.md", "LICENSE"];
    if archive.len() != names.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for name in names {
        let mut entry = archive.by_name(name)?;
        let limit = if name == "tilt.exe" {
            256 * 1024 * 1024
        } else {
            2 * 1024 * 1024
        };
        let size = entry.size();
        if entry.name_raw() != name.as_bytes()
            || !entry.is_file()
            || entry.is_symlink()
            || size == 0
            || size > limit
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut output = File::create_new(directory.join(name))?;
        if io::copy(&mut entry.by_ref().take(size + 1), &mut output)? != size {
            return Err(io::ErrorKind::InvalidData.into());
        }
        output.sync_all()?;
    }
    Ok(())
}
