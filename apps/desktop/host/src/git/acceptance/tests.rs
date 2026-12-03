#![cfg(test)]
use super::super::tests::{fixture_output, test_session};
use super::*;
fn git(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().into()
}
fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "Test"]);
    git(dir.path(), &["config", "user.email", "test@local"]);
    fs::write(dir.path().join("tracked"), "base\n").unwrap();
    fs::write(dir.path().join("deleted"), "remove me").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-m", "base"]);
    dir
}
#[test]
fn captures_working_bytes_without_changing_head_index_or_files() {
    let dir = repository();
    let p = dir.path();
    fs::write(p.join("tracked"), "staged\n").unwrap();
    git(p, &["add", "tracked"]);
    fs::write(p.join("tracked"), "working\n").unwrap();
    fs::remove_file(p.join("deleted")).unwrap();
    fs::write(p.join("binary"), [0, 255, 1, 0]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        fs::set_permissions(p.join("tracked"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink("tracked", p.join("link")).unwrap();
    }
    let head = git(p, &["rev-parse", "HEAD"]);
    let index = fs::read(p.join(".git/index")).unwrap();
    let fingerprint = test_session().material_fingerprint(p).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let commit = test_session()
        .snapshot_accept_material(p, &fingerprint, &temp.path().join("index"))
        .unwrap();
    assert_eq!(git(p, &["rev-parse", "HEAD"]), head);
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), index);
    assert_eq!(test_session().material_fingerprint(p).unwrap(), fingerprint);
    assert_eq!(git(p, &["show", &format!("{commit}:tracked")]), "working");
    assert!(git(p, &["ls-tree", "--name-only", &commit]).contains("binary"));
    assert!(!git(p, &["ls-tree", "--name-only", &commit]).contains("deleted"));
    let bytes = fixture_output(p, &["show", &format!("{commit}:binary")])
        .unwrap()
        .stdout;
    assert_eq!(bytes, [0, 255, 1, 0]);
    #[cfg(unix)]
    {
        let entries = git(p, &["ls-tree", &commit]);
        assert!(entries.contains("100755 blob"));
        assert!(entries.contains("120000 blob"));
        assert_eq!(git(p, &["show", &format!("{commit}:link")]), "tracked");
    }
    assert!(
        test_session()
            .snapshot_accept_material(p, "stale", &temp.path().join("index"))
            .is_err()
    );
}
#[test]
fn merges_final_archived_tree_and_target_content_and_reports_conflicts() {
    let dir = repository();
    let p = dir.path();
    fs::create_dir_all(p.join("openspec/specs/capability")).unwrap();
    fs::write(
        p.join("openspec/specs/capability/spec.md"),
        "Requirement\n\nScenario A\n\nScenario B\n",
    )
    .unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "spec base"]);
    let base = git(p, &["rev-parse", "HEAD"]);
    git(p, &["checkout", "-b", "candidate"]);
    fs::write(
        p.join("openspec/specs/capability/spec.md"),
        "Requirement\n\nScenario A improved\n\nScenario B\n",
    )
    .unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "archived candidate"]);
    let archived = git(p, &["rev-parse", "HEAD"]);
    git(p, &["checkout", "main"]);
    fs::write(p.join("target-only"), "retain").unwrap();
    fs::write(
        p.join("openspec/specs/capability/spec.md"),
        "Requirement\n\nScenario A\n\nScenario B\n\nScenario C from target\n",
    )
    .unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "target advanced"]);
    let parent = git(p, &["rev-parse", "HEAD"]);
    assert_eq!(
        test_session()
            .current_spec_paths(p, &archived, &parent)
            .unwrap(),
        vec![PathBuf::from("openspec/specs/capability/spec.md")]
    );
    let AcceptMergeResult::Clean { tree } = test_session()
        .merge_accept_material(p, &archived, &parent)
        .unwrap()
    else {
        panic!("expected clean merge")
    };
    let commit = test_session()
        .commit_accept_tree(p, &tree, &parent, "accept")
        .unwrap();
    test_session()
        .verify_accept_commit(p, &commit, &parent, &tree)
        .unwrap();
    assert!(
        test_session()
            .verify_accept_commit(p, &commit, &base, &tree)
            .is_err()
    );
    assert_eq!(
        git(p, &["show", &format!("{commit}:target-only")]),
        "retain"
    );
    let spec = git(
        p,
        &[
            "show",
            &format!("{commit}:openspec/specs/capability/spec.md"),
        ],
    );
    assert!(spec.contains("Scenario A improved"));
    assert!(spec.contains("Scenario C from target"));
    git(p, &["checkout", "candidate"]);
    fs::write(p.join("tracked"), "candidate edit\n").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "candidate conflict"]);
    let conflicting = git(p, &["rev-parse", "HEAD"]);
    git(p, &["checkout", "main"]);
    fs::write(p.join("tracked"), "target edit\n").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "target conflict"]);
    let target = git(p, &["rev-parse", "HEAD"]);
    let AcceptMergeResult::Conflicted { paths, .. } = test_session()
        .merge_accept_material(p, &conflicting, &target)
        .unwrap()
    else {
        panic!("expected conflict")
    };
    assert_eq!(paths, vec![PathBuf::from("tracked")]);
    assert_eq!(git(p, &["rev-parse", "HEAD"]), target);
}

#[test]
fn cleanup_failure_reaches_consumer_handling_channel_without_reclassifying_primary() {
    use sdable_core::error::{ErrorInput, ErrorScope};
    let dir = repository();
    let native = match test_session().resolve_ref(dir.path(), "refs/heads/missing") {
        Err(error) => error,
        Ok(_) => panic!("missing Git ref unexpectedly resolved"),
    };
    let original = ErrorScope::named("inspect_project_git").source(native.clone());
    let original_id = original.error_id().map(str::to_owned);
    let cleanup = fs::remove_file(dir.path().join("absent-private-index")).unwrap_err();
    let cleanup_detail = cleanup.to_string();
    let wrapped = native
        .with_cause(original.clone())
        .with_handling_failure(ErrorInput::source(cleanup));
    let input = ErrorInput::source(wrapped);
    assert!(input.find_source::<GitMaterialError>().is_some());
    let consumed = ErrorScope::named("acceptFailed").capture(input);
    assert_eq!(consumed.code, original.code);
    assert_eq!(consumed.error_id(), original_id.as_deref());
    assert_eq!(consumed.technical_detail, original.technical_detail);
    let diagnostics = consumed.diagnostic_data();
    let handling = diagnostics["handlingErrors"].as_array().unwrap();
    assert_eq!(handling.len(), 1);
    assert_eq!(
        handling[0]["message"].as_str(),
        Some(cleanup_detail.as_str())
    );
}

#[test]
fn forced_added_ignored_files_survive_private_index_capture_in_split_and_linked_worktrees() {
    for kind in ["ordinary", "split", "linked-split"] {
        let dir = repository();
        let linked = tempfile::tempdir().unwrap();
        let p = if kind == "linked-split" {
            let checkout = linked.path().join("checkout");
            git(
                dir.path(),
                &[
                    "worktree",
                    "add",
                    "--detach",
                    checkout.to_str().unwrap(),
                    "HEAD",
                ],
            );
            checkout
        } else {
            dir.path().to_path_buf()
        };
        fs::write(p.join(".gitignore"), "forced-ignored\n").unwrap();
        fs::write(p.join("forced-ignored"), "reviewed ignored bytes").unwrap();
        git(&p, &["add", "-f", "forced-ignored"]);
        fs::write(p.join("tracked"), "reviewed unstaged bytes").unwrap();
        fs::write(p.join("ordinary-untracked"), "reviewed untracked bytes").unwrap();
        if kind != "ordinary" {
            git(&p, &["update-index", "--split-index"]);
        }
        let head = git(&p, &["rev-parse", "HEAD"]);
        let index_path = PathBuf::from(git(
            &p,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        ));
        let index_bytes = fs::read(&index_path).unwrap();
        let fingerprint = test_session().material_fingerprint(&p).unwrap();
        let temporary = tempfile::tempdir().unwrap();
        let captured = test_session()
            .snapshot_accept_material(&p, &fingerprint, &temporary.path().join("private-index"))
            .unwrap();
        assert_eq!(
            git(&p, &["show", &format!("{captured}:forced-ignored")]),
            "reviewed ignored bytes",
            "{kind}"
        );
        assert_eq!(
            git(&p, &["show", &format!("{captured}:tracked")]),
            "reviewed unstaged bytes",
            "{kind}"
        );
        assert_eq!(
            git(&p, &["show", &format!("{captured}:ordinary-untracked")]),
            "reviewed untracked bytes",
            "{kind}"
        );
        assert_eq!(git(&p, &["rev-parse", "HEAD"]), head, "{kind}");
        assert_eq!(fs::read(&index_path).unwrap(), index_bytes, "{kind}");
        assert_eq!(
            test_session().material_fingerprint(&p).unwrap(),
            fingerprint,
            "{kind}"
        );
        assert_eq!(
            fs::read_to_string(p.join("forced-ignored")).unwrap(),
            "reviewed ignored bytes"
        );
        assert_eq!(
            fs::read_to_string(p.join("tracked")).unwrap(),
            "reviewed unstaged bytes"
        );
        assert_eq!(
            fs::read_to_string(p.join("ordinary-untracked")).unwrap(),
            "reviewed untracked bytes"
        );
    }
}

#[cfg(test)]
#[path = "tests/operation_state.rs"]
mod operation_state;

#[cfg(test)]
#[path = "tests/material_fixture.rs"]
mod material_fixture;

#[cfg(test)]
#[path = "tests/content_preservation.rs"]
mod content_preservation;
