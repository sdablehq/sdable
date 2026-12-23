use super::*;
use worktree_git::{Baseline, Basis, Receipt, Target};

fn isolated_target(
    operation: &Operation,
    source: &Path,
    id: &str,
) -> Result<Target, GitMaterialError> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(GitMaterialError::WorkspaceIdentityMismatch(
            "invalid isolated worktree identifier".into(),
        ));
    }
    Ok(Target::bind(
        &worktree::Runner(operation),
        source,
        Path::new(".sdable/runtime/isolated"),
        id,
        &format!("sdable/isolated/{id}"),
    )?)
}

impl GitSession {
    pub(crate) fn ensure_isolated_worktree(
        &self,
        source: &Path,
        id: &str,
        commit: &str,
        previous: Option<&Receipt>,
    ) -> Result<Receipt, GitMaterialError> {
        self.with_operation("ensure_isolated_worktree")
            .with_write(source, |operation| {
                let target = isolated_target(operation, source, id)?;
                let runner = worktree::Runner(operation);
                self.git
                    .repositories
                    .ensure_workspace_writer_admission(target.path())?;
                let baseline = Baseline::Commit(commit);
                if let Some(previous) = previous {
                    target.reopen(&runner, commit, previous)?;
                    return Ok(previous.clone());
                }
                operation.provider_resources.invalidate(target.path())?;
                let checkout = target.ensure(&runner, baseline)?;
                Ok(target.receipt(&runner, &checkout)?)
            })
    }

    pub(crate) fn release_isolated_worktree<Guard>(
        &self,
        source: &Path,
        id: &str,
        receipt: &Receipt,
        authorize: impl FnOnce() -> Result<Guard, ErrorInput>,
    ) -> Result<(), GitMaterialError> {
        self.with_operation("release_isolated_worktree")
            .cleanup(source, |operation| {
                let target = isolated_target(operation, source, id)?;
                let runner = worktree::Runner(operation);
                self.git
                    .repositories
                    .ensure_workspace_writer_admission(target.path())?;
                let basis = Basis::Pinned(receipt);
                target.check_release(&runner, basis)?;
                let _guard = authorize().map_err(execution::owner_failure)?;
                Ok(target.release(&runner, basis, || {
                    operation.provider_resources.invalidate(target.path())
                })?)
            })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::git::tests::{committed_repo, exact_head, test_session};

    #[test]
    fn same_id_is_independent_across_owners_and_release_checks_active_use() {
        let root = committed_repo();
        let source = root.path();
        let oid = exact_head(source);
        let session = test_session();
        let change = session
            .ensure_workspace_at_commit(source, "version-a", &oid, None)
            .unwrap();
        let a = session
            .ensure_isolated_worktree(source, "version-a", &oid, None)
            .unwrap();
        let b = session
            .ensure_isolated_worktree(source, "version-b", &oid, None)
            .unwrap();
        assert_ne!(a.path, change.path);
        assert_ne!(a.branch, change.branch);
        fs::write(a.path.join("README.md"), "a").unwrap();
        fs::write(b.path.join("README.md"), "b").unwrap();
        assert_eq!(
            session
                .ensure_isolated_worktree(source, "version-a", &oid, Some(&a))
                .unwrap(),
            a
        );
        assert!(
            session
                .release_isolated_worktree(source, "version-a", &a, || Err::<(), _>(
                    ErrorInput::message("still open")
                ))
                .is_err()
        );
        assert_eq!(fs::read_to_string(a.path.join("README.md")).unwrap(), "a");
        session
            .release_isolated_worktree(source, "version-a", &a, || Ok(()))
            .unwrap();
        assert!(!a.path.exists());
        assert_eq!(fs::read_to_string(b.path.join("README.md")).unwrap(), "b");
        assert_eq!(
            session.verify_workspace(source, "version-a").unwrap(),
            change
        );
    }
}
