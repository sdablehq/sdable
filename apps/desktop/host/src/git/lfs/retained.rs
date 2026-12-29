use super::*;
use std::io::{self, Read, Write};

// Uncommitted edits have no Git reference. Keep their data outside the
// namespace pruned by git-lfs, together with a local-only export receipt.
#[derive(Serialize, Deserialize)]
struct Saved {
    path: PathBuf,
    pointer: Pointer,
}

fn root(store: &Path, create: bool) -> io::Result<PathBuf> {
    directories(store, &["sdable", "retained-v1"], create)
}

pub(super) fn retain(
    store: &Path,
    workspace: &Path,
    path: &Path,
    pointer: &Pointer,
) -> Result<(), GitMaterialError> {
    let root = root(store, true).map_err(cleanup_read_failure)?;
    if pointer.verified(&root).is_err() {
        require_capacity(&root, pointer.size)?;
        pointer
            .save(
                &root,
                safe_file(workspace, path).map_err(cleanup_read_failure)?,
            )
            .map_err(cleanup_read_failure)?;
    }
    let bytes = serde_json::to_vec(&Saved {
        path: path.to_owned(),
        pointer: pointer.clone(),
    })
    .map_err(|_| GitMaterialError::ReadFailed("Could not record the retained file".into()))?;
    let dir = directories(&root, &["files"], true).map_err(cleanup_read_failure)?;
    let dest = dir.join(exact_material::digest(&bytes));
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(cleanup_read_failure)?;
    tmp.write_all(&bytes).map_err(cleanup_read_failure)?;
    tmp.as_file().sync_all().map_err(cleanup_read_failure)?;
    tmp.persist(&dest)
        .map_err(|e| cleanup_read_failure(e.error))?;
    fs::File::open(&dir)
        .and_then(|f| f.sync_all())
        .map_err(cleanup_read_failure)?;
    Ok(())
}

pub(super) fn list(store: &Path) -> io::Result<Vec<Resource>> {
    let dir = match root(store, false).and_then(|root| directories(&root, &["files"], false)) {
        Ok(dir) => dir,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut result = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name
            .to_str()
            .filter(|n| n.len() == 64 && n.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            continue;
        };
        let mut bytes = Vec::new();
        open_file(&entry.path())?
            .take(32768)
            .read_to_end(&mut bytes)?;
        if exact_material::digest(&bytes) != name {
            return Err(invalid("Retained file receipt changed"));
        }
        let saved: Saved =
            serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid retained file receipt"))?;
        result.push(Resource {
            path: saved.path,
            oid: saved.pointer.oid,
            size: saved.pointer.size,
            state: "retained".into(),
            available: true,
        });
    }
    result.sort_by(|a, b| (&a.path, &a.oid).cmp(&(&b.path, &b.oid)));
    Ok(result)
}

pub(super) fn read(store: &Path, path: &Path, ptr: &Pointer) -> io::Result<fs::File> {
    if !list(store)?
        .iter()
        .any(|item| item.path == path && item.pointer() == *ptr)
    {
        return Err(invalid("Retained copy unavailable"));
    }
    ptr.verified(&root(store, false)?)
}
