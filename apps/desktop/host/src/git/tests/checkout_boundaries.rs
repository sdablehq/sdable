#![cfg(test)]
use super::*;

#[test]
fn exact_allocation_does_not_follow_a_moved_ref_or_modify_source_index() {
    let repo = committed_repo();
    let head = test_session().resolve_ref(repo.path(), "HEAD").unwrap();
    fs::write(repo.path().join("README.md"), "new committed material").unwrap();
    git(repo.path(), &["add", "README.md"]);
    git(
        repo.path(),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "advance",
        ],
    );
    fs::write(repo.path().join("README.md"), "staged external edit").unwrap();
    git(repo.path(), &["add", "README.md"]);
    fs::write(repo.path().join("external.txt"), "untracked external edit").unwrap();
    let before = fixture_output(repo.path(), &["diff", "--cached", "--binary"])
        .unwrap()
        .stdout;
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), "exact-boundary", &head, None)
        .unwrap();
    assert_eq!(workspace.head.as_deref(), Some(head.as_str()));
    assert_eq!(
        fs::read_to_string(workspace.path.join("README.md")).unwrap(),
        "clean\n"
    );
    assert!(!workspace.path.join("external.txt").exists());
    assert_eq!(
        fixture_output(repo.path(), &["diff", "--cached", "--binary"])
            .unwrap()
            .stdout,
        before
    );
    assert!(
        test_session()
            .ensure_workspace_at_commit(repo.path(), "invalid-ref", "HEAD", None)
            .is_err()
    );
}

#[test]
fn nonexistent_complete_oid_is_rejected_without_changing_source_or_index() {
    let repo = committed_repo();
    let head = exact_head(repo.path());
    let missing_commit = "f".repeat(head.len());
    assert!(fixture_output(repo.path(), &["cat-file", "-e", &missing_commit]).is_err());
    fs::write(repo.path().join("README.md"), "staged external edit").unwrap();
    git(repo.path(), &["add", "README.md"]);
    fs::write(repo.path().join("README.md"), "unstaged external edit").unwrap();
    fs::write(repo.path().join("external.txt"), "untracked external edit").unwrap();
    let before = test_session().observe(repo.path()).unwrap();
    let index_path = repo.path().join(".git/index");
    let index = fs::read(&index_path).unwrap();

    assert!(
        test_session()
            .ensure_workspace_at_commit(repo.path(), "missing-commit", &missing_commit, None)
            .is_err()
    );

    assert_eq!(test_session().observe(repo.path()).unwrap(), before);
    assert_eq!(fs::read(index_path).unwrap(), index);
    assert_eq!(
        fs::read_to_string(repo.path().join("README.md")).unwrap(),
        "unstaged external edit"
    );
    assert_eq!(
        fs::read_to_string(repo.path().join("external.txt")).unwrap(),
        "untracked external edit"
    );
    assert!(
        !workspace_path(repo.path(), "missing-commit")
            .unwrap()
            .exists()
    );
}

#[test]
fn target_guard_rejects_stale_parent_candidate_dirty_and_wrong_branch_without_writes() {
    let repo = committed_repo();
    let base = test_session().resolve_ref(repo.path(), "HEAD").unwrap();
    let source_branch = test_session().observe(repo.path()).unwrap().branch.unwrap();
    let workspace = test_session()
        .ensure_workspace_at_commit(repo.path(), "target-boundary", &base, None)
        .unwrap();
    fs::write(workspace.path.join("new.txt"), "candidate").unwrap();
    git(&workspace.path, &["add", "new.txt"]);
    git(
        &workspace.path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "candidate",
        ],
    );
    let candidate = test_session().resolve_ref(&workspace.path, "HEAD").unwrap();
    for (target, parent, expected) in [
        ("wrong-branch", base.as_str(), candidate.as_str()),
        (
            source_branch.as_str(),
            candidate.as_str(),
            candidate.as_str(),
        ),
        (source_branch.as_str(), base.as_str(), base.as_str()),
    ] {
        assert!(
            test_session()
                .fast_forward_managed_branch(
                    repo.path(),
                    &workspace.branch,
                    target,
                    parent,
                    expected
                )
                .is_err()
        );
        assert_eq!(
            test_session().resolve_ref(repo.path(), "HEAD").unwrap(),
            base
        );
        assert!(!repo.path().join("new.txt").exists());
    }
    fs::write(repo.path().join("external.txt"), "Human content").unwrap();
    assert!(
        test_session()
            .fast_forward_managed_branch(
                repo.path(),
                &workspace.branch,
                &source_branch,
                &base,
                &candidate
            )
            .is_err()
    );
    assert_eq!(
        test_session().resolve_ref(repo.path(), "HEAD").unwrap(),
        base
    );
    assert_eq!(
        fs::read_to_string(repo.path().join("external.txt")).unwrap(),
        "Human content"
    );
    fs::remove_file(repo.path().join("external.txt")).unwrap();
    assert_eq!(
        test_session()
            .fast_forward_managed_branch(
                repo.path(),
                &workspace.branch,
                &source_branch,
                &base,
                &candidate
            )
            .unwrap(),
        candidate
    );
    assert!(!test_session().observe(repo.path()).unwrap().dirty());
}
