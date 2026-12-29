#![cfg(test)]
use super::tests::*;
use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn native_includes_valueless_keys_and_unregistered_drivers() {
    let repo = committed_repo();
    let p = repo.path();
    let session = test_session();
    let driver = format!("new-{}", std::process::id());
    fs::write(
        p.join(".git/rules.inc"),
        format!(
            "[example]\n\tflag\n[filter \"{driver}\"]\n\tclean = tr a-z A-Z\n\trequired = true\n"
        ),
    )
    .unwrap();
    git(p, &["config", "include.path", "rules.inc"]);
    git(p, &["config", "filter.idle.smudge", "false"]);
    git(p, &["config", "core.hooksPath", ".husky/_"]);
    let snapshot = fs::read(p.join(".git/config")).unwrap();
    let ws = session
        .allocate_worktree_at_commit(p, "filter", &exact_head(p), None)
        .unwrap();
    fs::write(
        ws.path.join(".gitattributes"),
        format!("file filter={driver}\n"),
    )
    .unwrap();
    fs::write(ws.path.join("file"), "test").unwrap();
    session
        .with_write(p, |op| op.run_git(&ws.path, &["add", "file"]))
        .unwrap();
    assert_eq!(
        fixture_output(&ws.path, &["show", ":file"]).unwrap().stdout,
        b"TEST"
    );
    assert_eq!(fs::read(p.join(".git/config")).unwrap(), snapshot);
}

#[test]
fn worktree_hook_failure_preserves_actual_git_reason() {
    let repo = committed_repo();
    let p = repo.path();
    let hook = p.join(".git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\necho checkout-hook-refused >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let result = test_session().allocate_worktree_at_commit(p, "failed-hook", &exact_head(p), None);
    let err = result.err().unwrap();
    assert!(err.to_string().contains("checkout-hook-refused"), "{err}");
    fs::remove_file(hook).unwrap();
    assert!(test_session().verify_workspace(p, "failed-hook").is_err());
    assert!(
        test_session()
            .ensure_workspace_at_commit(p, "failed-hook", &exact_head(p), None)
            .is_err()
    );
}

#[test]
fn native_commit_checks_hook_output_and_reuses_confirmed_object() {
    let repo = committed_repo();
    let p = repo.path();
    let parent = exact_head(p);
    let tree = test_session().resolve_ref(p, "HEAD^{tree}").unwrap();
    let hook = p.join(".git/hooks/commit-msg");
    let calls = p.join(".git/calls");
    fs::write(
        &hook,
        format!("#!/bin/sh\necho called >> '{}'\n", calls.display()),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let commit = |msg| test_session().commit_accept_tree(p, &tree, &parent, msg);
    let msg = "subject\n\n# keep this\n\nSdable-Accept: case\n";
    let oid = commit(msg).unwrap();
    assert_eq!(commit(msg).unwrap(), oid);
    assert_eq!(fs::read_to_string(&calls).unwrap(), "called\n");
    assert_eq!(test_session().read().commit_message(p, &oid).unwrap(), msg);
    fs::write(&hook, "#!/bin/sh\necho changed >> \"$1\"\n").unwrap();
    assert!(commit("unmodified").is_err());
    assert_eq!(exact_head(p), parent);
}

#[test]
fn hidden_edit_cannot_be_accepted_and_index_flag_is_preserved() {
    let repo = committed_repo();
    let p = repo.path();
    let base = exact_head(p);
    let ws = allocate_at_head(p, "hidden-edit");
    git(
        &ws.path,
        &["update-index", "--assume-unchanged", "README.md"],
    );
    fs::write(ws.path.join("README.md"), "edited\n").unwrap();
    assert!(
        test_session()
            .prepare_accept_commit_effect(&ws.path, &base, "hidden")
            .is_err()
    );
    assert!(
        fixture_output(&ws.path, &["ls-files", "-v", "README.md"])
            .unwrap()
            .stdout
            .starts_with(b"h ")
    );
    assert_eq!(exact_head(p), base);
}

#[test]
fn observation_does_not_launch_an_external_clean_driver() {
    let repo = committed_repo();
    let p = repo.path();
    fs::write(p.join(".gitattributes"), "README.md filter=custom\n").unwrap();
    fs::write(p.join("README.md"), "edited working copy\n").unwrap();
    git(p, &["config", "filter.custom.clean", "touch invoked; cat"]);
    let result = test_session().observe(p);
    assert!(result.is_err() || result.unwrap().dirty());
    assert!(!p.join("invoked").exists());
}

#[test]
fn rejected_commit_hook_does_not_advance_or_run_twice() {
    let repo = committed_repo();
    let p = repo.path();
    let parent = exact_head(p);
    let tree = test_session().resolve_ref(p, "HEAD^{tree}").unwrap();
    let hook = p.join(".git/hooks/pre-commit");
    let calls = p.join(".git/rejections");
    fs::write(
        &hook,
        format!(
            "#!/bin/sh\necho refused >> '{}'\necho project-refused >&2\nexit 1\n",
            calls.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let submit = || test_session().commit_accept_tree(p, &tree, &parent, "test rejection");
    let err = submit().unwrap_err();
    assert!(err.to_string().contains("project-refused"), "{err}");
    assert!(submit().is_err());
    assert_eq!(fs::read_to_string(calls).unwrap(), "refused\n");
    assert_eq!(exact_head(p), parent);
}

#[test]
fn initial_accept_commits_without_parent_and_keeps_unborn_target() {
    let repo = tempfile::tempdir().unwrap();
    let p = repo.path();
    git(p, &["init", "-b", "main"]);
    configure_identity(p);
    let ws = test_session()
        .allocate_worktree_at_commit(p, "first-accept", UNBORN_HEAD, Some("main"))
        .unwrap();
    fs::write(ws.path.join("new.txt"), "first").unwrap();
    let basis = test_session()
        .prepare_accept_commit_effect(&ws.path, UNBORN_HEAD, "first")
        .unwrap();
    let oid = test_session()
        .apply_accept_commit_effect(&ws.path, &basis)
        .unwrap();
    assert_eq!(
        fixture_output(&ws.path, &["rev-list", "--parents", "-1", &oid, "--"])
            .unwrap()
            .stdout,
        format!("{oid}\n").as_bytes()
    );
    assert!(test_session().observe(p).unwrap().is_unborn());
}

#[test]
fn temporary_hook_cannot_add_definition_inputs_or_change_tracked_files() {
    let repo = committed_repo();
    let p = repo.path();
    let head = exact_head(p);
    let hook = p.join(".git/hooks/post-checkout");
    for (generation, script) in [
        (
            "a",
            "mkdir -p openspec && echo injected > openspec/config.yaml",
        ),
        ("b", "echo modified > README.md"),
    ] {
        fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        let id = definition_workspace_id(&generation.repeat(48)).unwrap();
        let err = test_session()
            .ensure_workspace_at_commit(p, &id, &head, None)
            .unwrap_err();
        assert!(
            err.to_string().contains("differs from exact clean commit"),
            "{err}"
        );
    }
    assert_eq!(exact_head(p), head);
}

#[test]
fn checkout_outputs_survive_reuse_and_stay_out_of_both_candidate_indexes() {
    let repo = committed_repo();
    let p = repo.path();
    let head = exact_head(p);
    git(p, &["config", "status.showUntrackedFiles", "no"]);
    let hook = p.join(".git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\nprintf x >> ':build[1]*.log'\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let session = test_session();
    let id = "generated-output";
    let ws = session
        .ensure_workspace_at_commit(p, id, &head, None)
        .unwrap();
    let output = ws.path.join(":build[1]*.log");
    test_session()
        .ensure_workspace_at_commit(p, id, &head, None)
        .unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"x");
    assert!(!session.observe(&ws.path).unwrap().dirty());
    fs::write(ws.path.join(":build1-new.log"), "deliver").unwrap();
    let fingerprint = session.material_fingerprint(&ws.path).unwrap();
    let candidate = session
        .snapshot_accept_material(&ws.path, &fingerprint, &ws.git_dir.join("trial-index"))
        .unwrap();
    let effect = session
        .prepare_accept_commit_effect(&ws.path, &head, "deliver")
        .unwrap();
    for oid in [&candidate, &effect.commit] {
        let tree = fixture_output(&ws.path, &["ls-tree", "--name-only", "-z", oid]).unwrap();
        let files = tree.stdout.split(|b| *b == 0).collect::<Vec<_>>();
        assert!(files.contains(&b":build1-new.log".as_slice()));
        assert!(!files.contains(&b":build[1]*.log".as_slice()));
    }
    session
        .apply_accept_commit_effect(&ws.path, &effect)
        .unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"x");
    fs::write(&output, "edited").unwrap();
    assert_eq!(
        session.observe(&ws.path).unwrap().untracked,
        vec![PathBuf::from(":build[1]*.log")]
    );
}

#[test]
#[ignore = "local OpenSSH and a silent 18s commit hook"]
fn native_signing_and_silent_hook_run_once_without_downgrade() {
    let repo = committed_repo();
    let p = repo.path();
    let parent = exact_head(p);
    let tree = test_session().resolve_ref(p, "HEAD^{tree}").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("fixture");
    let allowed = dir.path().join("allowed");
    let calls = dir.path().join("calls");
    let hook = p.join(".git/hooks/pre-commit");
    assert!(
        Command::new("/usr/bin/ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "local-fixture", "-f"])
            .arg(&key)
            .status()
            .unwrap()
            .success()
    );
    fs::write(
        &allowed,
        format!(
            "fixture@example.test {}",
            fs::read_to_string(key.with_extension("pub")).unwrap()
        ),
    )
    .unwrap();
    for (name, value) in [
        ("commit.gpgSign", "true"),
        ("gpg.format", "ssh"),
        ("user.signingKey", key.to_str().unwrap()),
        ("gpg.ssh.allowedSignersFile", allowed.to_str().unwrap()),
        ("commit.cleanup", "strip"),
    ] {
        git(p, &["config", name, value]);
    }
    fs::write(
        &hook,
        format!("#!/bin/sh\nprintf x >> '{}'\nsleep 18\n", calls.display()),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let submit = |msg| test_session().commit_accept_tree(p, &tree, &parent, msg);
    let message = "#123\n\n## Why\n\nSdable-Accept: signed\n";
    let signed = submit(message).unwrap();
    git(p, &["verify-commit", &signed]);
    assert_eq!(
        test_session().read().commit_message(p, &signed).unwrap(),
        message
    );
    fs::remove_file(&key).unwrap();
    assert_eq!(submit(message).unwrap(), signed);
    assert_eq!(fs::read(calls).unwrap(), b"x");
    fs::remove_file(&hook).unwrap();
    assert!(submit("missing signing key").is_err());
    assert_eq!(exact_head(p), parent);
}
