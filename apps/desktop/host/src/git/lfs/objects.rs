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
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMIT {
            return None;
        }
        let mut lines = std::str::from_utf8(bytes).ok()?.lines();
        if lines.next()? != VERSION {
            return None;
        }
        let oid = lines.next()?.strip_prefix("oid sha256:")?;
        if oid.len() != 64
            || !oid
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
        {
            return None;
        }
        let size = lines.next()?.strip_prefix("size ")?.parse().ok()?;
        let result = Self {
            oid: oid.into(),
            size,
        };
        (result.encode().as_bytes() == bytes).then_some(result)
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

// A filter never invokes another program or contacts a remote. Status/diff
// run in probe mode, with no storage writes even for previously unseen bytes.
pub(super) fn filter(
    mode: &str,
    store: &Path,
    mut input: impl Read,
    mut output: impl Write,
) -> io::Result<()> {
    let mut prefix = Vec::new();
    input
        .by_ref()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut prefix)?;
    if prefix.is_empty() {
        return Ok(());
    }
    if mode == "expand" {
        let ptr =
            Pointer::parse(&prefix).ok_or_else(|| invalid("Expected a canonical LFS pointer"))?;
        let mut file = ptr.verified(store)?;
        if copy_digest(&mut file, &mut output)? != ptr {
            return Err(invalid("Object changed while checking out"));
        }
        return Ok(());
    }
    if let Some(ptr) = Pointer::parse(&prefix) {
        if mode == "save" {
            ptr.verified(store)?;
        }
        return output.write_all(&prefix);
    }
    if prefix.starts_with(VERSION.as_bytes()) {
        return Err(invalid("Unrecognized or malformed LFS pointer"));
    }
    let all = prefix.as_slice().chain(input);
    let pointer = match mode {
        "probe" => copy_digest(all, io::sink())?,
        "save" => {
            let mut tmp = NamedTempFile::new_in(directories(store, &["tmp"], true)?)?;
            let ptr = copy_digest(all, &mut tmp)?;
            ptr.publish(store, tmp)?;
            ptr
        }
        _ => return Err(invalid("Unsupported file conversion")),
    };
    output.write_all(pointer.encode().as_bytes())
}

pub fn run_if_requested() -> Option<i32> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1)?.to_str()? != "--sdable-lfs-filter" {
        return None;
    }
    let store = std::env::var_os("SDABLE_LFS_STORE")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mode = args.get(2).and_then(|a| a.to_str()).unwrap_or("");
    Some(
        match if let Some(action @ ("save" | "probe")) = mode.strip_prefix("process-") {
            super::protocol::serve(
                action,
                &store,
                io::stdin().lock(),
                io::BufWriter::new(io::stdout().lock()),
            )
        } else {
            filter(mode, &store, io::stdin().lock(), io::stdout().lock())
        } {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("Managed file conversion failed: {err}");
                1
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn streaming_round_trip_and_no_probe_writes() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().canonicalize().unwrap().join("lfs");
        let data = vec![17u8; 8 * 1024 * 1024];
        let mut probe = Vec::new();
        filter("probe", &store, &data[..], &mut probe).unwrap();
        assert!(!store.exists());
        let mut encoded = Vec::new();
        filter("save", &store, &data[..], &mut encoded).unwrap();
        assert_eq!(probe, encoded);
        let mut actual = Vec::new();
        filter("expand", &store, &encoded[..], &mut actual).unwrap();
        assert_eq!(actual, data);
        let ptr = Pointer::parse(&encoded).unwrap();
        fs::write(ptr.object(&store, false).unwrap(), b"bad").unwrap();
        assert!(filter("expand", &store, &encoded[..], io::sink()).is_err());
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
