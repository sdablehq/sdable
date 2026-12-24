#![cfg(test)]
use super::*;
use crate::git::tests::committed_repo;
use sdable_core::git_material::GitObservation;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn test_session() -> GitSession {
    Git::new(crate::control_plane::process::command_executor()).session()
}

struct CountingExecutor(Arc<AtomicUsize>);

impl sdable_core::command_execution::CommandExecutor for CountingExecutor {
    fn output(
        &self,
        command: std::process::Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, sdable_core::error::ErrorInput> {
        self.0.fetch_add(1, Ordering::SeqCst);
        crate::control_plane::process::command_executor().output(command, input, timeout, lease)
    }
}

fn observation() -> GitObservation {
    GitObservation {
        head: Some("a".repeat(40)),
        branch: Some("main".into()),
        refs: Vec::new(),
        tracked_changes: Vec::new(),
        untracked: Vec::new(),
        conflicts: Vec::new(),
    }
}

#[test]
fn repeated_display_reads_reuse_one_snapshot_with_its_observation_time() {
    let folder = committed_repo();
    let session = test_session();
    let first = session
        .observe_display(folder.path())
        .expect("fresh display observation");
    assert_eq!(first.source, DisplaySource::FreshObservation);
    let second = session
        .observe_display(folder.path())
        .expect("reused display observation");
    assert_eq!(second.source, DisplaySource::ReusedSnapshot);
    assert_eq!(first.observed_at_ms, second.observed_at_ms);
    assert_eq!(first.repository, second.repository);
    assert_eq!(first.workspace, second.workspace);
    assert_eq!(first.basis, second.basis);
    assert_eq!(first.observation, second.observation);
}

#[test]
fn reuse_starts_no_new_git_observation_process() {
    let folder = committed_repo();
    let calls = Arc::new(AtomicUsize::new(0));
    let git = Git::new(Arc::new(CountingExecutor(Arc::clone(&calls))));
    let session = git.session();
    session.observe_display(folder.path()).expect("fresh");
    let observed_processes = calls.load(Ordering::SeqCst);
    assert!(
        observed_processes > 0,
        "the first display read starts real Git observation commands"
    );
    session.observe_display(folder.path()).expect("reused");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        observed_processes,
        "a reused snapshot must not start another Git observation process"
    );
}

#[test]
fn alias_and_real_path_share_the_canonical_workspace_key() {
    let folder = committed_repo();
    let aliases = tempfile::tempdir().expect("alias parent");
    let alias = aliases.path().join("workspace");
    #[cfg(unix)]
    std::os::unix::fs::symlink(folder.path(), &alias).expect("alias");
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd.exe")
            .current_dir(aliases.path())
            .args(["/d", "/c", "mklink", "/J", "workspace"])
            .arg(folder.path())
            .output()
            .unwrap()
            .status
            .success()
    );
    let session = test_session();
    let observed = session.observe_display(&alias).expect("alias observation");
    let reused = session
        .observe_display(folder.path())
        .expect("canonical observation");
    assert_eq!(reused.source, DisplaySource::ReusedSnapshot);
    assert_eq!(observed.workspace, reused.workspace);
}

#[test]
fn a_successful_host_write_invalidates_the_repository_snapshot() {
    let folder = committed_repo();
    let session = test_session();
    let _first = session.observe_display(folder.path()).expect("fresh");
    let reused = session.observe_display(folder.path()).expect("reused");
    assert_eq!(reused.source, DisplaySource::ReusedSnapshot);
    session
        .with_write(folder.path(), |_| Ok(()))
        .expect("successful Host write");
    let after_write = session.observe_display(folder.path()).expect("after write");
    assert_eq!(
        after_write.source,
        DisplaySource::FreshObservation,
        "a successful write must force the next display read to observe again"
    );
}

#[test]
fn exact_material_fingerprint_does_not_read_a_display_snapshot() {
    let folder = committed_repo();
    let session = test_session();
    let _display = session
        .observe_display(folder.path())
        .expect("display read");
    let clean = session
        .material_fingerprint(folder.path())
        .expect("clean exact fingerprint");
    fs::write(
        folder.path().join("README.md"),
        "changed after the display read\n",
    )
    .expect("edit");
    let changed = session
        .material_fingerprint(folder.path())
        .expect("changed exact fingerprint");
    assert_ne!(
        clean, changed,
        "exact material never reuses the earlier display observation"
    );
}

#[test]
fn expired_or_invalidated_entries_are_not_returned() {
    let workspace = PathBuf::from("/workspace/expired");
    let common = PathBuf::from("/repository");
    let cache = DisplaySnapshots::with_ttl(Duration::ZERO);
    let epoch = cache.epoch();
    cache.store(&common, &workspace, observation(), epoch);
    assert!(cache.fresh(&workspace).is_none(), "zero TTL expires");

    let cache = DisplaySnapshots::with_ttl(Duration::from_secs(30));
    let epoch = cache.epoch();
    cache.store(&common, &workspace, observation(), epoch);
    assert!(cache.fresh(&workspace).is_some());
    cache.invalidate_repository(&common);
    assert!(cache.fresh(&workspace).is_none(), "repository invalidation");

    let epoch = cache.epoch();
    cache.store(&common, &workspace, observation(), epoch);
    cache.invalidate_workspace(&workspace);
    assert!(cache.fresh(&workspace).is_none(), "workspace invalidation");

    let epoch = cache.epoch();
    cache.store(&common, &workspace, observation(), epoch);
    cache.clear();
    assert!(
        cache.fresh(&workspace).is_none(),
        "storage close invalidation"
    );
}

#[test]
fn an_observation_that_started_before_a_write_is_not_published() {
    let workspace = PathBuf::from("/workspace/race");
    let common = PathBuf::from("/repository");
    let cache = DisplaySnapshots::with_ttl(Duration::from_secs(30));
    let observed_epoch = cache.epoch();
    cache.invalidate_repository(&common);
    cache.store(&common, &workspace, observation(), observed_epoch);
    assert!(
        cache.fresh(&workspace).is_none(),
        "older facts must not be republished after a successful write"
    );
    let epoch = cache.epoch();
    cache.store(&common, &workspace, observation(), epoch);
    assert!(cache.fresh(&workspace).is_some());
}
