use super::*;
use std::io::{self, Read, Write};

// An upload receipt only records what the client last confirmed. It is not
// proof that a server still has the bytes or that Git refs were published.
// No URL, path, credentials, or server-provided text is written to disk.
fn key(remote: &str, ptr: &Pointer) -> String {
    let mut hasher = Sha256::new();
    hasher.update(remote.as_bytes());
    hasher.update([0]);
    hasher.update(ptr.encode().as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(super) fn record(store: &Path, remote: &str, ptr: &Pointer, confirmed: bool) -> io::Result<()> {
    let dir = directories(store, &["sdable", "uploads-v1"], true)?;
    let name = key(remote, ptr);
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    writeln!(
        tmp,
        "{} {name}",
        if confirmed { "confirmed" } else { "unknown" }
    )?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join(name)).map_err(|e| e.error)?;
    fs::File::open(dir)?.sync_all()
}

pub(super) fn last(store: &Path, remote: &str, ptr: &Pointer) -> Option<&'static str> {
    let name = key(remote, ptr);
    let dir = directories(store, &["sdable", "uploads-v1"], false).ok()?;
    let mut data = String::new();
    open_file(&dir.join(&name))
        .ok()?
        .take(128)
        .read_to_string(&mut data)
        .ok()?;
    Some(if data == format!("confirmed {name}\n") {
        "confirmed"
    } else {
        "unknown"
    })
}

#[test]
fn interruption_is_unknown_and_other_endpoints_cannot_inherit_confirmation() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().canonicalize().unwrap().join("lfs");
    let ptr = copy_digest(&b"contents"[..], io::sink()).unwrap();
    let origin = "https://example.invalid/team";
    assert_eq!(last(&store, origin, &ptr), None);
    assert!(!store.exists());
    record(&store, origin, &ptr, false).unwrap();
    assert_eq!(last(&store, origin, &ptr), Some("unknown"));
    record(&store, origin, &ptr, true).unwrap();
    assert_eq!(last(&store, origin, &ptr), Some("confirmed"));
    assert_eq!(last(&store, "https://other.invalid/team", &ptr), None);
}
