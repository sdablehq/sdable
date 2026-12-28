use super::object_read::GitTreeEntry;
use super::*;
mod binding;
#[cfg(test)]
mod e2e;
mod guard;
mod network;
mod objects;
mod progress;
mod protocol;
use progress::Progress;
mod receipts;
mod resources;
mod restore;
mod retained;
mod transfer;
pub use objects::run_if_requested;
use objects::*;
pub(crate) use resources::{Inventory, Request};

fn require_capacity(root: &Path, bytes: u64) -> Result<(), GitMaterialError> {
    sdable_core::storage_compatibility::preflight_storage_space(root, bytes)
        .map_err(|e| GitMaterialError::ReadFailed(e.to_string()))
}

fn unsupported(detail: impl Into<String>) -> GitMaterialError {
    GitMaterialError::UnsupportedExtension {
        operation: "checkout".into(),
        extension: detail.into(),
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Resource {
    pub path: PathBuf,
    pub oid: String,
    pub size: u64,
    pub available: bool,
    pub state: String,
}
impl Resource {
    fn pointer(&self) -> Pointer {
        Pointer {
            oid: self.oid.clone(),
            size: self.size,
        }
    }
}

impl Operation {
    pub(super) fn check_checkout_filters(
        &self,
        source: &Path,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        let tree = self.list_tree(source, commit, true)?;
        self.check_tree_filters(source, commit, &tree)
    }

    pub(super) fn check_tree_filters(
        &self,
        source: &Path,
        commit: &str,
        tree: &[GitTreeEntry],
    ) -> Result<(), GitMaterialError> {
        let files = self.tree_resources(source, commit, tree)?;
        for file in files {
            if !self.runtime()?.managed() || !file.available {
                return Err(unsupported(format!(
                    "Git LFS file {:?} ({} bytes) is unavailable for {}. Open Storage & resources to restore the file.",
                    file.path, file.size, commit
                )));
            }
        }
        Ok(())
    }

    pub(super) fn tree_resources(
        &self,
        source: &Path,
        commit: &str,
        tree: &[GitTreeEntry],
    ) -> Result<Vec<Resource>, GitMaterialError> {
        let regular: Vec<_> = tree
            .iter()
            .filter(|entry| matches!(entry.mode.as_str(), "100644" | "100755"))
            .collect();
        let mut result = Vec::new();
        let mut verified = std::collections::BTreeMap::new();
        let mut store = None;
        for entries in regular.chunks(2048) {
            let names: Vec<_> = entries.iter().map(|entry| entry.path.as_path()).collect();
            let attrs = self.lfs_attributes(source, Some(commit), &names)?;
            for (entry, tracked) in entries.iter().zip(attrs) {
                if !tracked {
                    continue;
                }
                let size = self
                    .git_value(source, &["cat-file", "-s", &entry.object])?
                    .and_then(|v| v.parse::<usize>().ok())
                    .ok_or_else(|| GitMaterialError::ReadFailed("Invalid blob length".into()))?;
                if size == 0 {
                    continue;
                }
                let malformed = || {
                    unsupported(format!(
                        "Expected a standard Git LFS pointer at {:?}. Review its tracking rule before continuing.",
                        entry.path
                    ))
                };
                if size > LIMIT {
                    return Err(malformed());
                }
                let ptr = Pointer::parse(&self.read_blob(source, &entry.object)?)
                    .ok_or_else(malformed)?;
                if store.is_none() {
                    store = Some(self.lfs_store(source)?)
                }
                let available = *verified
                    .entry((ptr.oid.clone(), ptr.size))
                    .or_insert_with(|| ptr.verified(store.as_ref().unwrap()).is_ok());
                result.push(Resource {
                    path: entry.path.clone(),
                    oid: ptr.oid,
                    size: ptr.size,
                    available,
                    state: if available { "stored" } else { "missing" }.into(),
                });
            }
        }
        Ok(result)
    }

    fn lfs_attributes(
        &self,
        source: &Path,
        commit: Option<&str>,
        paths: &[&Path],
    ) -> Result<Vec<bool>, GitMaterialError> {
        self.read_lfs_attributes(source, commit, paths, false)
    }

    fn read_lfs_attributes(
        &self,
        source: &Path,
        commit: Option<&str>,
        paths: &[&Path],
        cached: bool,
    ) -> Result<Vec<bool>, GitMaterialError> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for path in paths {
            input.extend_from_slice(path.as_os_str().as_encoded_bytes());
            input.push(0);
        }
        let mut args = vec!["check-attr", "--stdin", "-z", "filter"];
        if cached {
            args.insert(1, "--cached");
        }
        let target;
        if let Some(commit) = commit {
            target = format!("--source={commit}");
            args.insert(1, &target)
        }
        let output = self.git_input(source, &args, input)?;
        let invalid = || GitMaterialError::ReadFailed("Incomplete Git filter attributes".into());
        let mut fields = output
            .strip_suffix(b"\0")
            .ok_or_else(invalid)?
            .split(|b| *b == 0);
        let mut result = Vec::new();
        for path in paths {
            if fields.next() != Some(path.as_os_str().as_encoded_bytes())
                || fields.next() != Some(b"filter")
            {
                return Err(invalid());
            }
            result.push(fields.next().ok_or_else(invalid)? == b"lfs");
        }
        if fields.next().is_some() {
            return Err(invalid());
        }
        Ok(result)
    }

    pub(super) fn verify_lfs_checkout(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        if commit == UNBORN_HEAD {
            return Ok(());
        }
        let tree = self.list_tree(path, commit, true)?;
        for item in self.tree_resources(path, commit, &tree)? {
            let file = safe_file(path, &item.path).map_err(cleanup_read_failure)?;
            if !item.available
                || copy_digest(file, std::io::sink()).map_err(cleanup_read_failure)?
                    != item.pointer()
            {
                return Err(unsupported(format!(
                    "Project file {:?} is not fully restored for {}. Check Storage & resources before continuing.",
                    item.path, commit
                )));
            }
        }
        Ok(())
    }
}
fn safe_file(root: &Path, relative: &Path) -> std::io::Result<fs::File> {
    if relative
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(invalid("Invalid file path"));
    }
    let root = root.canonicalize()?;
    let full = root.join(relative);
    if full.canonicalize()? != full {
        return Err(invalid("Unexpected link in file path"));
    }
    open_file(&full)
}

impl GitSession {
    pub(crate) fn verify_lfs_checkout(
        &self,
        path: &Path,
        commit: &str,
    ) -> Result<(), GitMaterialError> {
        self.read().verify_lfs_checkout(path, commit)
    }
}
