use super::*;
use std::{
    collections::BTreeSet,
    io::{self, Write},
};

// Like an Orca checkpoint, a verified tree can outlive the configuration
// that named its LFS filter. Never persist or replay the configured command.
// Keep facts per immutable revision and path, not globally by filter name.
impl Operation {
    pub(super) fn captured_paths(
        &self,
        source: &Path,
        revision: &str,
    ) -> Result<BTreeSet<PathBuf>, GitMaterialError> {
        if !valid_oid(revision) {
            return Ok(BTreeSet::new());
        }
        let root = self.git_common_directory(source)?;
        let input = match directories(&root, &["sdable-lfs-versions"], false)
            .and_then(|dir| open_file(&dir.join(revision)))
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
            Err(e) => return Err(cleanup_read_failure(e)),
        };
        serde_json::from_reader(input)
            .map_err(|_| unavailable("Invalid record of managed file paths"))
    }

    pub(super) fn remember_managed_paths(
        &self,
        path: &Path,
        revision: &str,
        files: &[Resource],
    ) -> Result<(), GitMaterialError> {
        if self.permit.is_none()
            || files.is_empty()
            || !valid_oid(revision)
            || !self.runtime()?.managed()
        {
            return Ok(());
        }
        let mut saved = self.captured_paths(path, revision)?;
        let n = saved.len();
        saved.extend(files.iter().map(|f| f.path.clone()));
        if saved.len() == n {
            return Ok(());
        }
        let root = self.git_common_directory(path)?;
        let dir =
            directories(&root, &["sdable-lfs-versions"], true).map_err(cleanup_read_failure)?;
        let data = serde_json::to_vec(&saved).map_err(|_| exact_material::changed())?;
        let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(cleanup_read_failure)?;
        tmp.write_all(&data)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(cleanup_read_failure)?;
        tmp.persist(dir.join(revision))
            .map_err(|e| cleanup_read_failure(e.error))?;
        Ok(())
    }
}
