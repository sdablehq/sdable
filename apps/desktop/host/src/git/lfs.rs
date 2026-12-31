use super::object_read::GitTreeEntry;
use super::*;
mod binding;
mod captured;
#[cfg(test)]
mod e2e;
mod guard;
mod network;
mod objects;
mod progress;
use progress::Progress;
mod receipts;
mod remotes;
mod resources;
mod restore;
mod retained;
mod transfer;
use objects::*;
pub(crate) use resources::{Inventory, Request};

fn require_capacity(root: &Path, bytes: u64) -> Result<(), GitMaterialError> {
    sdable_core::storage_compatibility::preflight_storage_space(root, bytes)
        .map_err(|e| GitMaterialError::ReadFailed(e.to_string()))
}

fn unavailable(detail: impl Into<String>) -> GitMaterialError {
    GitMaterialError::FileUnavailable(detail.into())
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

use inventory::Source;
pub(super) use inventory::safe_file;

impl Source for Operation {
    fn use_client(&self) -> Result<bool, GitMaterialError> {
        #[cfg(test)]
        if !self.runtime()?.managed() {
            return Ok(false);
        }
        self.runtime()?.lfs_client()?;
        Ok(true)
    }
    fn store(&self, path: &Path) -> Result<PathBuf, GitMaterialError> {
        self.lfs_store(path)
    }
    fn blob(&self, path: &Path, id: &str) -> Result<Vec<u8>, GitMaterialError> {
        self.read_blob(path, id)
    }
    fn captured(
        &self,
        path: &Path,
        revision: &str,
    ) -> Result<std::collections::BTreeSet<PathBuf>, GitMaterialError> {
        self.captured_paths(path, revision)
    }
    fn tracked(&self) {
        self.lfs_material
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
    fn malformed(path: &Path) -> GitMaterialError {
        unavailable(format!(
            "Expected a standard Git LFS pointer at {path:?}. Review its tracking rule before continuing."
        ))
    }
    fn io(error: std::io::Error) -> GitMaterialError {
        cleanup_read_failure(error)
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
                return Err(unavailable(format!(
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
        Ok(inventory::scan(self, source, commit, tree)?
            .into_iter()
            .map(|file| Resource {
                path: file.path,
                oid: file.pointer.oid,
                size: file.pointer.size,
                available: file.available,
                state: if file.available { "stored" } else { "missing" }.into(),
            })
            .collect())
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
        let files = self.tree_resources(path, commit, &tree)?;
        for item in &files {
            if !inventory::matches_content(path, &item.path, &item.pointer())
                .map_err(cleanup_read_failure)?
                || !item.available
            {
                return Err(unavailable(format!(
                    "Project file {:?} is not fully restored for {}. Check Storage & resources before continuing.",
                    item.path, commit
                )));
            }
        }
        self.remember_managed_paths(path, commit, &files)
    }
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
