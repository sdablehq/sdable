#![cfg(test)]
use super::*;

pub(crate) fn test_git() -> Arc<Git> {
    static GIT: std::sync::OnceLock<Arc<Git>> = std::sync::OnceLock::new();
    Arc::clone(GIT.get_or_init(|| Git::new(crate::control_plane::process::command_executor())))
}

pub(crate) fn test_session() -> GitSession {
    test_git().session()
}

pub(super) fn fixture_output(source: &Path, args: &[&str]) -> Result<Output, ErrorInput> {
    let output = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(args)
        .output()
        .map_err(ErrorInput::from)?;
    if !output.status.success() {
        return Err(ErrorInput::message(format!(
            "Git fixture failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(output)
}

pub(super) fn git(source: &Path, args: &[&str]) {
    fixture_output(source, args).expect("git fixture");
}

pub(super) fn configure_identity(path: &Path) {
    git(path, &["config", "user.name", "Fixture User"]);
    git(path, &["config", "user.email", "fixture@example.test"]);
}

pub(super) fn committed_repo() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("temp folder");
    git(folder.path(), &["init"]);
    configure_identity(folder.path());
    fs::write(folder.path().join("README.md"), "clean\n").expect("readme");
    git(folder.path(), &["add", "README.md"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=SDable Test",
            "-c",
            "user.email=sdable@example.test",
            "commit",
            "-m",
            "initial",
        ],
    );
    folder
}

fn unborn_repo() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("temp folder");
    git(folder.path(), &["init", "-b", "main"]);
    configure_identity(folder.path());
    folder
}

pub(super) fn exact_head(source: &Path) -> String {
    test_session()
        .resolve_ref(source, "HEAD")
        .expect("exact HEAD")
}

pub(super) fn allocate_at_head(source: &Path, workspace_id: &str) -> ManagedWorktree {
    let head = exact_head(source);
    test_session()
        .allocate_worktree_at_commit(source, workspace_id, &head, None)
        .expect("allocate worktree")
}

fn ensure_at_head(source: &Path, workspace_id: &str) -> VerifiedWorkspace {
    let head = exact_head(source);
    test_session()
        .ensure_workspace_at_commit(source, workspace_id, &head, None)
        .expect("ensure workspace")
}

#[test]
fn observation_separates_clean_tracked_untracked_and_conflict_state() {
    let folder = committed_repo();
    let clean = test_session()
        .observe(folder.path())
        .expect("observe clean");
    assert!(!clean.dirty());
    assert!(clean.head.is_some());
    assert!(!clean.refs.is_empty());

    fs::write(folder.path().join("README.md"), "dirty\n").expect("edit");
    fs::write(folder.path().join("untracked.txt"), "new\n").expect("untracked");
    let dirty = test_session()
        .observe(folder.path())
        .expect("observe dirty");
    assert_eq!(dirty.tracked_changes, vec![PathBuf::from("README.md")]);
    assert_eq!(dirty.untracked, vec![PathBuf::from("untracked.txt")]);
    assert!(dirty.conflicts.is_empty());
}

#[test]
fn background_observation_does_not_contend_for_the_optional_index_lock() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-observe-lock");
    let git_dir = test_session()
        .read()
        .required_git_path(&managed.path, &["rev-parse", "--git-dir"])
        .expect("managed git dir");
    let lock = git_dir.join("index.lock");
    fs::write(&lock, "held by material writer\n").expect("index lock");

    let observation = test_session()
        .observe(&managed.path)
        .expect("read-only observation");

    assert!(!observation.dirty());
    fs::remove_file(lock).expect("remove lock");
    test_session()
        .remove_temporary_workspace(
            folder.path(),
            "attempt-observe-lock",
            managed.head.as_deref().unwrap(),
        )
        .expect("cleanup");
}

#[test]
fn unborn_repository_keeps_symbolic_target_and_allocates_orphan_worktree() {
    let folder = unborn_repo();
    let observation = test_session()
        .observe(folder.path())
        .expect("observe unborn");
    assert!(observation.is_unborn());
    assert_eq!(observation.branch.as_deref(), Some("main"));
    assert_eq!(
        test_session()
            .resolve_ref_or_unborn(folder.path(), "main")
            .expect("resolve unborn"),
        UNBORN_HEAD
    );

    let managed = test_session()
        .allocate_worktree_at_commit(folder.path(), "attempt-unborn", UNBORN_HEAD, Some("main"))
        .expect("allocate orphan worktree");
    assert!(managed.head.is_none());
    fs::write(managed.path.join("README.md"), "first change\n").expect("write worktree");
    git(&managed.path, &["add", "README.md"]);
    git(
        &managed.path,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.test",
            "commit",
            "-m",
            "feat: intermediate work",
        ],
    );
    fs::write(managed.path.join("archive.md"), "accepted\n").expect("archive material");
    let basis = test_session()
        .prepare_accept_commit_effect(
            &managed.path,
            UNBORN_HEAD,
            "feat: first change\n\nSDable-Accept: first-change",
        )
        .expect("prepare orphan worktree");
    let commit = test_session()
        .apply_accept_commit_effect(&managed.path, &basis)
        .expect("commit orphan worktree");
    assert_eq!(
        test_session()
            .read()
            .git_value(&managed.path, &["show", "-s", "--format=%P", &commit])
            .expect("Git query succeeds"),
        None
    );
    assert_eq!(
        test_session()
            .read()
            .git_value(&managed.path, &["rev-list", "--count", "HEAD"])
            .expect("Git query succeeds")
            .as_deref(),
        Some("1")
    );
    let branch = managed.branch.clone().expect("managed branch");
    let merged = test_session()
        .fast_forward_managed_branch(folder.path(), &branch, "main", UNBORN_HEAD, &commit)
        .expect("fast forward");
    assert_eq!(merged, commit);
    assert_eq!(
        fs::read_to_string(folder.path().join("README.md")).expect("merged file"),
        "first change\n"
    );
    assert!(
        test_session()
            .observe(folder.path())
            .expect("observe merged")
            .head
            .is_some()
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-unborn", &commit)
        .expect("cleanup");
}

#[test]
fn material_fingerprint_supports_unborn_worktree() {
    let folder = unborn_repo();
    let managed = test_session()
        .allocate_worktree_at_commit(
            folder.path(),
            "attempt-fingerprint-unborn",
            UNBORN_HEAD,
            Some("main"),
        )
        .expect("allocate orphan worktree");
    fs::write(managed.path.join("untracked.txt"), "new\n").expect("write worktree");
    let fingerprint = test_session()
        .material_fingerprint(&managed.path)
        .expect("fingerprint");
    assert!(fingerprint.starts_with("git-material:"));
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-fingerprint-unborn", UNBORN_HEAD)
        .expect("cleanup");
}

#[test]
fn clean_worktree_allocation_is_inside_visible_sdable_control() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-1");
    assert_eq!(
        managed.path,
        folder.path().join(".sdable/worktree/attempt-1")
    );
    assert!(
        managed
            .branch
            .as_deref()
            .is_some_and(|branch| branch.starts_with("sdable/"))
    );
    assert!(managed.path.join("README.md").is_file());
    let observation = test_session()
        .observe(folder.path())
        .expect("observe source");
    assert!(observation.untracked.is_empty());
}

#[test]
fn material_fingerprint_changes_for_tracked_and_untracked_material() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-fingerprint");
    let clean = test_session()
        .material_fingerprint(&managed.path)
        .expect("clean fingerprint");
    assert_eq!(
        clean,
        test_session()
            .material_fingerprint(&managed.path)
            .expect("repeat fingerprint")
    );

    fs::write(managed.path.join("README.md"), "changed\n").expect("tracked edit");
    let tracked = test_session()
        .material_fingerprint(&managed.path)
        .expect("tracked fingerprint");
    assert_ne!(tracked, clean);

    fs::write(managed.path.join("untracked.txt"), "new\n").expect("untracked edit");
    let untracked = test_session()
        .material_fingerprint(&managed.path)
        .expect("untracked fingerprint");
    assert_ne!(untracked, tracked);
    test_session()
        .remove_temporary_workspace(
            folder.path(),
            "attempt-fingerprint",
            managed.head.as_deref().unwrap(),
        )
        .expect("cleanup");
}

#[test]
fn dirty_source_does_not_pollute_exact_worktree_allocation() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    fs::write(folder.path().join("README.md"), "dirty\n").expect("edit");
    let managed = test_session()
        .allocate_worktree_at_commit(folder.path(), "attempt-1", &base, None)
        .expect("dirty source must not block exact allocation");
    assert_eq!(
        fs::read_to_string(managed.path.join("README.md")).expect("managed material"),
        "clean\n"
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("README.md")).expect("source material"),
        "dirty\n"
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "attempt-1", &base)
        .expect("cleanup");
}

#[test]
fn attempt_id_cannot_escape_worktree_root() {
    let folder = committed_repo();
    let head = exact_head(folder.path());
    let result =
        test_session().allocate_worktree_at_commit(folder.path(), "../escape", &head, None);
    assert!(matches!(
        result.unwrap_err().root_failure(),
        GitMaterialError::InvalidAttemptId(_)
    ));
}

#[test]
fn workspace_is_reused_only_after_git_identity_verification() {
    let folder = committed_repo();
    let first = ensure_at_head(folder.path(), "workspace-one");
    let second = ensure_at_head(folder.path(), "workspace-one");
    assert_eq!(first.path, second.path);
    assert_eq!(first.branch, second.branch);
    assert_eq!(first.common_dir, second.common_dir);
}

#[test]
fn existing_managed_worktree_at_another_commit_is_preserved() {
    let folder = committed_repo();
    let first_commit = exact_head(folder.path());
    let managed = test_session()
        .allocate_worktree_at_commit(
            folder.path(),
            "workspace-commit-mismatch",
            &first_commit,
            None,
        )
        .expect("allocate first commit");

    fs::write(folder.path().join("README.md"), "second commit\n").expect("edit source");
    git(folder.path(), &["add", "README.md"]);
    git(
        folder.path(),
        &[
            "-c",
            "user.name=SDable Test",
            "-c",
            "user.email=sdable@example.test",
            "commit",
            "-m",
            "second",
        ],
    );
    let second_commit = exact_head(folder.path());
    let error = test_session()
        .ensure_workspace_at_commit(
            folder.path(),
            "workspace-commit-mismatch",
            &second_commit,
            None,
        )
        .expect_err("a verified worktree at another commit must not be replaced");

    assert!(matches!(
        error.root_failure(),
        GitMaterialError::WorkspaceIdentityMismatch(_)
    ));
    assert_eq!(
        test_session()
            .resolve_ref(&managed.path, "HEAD")
            .expect("preserved worktree head"),
        first_commit
    );
    assert!(managed.path.is_dir());
    test_session()
        .remove_temporary_workspace(folder.path(), "workspace-commit-mismatch", &first_commit)
        .expect("cleanup");
}

#[test]
fn empty_unregistered_directory_is_preserved_without_original_allocation_ownership() {
    let folder = committed_repo();
    let path = workspace_path(folder.path(), "workspace-crash").expect("path");
    fs::create_dir_all(&path).expect("unowned empty directory");
    assert!(
        test_session()
            .ensure_workspace_at_commit(
                folder.path(),
                "workspace-crash",
                &exact_head(folder.path()),
                None,
            )
            .is_err()
    );
    assert!(path.is_dir());
    assert!(fs::read_dir(&path).unwrap().next().is_none());
}

#[test]
fn orphan_branch_crash_residue_is_recreated_when_still_at_base() {
    let folder = committed_repo();
    let branch = workspace_branch("workspace-orphan").expect("branch");
    git(folder.path(), &["branch", &branch, "HEAD"]);
    let workspace = ensure_at_head(folder.path(), "workspace-orphan");
    assert_eq!(workspace.branch, branch);
    assert!(workspace.path.is_dir());
}

#[test]
fn nonempty_unowned_collision_is_never_deleted() {
    let folder = committed_repo();
    let path = workspace_path(folder.path(), "workspace-collision").expect("path");
    fs::create_dir_all(&path).expect("collision directory");
    fs::write(path.join("user.txt"), "keep\n").expect("collision material");
    let head = exact_head(folder.path());
    let error = test_session()
        .ensure_workspace_at_commit(folder.path(), "workspace-collision", &head, None)
        .expect_err("unowned collision must block");
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::CommandFailed(_) | GitMaterialError::WorkspaceIdentityMismatch(_)
    ));
    assert_eq!(fs::read_to_string(path.join("user.txt")).unwrap(), "keep\n");
}

#[cfg(unix)]
#[test]
fn symbolic_link_workspace_boundary_is_rejected() {
    let folder = committed_repo();
    let outside = tempfile::tempdir().expect("outside");
    fs::create_dir_all(folder.path().join(".sdable/worktree")).expect("managed root");
    std::os::unix::fs::symlink(
        outside.path(),
        folder.path().join(".sdable/worktree/workspace-link"),
    )
    .expect("symlink");
    let error = test_session()
        .verify_workspace(folder.path(), "workspace-link")
        .expect_err("symlink boundary must fail");
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::WorkspaceIdentityMismatch(_)
    ));
}

#[test]
fn managed_worktree_cleanup_cannot_escape_sdable_root() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-cleanup");
    test_session()
        .remove_temporary_workspace(
            folder.path(),
            "attempt-cleanup",
            managed.head.as_deref().unwrap(),
        )
        .expect("remove");
    assert!(!managed.path.exists());
    let branch_check = Command::new("git")
        .arg("-C")
        .arg(folder.path())
        .args([
            "show-ref",
            "--verify",
            "--quiet",
            "refs/heads/sdable/attempt-cleanup",
        ])
        .status()
        .expect("branch check");
    assert!(!branch_check.success());
    assert!(matches!(
        test_session()
            .remove_temporary_workspace(
                folder.path(),
                "../README.md",
                managed.head.as_deref().unwrap()
            )
            .unwrap_err()
            .root_failure(),
        GitMaterialError::InvalidAttemptId(_)
    ));
}

#[test]
fn linked_worktree_resources_identify_entry_and_full_native_permission_roots() {
    let folder = committed_repo();
    let managed = allocate_at_head(folder.path(), "attempt-agent-protection");
    let protection = test_session()
        .workspace_resources(&managed.path)
        .unwrap()
        .unwrap();
    let verified = test_session()
        .verify_workspace(folder.path(), "attempt-agent-protection")
        .unwrap();
    assert_eq!(protection.workspace, verified.path);
    assert_eq!(protection.git_dir, verified.git_dir);
    assert_eq!(protection.common_dir, verified.common_dir);
    assert_eq!(protection.entry, verified.path.join(".git"));
    let roots = protection.writable_roots();
    assert!(roots.contains(&verified.common_dir));
    assert!(roots.contains(&verified.git_dir));
}

#[test]
fn ephemeral_test_workspace_uses_the_ref_without_consuming_dirty_source_material() {
    let folder = committed_repo();
    let base = exact_head(folder.path());
    fs::write(folder.path().join("README.md"), "dirty source\n").expect("dirty source");
    let managed = test_session()
        .allocate_ephemeral_worktree(folder.path(), "setup-test", &base, None)
        .expect("allocate test workspace");
    assert_eq!(
        fs::read_to_string(managed.path.join("README.md")).expect("test material"),
        "clean\n"
    );
    test_session()
        .remove_temporary_workspace(folder.path(), "setup-test", &base)
        .expect("cleanup");
}

#[path = "tests/checkout_boundaries.rs"]
mod checkout_boundaries;

#[path = "tests/integration.rs"]
mod integration;

#[path = "tests/identity.rs"]
mod identity;

#[path = "tests/lfs.rs"]
mod lfs;
