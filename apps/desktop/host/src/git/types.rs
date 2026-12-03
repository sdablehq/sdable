use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedWorktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub target_ref: String,
    pub head: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedWorkspace {
    pub id: String,
    pub path: PathBuf,
    pub branch: String,
    pub head: Option<String>,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitWorkspaceResources {
    pub(crate) workspace: PathBuf,
    pub(crate) common_dir: PathBuf,
    pub(crate) git_dir: PathBuf,
    pub(crate) entry: PathBuf,
}
impl GitWorkspaceResources {
    pub(crate) fn writable_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.git_dir.clone(), self.common_dir.clone()];
        roots.sort();
        roots.dedup();
        roots
    }
}
