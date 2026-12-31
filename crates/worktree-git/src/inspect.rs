//! Display observations are snapshots, never preconditions for writes.
mod blame;
mod compare;
mod files;
mod history;
mod links;
mod status;
mod versions;

pub use blame::*;
pub use compare::*;
pub use files::*;
pub use history::*;
pub use links::*;
pub use status::*;
pub use versions::*;

use crate::native::{Access, Failure, Repository, Result, relative};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn invalid() -> Failure {
    Failure::Invalid("Inconsistent Git observation".into())
}
fn records(bytes: &[u8]) -> Result<impl Iterator<Item = &str>> {
    let s = std::str::from_utf8(bytes)?;
    if !s.is_empty() && !s.ends_with('\0') {
        return Err(invalid());
    }
    Ok(s.split_terminator('\0'))
}
fn number<T: std::str::FromStr>(s: &str) -> Result<T> {
    s.parse().map_err(|_| invalid())
}
fn path_args<'a>(args: &mut Vec<&'a str>, paths: &[&'a str]) -> Result<()> {
    args.push("--");
    for &path in paths {
        relative(path)?;
        args.push(path);
    }
    Ok(())
}
fn oid(s: &str) -> Result<&str> {
    crate::valid_oid(s).then_some(s).ok_or_else(invalid)
}
fn utf(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(invalid)
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

/// Check every ancestor without following links. A final symlink is a Git blob.
fn location(root: &Path, name: &str) -> Result<PathBuf> {
    relative(name)?;
    // A trailing slash (or "/.") makes lstat follow a final symlink.
    let normalized: PathBuf = Path::new(name).components().collect();
    let p = root.join(&normalized);
    let mut dir = root.to_owned();
    for component in normalized.parent().ok_or_else(invalid)?.components() {
        dir.push(component);
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.is_dir() => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(e.into()),
            _ => {
                return Err(Failure::Invalid(
                    "Path traverses a link or non-directory".into(),
                ));
            }
        }
    }
    Ok(p)
}
fn regular(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(m)),
        Ok(_) => Err(Failure::Invalid("Expected a regular file".into())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
