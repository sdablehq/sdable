#![cfg(test)]
use super::*;
use crate::git::tests::{committed_repo, git};
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingExecutor {
    calls: AtomicUsize,
    native: Arc<dyn CommandExecutor>,
}
impl CommandExecutor for CountingExecutor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.native.output(command, input, timeout, lease)
    }

    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.native
            .output_cleanup(command, input, timeout, lease, observer)
    }

    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.native
            .output_observed(command, input, timeout, lease, observer)
    }

    fn deadline(&self) -> Option<Instant> {
        self.native.deadline()
    }
}
fn owner() -> (Arc<Git>, Arc<CountingExecutor>) {
    let executor = Arc::new(CountingExecutor {
        calls: AtomicUsize::new(0),
        native: crate::control_plane::process::command_executor(),
    });
    (Git::new(executor.clone()), executor)
}

#[test]
fn provider_resources_reuse_across_sessions_and_keep_linked_common_dir() {
    let source = committed_repo();
    let (owner, executor) = owner();
    let managed = owner
        .session()
        .allocate_worktree_at_commit(
            source.path(),
            "resource-reuse",
            &owner.session().resolve_ref(source.path(), "HEAD").unwrap(),
            None,
        )
        .unwrap();
    let first = owner
        .session()
        .provider_workspace_resources(&managed.path)
        .unwrap()
        .unwrap();
    let cold = executor.calls.load(Ordering::SeqCst);
    assert!(cold > 0);
    assert_ne!(first.git_dir, first.common_dir);
    assert!(first.writable_roots().contains(&first.common_dir));
    for _ in 0..3 {
        assert_eq!(
            owner
                .session()
                .provider_workspace_resources(&managed.path)
                .unwrap(),
            Some(first.clone())
        );
    }
    assert_eq!(executor.calls.load(Ordering::SeqCst), cold);
    owner.session().workspace_resources(&managed.path).unwrap();
    assert!(executor.calls.load(Ordering::SeqCst) > cold);
}

#[test]
fn failed_discovery_is_not_cached_and_external_silent_changes_are_not_probed() {
    let source = committed_repo();
    let (owner, executor) = owner();
    let entry = source.path().join(".git");
    let saved = source.path().join("saved-git");
    fs::rename(&entry, &saved).unwrap();
    fs::write(&entry, "invalid git entry\n").unwrap();
    assert!(
        owner
            .session()
            .provider_workspace_resources(source.path())
            .is_err()
    );
    fs::remove_file(&entry).unwrap();
    fs::rename(&saved, &entry).unwrap();
    let resources = owner
        .session()
        .provider_workspace_resources(source.path())
        .unwrap();
    let cold = executor.calls.load(Ordering::SeqCst);
    fs::rename(&entry, &saved).unwrap();
    assert_eq!(
        owner
            .session()
            .provider_workspace_resources(source.path())
            .unwrap(),
        resources
    );
    assert_eq!(executor.calls.load(Ordering::SeqCst), cold);
    fs::rename(&saved, &entry).unwrap();
}

#[test]
fn owned_cleanup_invalidates_only_the_removed_workspace() {
    let source = committed_repo();
    let (owner, executor) = owner();
    let session = owner.session();
    let head = session.resolve_ref(source.path(), "HEAD").unwrap();
    let managed = session
        .allocate_worktree_at_commit(source.path(), "resource-cleanup", &head, None)
        .unwrap();
    let project = session.provider_workspace_resources(source.path()).unwrap();
    session.provider_workspace_resources(&managed.path).unwrap();
    session
        .remove_temporary_workspace(source.path(), "resource-cleanup", &head)
        .unwrap();
    let before = executor.calls.load(Ordering::SeqCst);
    assert_eq!(
        session.provider_workspace_resources(source.path()).unwrap(),
        project
    );
    assert_eq!(executor.calls.load(Ordering::SeqCst), before);
    assert!(session.provider_workspace_resources(&managed.path).is_err());
    let new = session
        .allocate_worktree_at_commit(source.path(), "resource-cleanup", &head, None)
        .unwrap();
    assert_eq!(
        session
            .provider_workspace_resources(&new.path)
            .unwrap()
            .unwrap()
            .workspace,
        new.path.canonicalize().unwrap()
    );
}

#[test]
fn project_initialization_invalidates_a_cached_non_git_result() {
    let source = tempfile::tempdir().unwrap();
    let (owner, _) = owner();
    assert_eq!(
        owner
            .session()
            .provider_workspace_resources(source.path())
            .unwrap(),
        None
    );
    owner.session().initialize(source.path(), true).unwrap();
    assert!(
        owner
            .session()
            .provider_workspace_resources(source.path())
            .unwrap()
            .is_some()
    );
    git(source.path(), &["status", "--porcelain"]);
}

#[test]
fn execution_directory_and_permissions_share_the_verified_workspace_slot() {
    let source = committed_repo();
    let (owner, executor) = owner();
    let session = owner.session();
    let head = session.resolve_ref(source.path(), "HEAD").unwrap();
    let managed = session
        .allocate_worktree_at_commit(source.path(), "execution-reuse", &head, None)
        .unwrap();
    let first = session
        .execution_workspace_directory(source.path(), "execution-reuse")
        .unwrap();
    let cold = executor.calls.load(Ordering::SeqCst);
    for _ in 0..3 {
        assert_eq!(
            owner
                .session()
                .execution_workspace_directory(source.path(), "execution-reuse")
                .unwrap(),
            first
        );
        assert_eq!(
            owner
                .session()
                .provider_workspace_resources(&managed.path)
                .unwrap()
                .unwrap()
                .workspace,
            first
        );
    }
    assert_eq!(executor.calls.load(Ordering::SeqCst), cold);
    session
        .remove_temporary_workspace(source.path(), "execution-reuse", &head)
        .unwrap();
    assert!(
        session
            .execution_workspace_directory(source.path(), "execution-reuse")
            .is_err()
    );
}
