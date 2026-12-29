use super::*;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pointer {
    pub oid: String,
    pub size: u64,
}

const VERSION: &str = "version https://git-lfs.github.com/spec/v1";
pub(super) const LIMIT: usize = 1024;

pub(super) fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

impl Pointer {
    // Only extract the business identity after the client accepted a pointer.
    pub(super) fn metadata(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let oid = text.lines().find_map(|l| l.strip_prefix("oid sha256:"))?;
        if oid.len() != 64 || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let size = text
            .lines()
            .find_map(|l| l.strip_prefix("size "))?
            .parse()
            .ok()?;
        Some(Self {
            oid: oid.into(),
            size,
        })
    }

    #[cfg(test)]
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let pointer = Self::metadata(bytes)?;
        (pointer.encode().as_bytes() == bytes).then_some(pointer)
    }
    pub(super) fn encode(&self) -> String {
        format!("{VERSION}\noid sha256:{}\nsize {}\n", self.oid, self.size)
    }
    pub(super) fn object(&self, store: &Path, create: bool) -> io::Result<PathBuf> {
        if self.oid.len() != 64 || !self.oid.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid("Invalid object identity"));
        }
        let dir = directories(store, &["objects", &self.oid[..2], &self.oid[2..4]], create)?;
        Ok(dir.join(&self.oid))
    }
    pub(super) fn verified(&self, store: &Path) -> io::Result<File> {
        use std::io::Seek;
        let mut file = open_file(&self.object(store, false)?)?;
        if file.metadata()?.len() != self.size || copy_digest(&mut file, io::sink())? != *self {
            return Err(invalid("File content failed verification"));
        }
        file.rewind()?;
        Ok(file)
    }
    pub(super) fn save(&self, store: &Path, reader: impl Read) -> io::Result<()> {
        if self.verified(store).is_ok() {
            return Ok(());
        }
        let mut tmp = NamedTempFile::new_in(directories(store, &["tmp"], true)?)?;
        if copy_digest(reader.take(self.size.saturating_add(1)), &mut tmp)? != *self {
            return Err(invalid("The selected file differs from this version"));
        }
        self.publish(store, tmp)
    }
    fn publish(&self, store: &Path, tmp: NamedTempFile) -> io::Result<()> {
        let target = self.object(store, true)?;
        tmp.as_file().sync_all()?;
        if let Err(err) = tmp.persist_noclobber(&target) {
            if err.error.kind() != io::ErrorKind::AlreadyExists {
                return Err(err.error);
            }
            if self.verified(store).is_ok() {
                return Ok(());
            }
            // A verified replacement is available. Retain the damaged file
            // outside the object namespace, never following a link.
            if !fs::symlink_metadata(&target)?.is_file() {
                return Err(invalid("Unsafe existing object"));
            }
            let quarantine = directories(store, &["quarantine"], true)?;
            let backup = NamedTempFile::new_in(quarantine)?;
            fs::rename(&target, backup.path())?;
            backup.keep().map_err(|e| e.error)?;
            if let Err(e) = err.file.persist_noclobber(&target) {
                if self.verified(store).is_err() {
                    return Err(e.error);
                }
            }
        }
        self.verified(store).map(drop)
    }
}

pub(super) fn open_file(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = opts.read(true).open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("Expected a regular file"));
    }
    Ok(file)
}

pub(super) fn directories(root: &Path, names: &[&str], create: bool) -> io::Result<PathBuf> {
    if !root.is_absolute() {
        return Err(invalid("Invalid object directory"));
    }
    let mut dir = root.to_path_buf();
    for name in std::iter::once(&"").chain(names.iter()) {
        if !name.is_empty() {
            dir.push(name)
        }
        if create
            && let Err(err) = fs::create_dir(&dir)
            && err.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(err);
        }
        if !fs::symlink_metadata(&dir)?.is_dir() || dir.canonicalize()? != dir {
            return Err(invalid("Unsafe object directory"));
        }
    }
    Ok(dir)
}

pub(super) fn copy_digest(mut reader: impl Read, mut writer: impl Write) -> io::Result<Pointer> {
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buf = [0; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hash.update(&buf[..n]);
        writer.write_all(&buf[..n])?;
    }
    Ok(Pointer {
        oid: format!("{:x}", hash.finalize()),
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_objects_are_verified_and_damage_is_quarantined() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().canonicalize().unwrap().join("lfs");
        let data = vec![17u8; 8 * 1024 * 1024];
        let ptr = copy_digest(&data[..], io::sink()).unwrap();
        ptr.save(&store, &data[..]).unwrap();
        fs::write(ptr.object(&store, false).unwrap(), b"bad").unwrap();
        assert!(ptr.verified(&store).is_err());
        ptr.save(&store, &data[..]).unwrap();
        assert!(ptr.verified(&store).is_ok());
        assert_eq!(
            fs::read(
                fs::read_dir(store.join("quarantine"))
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .path()
            )
            .unwrap(),
            b"bad"
        );
        assert!(
            Pointer::parse(
                b"version https://git-lfs.github.com/spec/v1\noid sha256:../bad\nsize 0\n"
            )
            .is_none()
        );
    }
}
