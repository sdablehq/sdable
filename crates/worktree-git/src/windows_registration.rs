use super::*;
use crate::{
    Receipt, Removal,
    registration::{check_admin_locks, check_common_locks},
};
use std::path::{Component, Prefix};

pub(crate) fn require_native_path(path: &Path) -> io::Result<()> {
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        match prefix.kind() {
            Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => {
                if ["wsl$", "wsl.localhost"]
                    .iter()
                    .any(|host| server.eq_ignore_ascii_case(std::ffi::OsStr::new(host)))
                {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "WSL checkout requires a guest removal owner",
                    ));
                }
            }
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
            _ => return Err(io::ErrorKind::Unsupported.into()),
        }
    }
    Ok(())
}

fn invalid() -> io::Error {
    io::Error::other("Git checkout registration changed before deletion")
}

fn read_pinned(path: &Path, guard: &mut Vec<File>) -> io::Result<String> {
    use std::io::Read;
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || native_filesystem::is_link(&metadata) || metadata.len() > 128 * 1024 {
        return Err(invalid());
    }
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    guard.push(file);
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

// Git already resolved the expected commit. During the destructive pass pin
// the actual ref backing that decision. Unknown layouts must fail closed.
fn check_tip(receipt: &Receipt, reference: &str, guard: &mut Vec<File>) -> io::Result<()> {
    use std::io::{BufRead, BufReader};
    let common = &receipt.common_dir;
    if Path::new(reference)
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid());
    }
    let loose = common.join(reference);
    let expected = receipt.head.as_deref();
    match read_pinned(&loose, guard) {
        Ok(value) => {
            return if Some(value.as_str()) == expected {
                Ok(())
            } else {
                Err(invalid())
            };
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let packed = common.join("packed-refs");
    let mut found = None;
    if packed.try_exists()? {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(packed)?;
        let meta = file.metadata()?;
        if !meta.is_file() || native_filesystem::is_link(&meta) {
            return Err(invalid());
        }
        for line in BufReader::new(&file).split(b'\n') {
            let line = line?;
            let line = line.strip_suffix(b"\r").unwrap_or(&line);
            if let Some(index) = line.iter().position(|b| *b == b' ')
                && &line[index + 1..] == reference.as_bytes()
                && found.replace(line[..index].to_vec()).is_some()
            {
                return Err(invalid());
            }
        }
        guard.push(file);
    }
    if found.as_deref() != expected.map(str::as_bytes) || loose.try_exists()? {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn protect(removal: &Removal) -> io::Result<Vec<File>> {
    let receipt = &removal.receipt;
    let root = &receipt.path;
    let common = &receipt.common_dir;
    require_native_path(common)?;
    let registry = common.join("worktrees");
    let mut guard = vec![pin(common, false)?, pin(&registry, false)?];
    let marker = read_pinned(&root.join(".git"), &mut guard)?;
    let pointer = root.join(marker.strip_prefix("gitdir: ").ok_or_else(invalid)?);
    require_native_path(&pointer)?;
    let admin = pointer.canonicalize()?;
    if admin.parent() != Some(registry.as_path()) {
        return Err(invalid());
    }
    let dir = pin(&admin, false)?;
    if native_filesystem::identity(&dir)? != receipt.registration.ok_or_else(invalid)?.local()? {
        return Err(invalid());
    }
    guard.push(dir);
    let backlink = read_pinned(&admin.join("gitdir"), &mut guard)?;
    let owner = read_pinned(&admin.join("commondir"), &mut guard)?;
    let head = read_pinned(&admin.join("HEAD"), &mut guard)?;
    let reference = format!("refs/heads/{}", receipt.branch);
    require_native_path(Path::new(&backlink))?;
    require_native_path(Path::new(&owner))?;
    if !Path::new(&backlink).is_absolute()
        || Path::new(&backlink).canonicalize()? != root.join(".git")
        || admin.join(owner).canonicalize()? != *common
        || head != removal.checkout_head
        || crate::observe_operation_at::<io::Error>(&admin).map_err(io::Error::other)?
            != removal.operation
    {
        return Err(invalid());
    }
    check_tip(receipt, &reference, &mut guard)?;
    check_common_locks::<io::Error>(common, &reference).map_err(io::Error::other)?;
    check_admin_locks::<io::Error>(&admin).map_err(io::Error::other)?;
    Ok(guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wsl_shares_never_use_native_checkout_deletion() {
        for path in [
            r"\\wsl$\Ubuntu\work",
            r"\\?\UNC\WSL.LOCALHOST\Ubuntu\work",
            "//wsl.localhost/distro/path",
        ] {
            assert!(require_native_path(Path::new(path)).is_err());
        }
        for path in [
            r"C:\workspace",
            r"\\server\share\work",
            r"\\?\UNC\server\share\work",
        ] {
            require_native_path(Path::new(path)).unwrap();
        }
    }
}
