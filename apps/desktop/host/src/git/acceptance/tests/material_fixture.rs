#![cfg(test)]
use super::*;
use crate::git::checkout_snapshot;
use crate::git::integration::tests::CheckoutSnapshot;

pub(super) const WORKSPACE_ID: &str = "accept-material-operation-state";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct State {
    checkout: CheckoutSnapshot,
    original_head: Option<Vec<u8>>,
}

pub(super) fn state(path: &Path) -> State {
    let git_dir = PathBuf::from(git(path, &["rev-parse", "--absolute-git-dir"]));
    State {
        checkout: checkout_snapshot(path),
        original_head: match fs::read(git_dir.join("ORIG_HEAD")) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => panic!("read fixture ORIG_HEAD: {error}"),
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Consumer {
    Snapshot,
    Install,
    Seal,
}

pub(super) struct Fixture {
    _repository: tempfile::TempDir,
    _private: tempfile::TempDir,
    pub(super) source: PathBuf,
    pub(super) workspace: PathBuf,
    pub(super) head: String,
    pub(super) fingerprint: String,
    pub(super) commit: String,
    pub(super) temporary_index: PathBuf,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let repository = repository();
        let source = repository.path().canonicalize().unwrap();
        let head = git(&source, &["rev-parse", "HEAD"]);
        let workspace = test_session()
            .ensure_workspace_at_commit(&source, WORKSPACE_ID, &head, None)
            .unwrap()
            .path;
        test_session()
            .verify_workspace_for(&source, WORKSPACE_ID, WorkspaceUse::SettledMaterial)
            .unwrap();
        let fingerprint = test_session().material_fingerprint(&workspace).unwrap();
        let tree = git(&workspace, &["rev-parse", "HEAD^{tree}"]);
        let commit = test_session()
            .commit_accept_tree(&workspace, &tree, &head, "Accept fixture exact material")
            .unwrap();
        let private = tempfile::tempdir().unwrap();
        let temporary_index = private.path().join("owner-index");
        Self {
            _repository: repository,
            _private: private,
            source,
            workspace,
            head,
            fingerprint,
            commit,
            temporary_index,
        }
    }

    pub(super) fn call(
        &self,
        consumer: Consumer,
        session: &GitSession,
    ) -> Result<String, GitMaterialError> {
        match consumer {
            Consumer::Snapshot => session.snapshot_accept_material(
                &self.workspace,
                &self.fingerprint,
                &self.temporary_index,
            ),
            Consumer::Install => session
                .install_accept_commit(&self.workspace, &self.head, &self.commit)
                .map(|()| self.commit.clone()),
            Consumer::Seal => session
                .seal_accept_material(
                    &self.workspace,
                    &self.head,
                    &self.fingerprint,
                    &self.commit,
                    &self.temporary_index,
                )
                .map(|()| self.commit.clone()),
        }
    }

    pub(super) fn private_index_removed(&self) -> bool {
        !self.temporary_index.exists() && !self.temporary_index.with_extension("lock").exists()
    }
}
