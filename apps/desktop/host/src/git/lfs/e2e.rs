#![cfg(test)]
use super::*;
use std::sync::atomic::AtomicBool;

#[test]
#[ignore = "requires staged application Git and Git LFS"]
fn managed_lfs_roundtrip() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../.runtime")
        .canonicalize()
        .unwrap();
    let owner = Git::application(
        crate::control_plane::process::command_executor(),
        root.clone(),
    );
    let git = owner.session();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().canonicalize().unwrap();
    let bin = root.join("git/bin");
    let core = root.join("git/libexec/git-core");
    let run = |args: &[&str]| {
        let output = Command::new(bin.join("git"))
            .current_dir(&path)
            .args(args)
            .env_clear()
            .env("HOME", &path)
            .env("GIT_EXEC_PATH", &core)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_TEMPLATE_DIR",
                root.join("git/share/git-core/templates"),
            )
            .env(
                "PATH",
                format!("{}:{}:/usr/bin:/bin", bin.display(), core.display()),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "local@invalid"]);
    run(&["config", "user.name", "Test"]);
    let initial_config = fs::read(path.join(".git/config")).unwrap();
    let first = path.join("first.asset");
    fs::write(path.join(".gitattributes"), "*.asset filter=lfs -text\n").unwrap();
    fs::write(&first, "first-use").unwrap();
    git.with_write(&path, |op| {
        op.protect_lfs_files(&path, false)?;
        op.run_git(&path, &["add", "first.asset"])
    })
    .unwrap();
    assert!(run(&["show", ":first.asset"]).contains("oid sha256:"));
    assert_eq!(fs::read(path.join(".git/config")).unwrap(), initial_config);
    assert!(!path.join(".git/hooks/pre-push").exists());
    run(&["rm", "--cached", "first.asset"]);
    fs::remove_file(first).unwrap();
    run(&["lfs", "install", "--local"]);
    let bare = path.with_file_name(format!(
        "{}.git",
        path.file_name().unwrap().to_string_lossy()
    ));
    let remote_tmp = tempfile::tempdir().unwrap();
    let bare = remote_tmp
        .path()
        .canonicalize()
        .unwrap()
        .join(bare.file_name().unwrap());
    run(&["init", "--bare", bare.to_str().unwrap()]);
    run(&[
        "remote",
        "add",
        "origin",
        &format!("file://{}", bare.display()),
    ]);
    let name = "example file.bin";
    let original = vec![0xae; 2_000_000];
    fs::write(
        path.join(".gitattributes"),
        "*.bin filter=lfs diff=lfs merge=lfs -text\n",
    )
    .unwrap();
    fs::write(path.join(name), &original).unwrap();
    run(&["add", ".gitattributes", name]);
    run(&["commit", "-m", "base"]);
    let base = run(&["rev-parse", "HEAD"]);
    let local = fs::read(path.join(".git/config")).unwrap();
    git.initialize_for_registration(&path, false).unwrap();
    let action = |action: &str, view: Option<&Inventory>, chosen: Option<&Path>| {
        let mut json = serde_json::json!({"action":action});
        if let Some(view) = view {
            let file = &view.files[0];
            json = serde_json::json!({"action":action,"path":file.path,"oid":file.oid,"commit":view.commit,"remote":view.remote});
        }
        git.resource_action(
            &path,
            &serde_json::from_value(json).unwrap(),
            chosen,
            Arc::new(AtomicBool::new(false)),
        )
    };
    let before = action("list", None, None).unwrap();
    assert_eq!(before.files[0].state, "ready");
    assert!(before.files[0].available);
    assert_eq!(
        before.remote.as_deref(),
        Some(format!("file://{}", bare.display()).as_str())
    );
    run(&["remote", "add", "backup", "https://example.invalid/project"]);
    run(&[
        "config",
        "remote.backup.lfspushurl",
        "https://uploads.invalid/files",
    ]);
    let multiple = action("list", None, None).unwrap();
    assert_eq!(multiple.remotes.len(), 2);
    assert_eq!(
        multiple.remotes[1].download.as_deref(),
        Some("https://example.invalid/project.git/info/lfs")
    );
    assert_eq!(
        multiple.remotes[1].upload.as_deref(),
        Some("https://uploads.invalid/files")
    );
    run(&["remote", "remove", "backup"]);
    // A previously displayed name must not silently switch to another URL.
    let stale = serde_json::from_value::<Request>(serde_json::json!({
        "action":"upload","path":name,"oid":before.files[0].oid,"commit":base,
        "remote":before.remote,"remoteName":"backup"
    }))
    .unwrap();
    assert!(
        git.resource_action(&path, &stale, None, Arc::new(AtomicBool::new(false)))
            .is_err()
    );
    let uploaded = action("upload", Some(&before), None).unwrap();
    assert_eq!(uploaded.uploads[&before.files[0].oid], "confirmed");
    assert_eq!(
        git.read_selected_commit_files(&path, &base, &[name.to_owned()])
            .unwrap()[Path::new(name)],
        original
    );
    let pointer = before.files[0].pointer();
    let store = path.join(".git/lfs");
    fs::rename(
        pointer.object(&store, false).unwrap(),
        path.join(".git/saved"),
    )
    .unwrap();
    fs::write(path.join(name), pointer.encode()).unwrap();
    let refs = run(&["show-ref"]);
    let missing = action("list", None, None).unwrap();
    assert_eq!(missing.files[0].state, "pointer");
    assert!(!missing.files[0].available);
    assert!(
        git.read_selected_commit_files(&path, &base, &[name.to_owned()])
            .is_err()
    );
    assert_eq!(
        git.missing_checkout_files(&path, &base, None).unwrap(),
        [name]
    );
    assert!(git.check_workspace_files(&path).is_err());
    assert!(
        git.allocate_worktree_at_commit(&path, "demo-lfs", &base, None)
            .is_err()
    );
    assert_eq!(refs, run(&["show-ref"]));
    assert!(action("import", Some(&before), Some(&path.join(name))).is_err());
    assert!(!pointer.object(&store, false).unwrap().exists());
    let mut wrong = action("list", None, None).unwrap();
    wrong.remote = Some("file:///non-authorized".into());
    assert!(action("download", Some(&wrong), None).is_err());
    action("download", Some(&before), None).unwrap();
    fs::write(path.join(name), "uncommitted").unwrap();
    assert!(action("fill", Some(&before), None).is_err());
    assert_eq!(fs::read(path.join(name)).unwrap(), b"uncommitted");
    fs::write(path.join(name), pointer.encode()).unwrap();
    action("fill", Some(&before), None).unwrap();
    let ws = git
        .allocate_worktree_at_commit(&path, "demo-lfs", &base, None)
        .unwrap();
    assert_eq!(fs::read(ws.path.join(name)).unwrap(), original);
    let edited = vec![0x22; 3_000_000];
    fs::write(ws.path.join(name), &edited).unwrap();
    let summary = git.resource_summary(&ws.path, &base).unwrap();
    assert_eq!(summary.files[0].size, edited.len() as u64);
    let fp = git.material_fingerprint(&ws.path).unwrap();
    // A late tail change must invalidate the earlier review before private staging.
    let mut drift = edited.clone();
    *drift.last_mut().unwrap() ^= 1;
    fs::write(ws.path.join(name), &drift).unwrap();
    assert!(
        git.snapshot_accept_material(&ws.path, &fp, &remote_tmp.path().join("stale-index"))
            .is_err()
    );
    assert_eq!(fs::read(ws.path.join(name)).unwrap(), drift);
    fs::write(ws.path.join(name), &edited).unwrap();
    let private = git
        .snapshot_accept_material(&ws.path, &fp, &remote_tmp.path().join("private-index"))
        .unwrap();
    assert_eq!(git.material_fingerprint(&ws.path).unwrap(), fp);
    assert_eq!(
        run(&["show", &format!("{private}:{name}")]),
        summary.files[0].pointer().encode().trim()
    );
    let basis = git
        .prepare_accept_commit_effect(&ws.path, &base, "update file")
        .unwrap();
    // Lose the prepared content first before committing, then before integrating.
    // Neither failure may advance its respective reference.
    let incoming = summary.files[0].pointer();
    let object = incoming.object(&store, false).unwrap();
    let backup = remote_tmp.path().join("incoming");
    fs::rename(&object, &backup).unwrap();
    assert!(git.apply_accept_commit_effect(&ws.path, &basis).is_err());
    assert_eq!(git.resolve_ref(&ws.path, "HEAD").unwrap(), base);
    fs::rename(&backup, &object).unwrap();
    let commit = git.apply_accept_commit_effect(&ws.path, &basis).unwrap();
    assert_eq!(
        git.apply_accept_commit_effect(&ws.path, &basis).unwrap(),
        commit
    );
    fs::rename(&object, &backup).unwrap();
    assert!(
        git.fast_forward_managed_branch(&path, ws.branch.as_ref().unwrap(), "HEAD", &base, &commit)
            .is_err()
    );
    assert_eq!(run(&["rev-parse", "HEAD"]), base);
    assert_eq!(fs::read(path.join(name)).unwrap(), original);
    fs::rename(&backup, &object).unwrap();
    git.fast_forward_managed_branch(&path, ws.branch.as_ref().unwrap(), "HEAD", &base, &commit)
        .unwrap();
    assert_eq!(fs::read(path.join(name)).unwrap(), edited);
    let after = action("list", None, None).unwrap();
    assert_eq!(
        after.files[0].pointer().encode().trim(),
        run(&["show", &format!("HEAD:{name}")])
    );
    assert!(after.files[0].available);
    // Simulate interrupted checkout after the ref advanced. Reopen the project
    // with a new owner and repair the exact placeholder without a second merge.
    fs::write(path.join(name), incoming.encode()).unwrap();
    // Model an external skip-smudge checkout, including its clean stat cache.
    run(&["add", name]);
    assert_eq!(run(&["write-tree"]), run(&["rev-parse", "HEAD^{tree}"]));
    let restarted = Git::application(
        crate::control_plane::process::command_executor(),
        root.clone(),
    )
    .session();
    assert!(!restarted.observe(&path).unwrap().dirty());
    assert!(restarted.verify_lfs_checkout(&path, &commit).is_err());
    let repair = serde_json::from_value(
        serde_json::json!({"action":"fill","commit":commit,"path":name,"oid":incoming.oid}),
    )
    .unwrap();
    restarted
        .resource_action(&path, &repair, None, Arc::new(AtomicBool::new(false)))
        .unwrap();
    restarted.verify_lfs_checkout(&path, &commit).unwrap();
    assert_eq!(run(&["rev-parse", "HEAD"]), commit);
    assert_eq!(fs::read(path.join(name)).unwrap(), edited);
    // If a cleanup starts with the worktree as the last local copy, it must
    // preserve the actual bytes before deleting the directory.
    fs::rename(&object, &backup).unwrap();
    git.remove_temporary_workspace(&path, "demo-lfs", &commit)
        .unwrap();
    assert!(incoming.verified(&store).is_ok());
    let export = path.join("old-copy");
    action("export", Some(&before), Some(&export)).unwrap();
    assert_eq!(fs::read(export).unwrap(), original);
    assert!(action("export", Some(&before), Some(&path.join(name))).is_err());
    let plan = sdable_core::authority::FileRestoration {
        path: name.to_owned(),
        commit: base.clone(),
        target: commit.clone(),
        oid: pointer.oid.clone(),
    };
    assert!(git.check_restoration(&path, &base, &plan).is_err());
    git.check_restoration(&path, &commit, &plan).unwrap();
    assert!(git.restore_workspace_file(&path, &commit, &plan).is_err());
    let recovery = git
        .allocate_worktree_at_commit(&path, "restore-lfs", &commit, None)
        .unwrap();
    git.restore_workspace_file(&recovery.path, &commit, &plan)
        .unwrap();
    assert_eq!(fs::read(recovery.path.join(name)).unwrap(), original);
    assert_eq!(fs::read(path.join(name)).unwrap(), edited);
    fs::write(recovery.path.join(name), "other edits").unwrap();
    assert!(
        git.restore_workspace_file(&recovery.path, &commit, &plan)
            .is_err()
    );
    assert_eq!(fs::read(recovery.path.join(name)).unwrap(), b"other edits");
    action("upload", Some(&after), None).unwrap();
    assert!(run(&["ls-remote", "origin"]).is_empty());
    // Both objects must be present before an external Git push, which might
    // otherwise repair a broken upload via its own pre-push hook.
    for item in [&before.files[0], &after.files[0]] {
        item.pointer().verified(&bare.join("lfs")).unwrap();
    }
    run(&["push", "origin", "main"]);
    let clone = remote_tmp.path().join("clone");
    run(&[
        "-c",
        "filter.lfs.smudge=git-lfs smudge -- %f",
        "-c",
        "filter.lfs.required=true",
        "clone",
        "-b",
        "main",
        after.remote.as_ref().unwrap(),
        clone.to_str().unwrap(),
    ]);
    assert_eq!(fs::read(clone.join(name)).unwrap(), edited);
    assert_eq!(fs::read(path.join(".git/config")).unwrap(), local);
    verify_rule_changes_and_large_preview(&git, &path, &commit, name);
    verify_cleanup_and_handoff(&git, &path, &commit, name, &incoming);
    verify_rebase_retry(&git, &path, &commit, name);
}

fn verify_rule_changes_and_large_preview(git: &GitSession, path: &Path, head: &str, name: &str) {
    let ws = git
        .allocate_worktree_at_commit(path, "rule-check", head, None)
        .unwrap();
    let root = ws.path.as_path();
    let rules = root.join(".gitattributes");
    let original_rules = fs::read(&rules).unwrap();
    fs::write(&rules, b"").unwrap();
    let summary = git.resource_summary(root, head).unwrap();
    assert!(
        summary
            .files
            .iter()
            .any(|file| file.path == Path::new(name) && file.state == "converted")
    );
    let op = git.read();
    op.run_git(root, &["add", ".gitattributes"]).unwrap();
    let raw = op.git_value(root, &["write-tree"]).unwrap().unwrap();
    assert!(op.check_rule_transition(root, head, &raw).is_err());
    // A rename out of the tracked set must not publish the old pointer either.
    op.run_git(root, &["mv", name, "ordinary.dat"]).unwrap();
    let renamed = op.git_value(root, &["write-tree"]).unwrap().unwrap();
    assert!(op.check_rule_transition(root, head, &renamed).is_err());
    op.run_git(root, &["add", "--renormalize", "ordinary.dat"])
        .unwrap();
    let converted = op.git_value(root, &["write-tree"]).unwrap().unwrap();
    op.check_rule_transition(root, head, &converted).unwrap();
    let mut large = original_rules;
    large.extend("# more than the preview budget\n".repeat(40_000).as_bytes());
    fs::write(&rules, &large).unwrap();
    let before = git.read_material(root).unwrap();
    assert!(before.truncated);
    assert_eq!(before.working_diff.len(), 256 * 1024);
    large.extend_from_slice(b"# beyond preview\n");
    fs::write(&rules, &large).unwrap();
    let after = git.read_material(root).unwrap();
    // Git includes the changed blob hash and line count in the patch header.
    assert_eq!(after.working_diff.len(), 256 * 1024);
    assert!(!after.working_diff.contains("beyond preview"));
    assert_eq!(
        before.working_diff.lines().nth(8),
        after.working_diff.lines().nth(8)
    );
    assert_ne!(before.material_fingerprint, after.material_fingerprint);
}

fn verify_cleanup_and_handoff(
    git: &GitSession,
    source: &Path,
    head: &str,
    name: &str,
    ptr: &Pointer,
) {
    let ws = git
        .allocate_worktree_at_commit(source, "cleanup-lfs", head, None)
        .unwrap();
    let dir = ws.path.as_path();
    let op = git.read();
    let item = dir.join(name);
    let expected = fs::read(&item).unwrap();
    git.agent_handoff_resources(dir, true).unwrap();
    // Simulate a preparation script leaving a clean pointer after initial admission.
    fs::write(&item, ptr.encode()).unwrap();
    assert!(git.agent_handoff_resources(dir, true).is_err());
    git.agent_handoff_resources(dir, false).unwrap();
    let blob = op
        .git_value(dir, &["rev-parse", &format!("HEAD:{name}")])
        .unwrap()
        .unwrap();
    let index = format!(
        "0 {}\t{name}\n100644 {blob} 1\t{name}\n100644 {blob} 2\t{name}\n100644 {blob} 3\t{name}\n",
        "0".repeat(blob.len())
    );
    op.git_input(dir, &["update-index", "--index-info"], index.into_bytes())
        .unwrap();
    let view = op.inventory(dir, None, false).unwrap();
    assert_eq!(view.files[0].state, "conflict");
    let request = serde_json::from_value(
        serde_json::json!({"action":"fill","commit":head,"path":name,"oid":ptr.oid}),
    )
    .unwrap();
    assert!(
        git.resource_action(dir, &request, None, Arc::new(AtomicBool::new(false)))
            .is_err()
    );
    assert_eq!(fs::read_to_string(&item).unwrap(), ptr.encode());
    fs::write(&item, &expected).unwrap();
    assert!(git.agent_handoff_resources(dir, true).is_err());
    op.run_git(dir, &["add", "--", name]).unwrap();
    git.agent_handoff_resources(dir, true).unwrap();
    let peer = git
        .allocate_worktree_at_commit(source, "peer-lfs", head, None)
        .unwrap();
    let rules = dir.join(".gitattributes");
    fs::write(&rules, "*.cache filter=lfs -text\n").unwrap();
    op.run_git(dir, &["add", ".gitattributes"]).unwrap();
    fs::write(&rules, "*.local filter=lfs -text\n").unwrap();
    let copies = [
        ("one.bin", "from HEAD"),
        ("two.cache", "from index"),
        ("three.local", "from disk"),
    ];
    fs::write(dir.join(".gitignore"), "*.bin\n*.cache\n*.local\n").unwrap();
    for (file, body) in copies {
        fs::write(dir.join(file), body).unwrap();
    }
    // Interrupt before deletion. Repeating the save must not duplicate receipts.
    op.protect_lfs_files(dir, true).unwrap();
    assert!(item.exists());
    git.remove_temporary_workspace(source, "cleanup-lfs", head)
        .unwrap();
    assert!(!dir.exists());
    assert_eq!(fs::read(peer.path.join(name)).unwrap(), expected);
    let retained = git.read().inventory(source, None, true).unwrap().retained;
    assert_eq!(retained.len(), 3);
    let export = tempfile::tempdir().unwrap();
    for (file, body) in copies {
        let copy = retained.iter().find(|v| v.path == Path::new(file)).unwrap();
        let dest = export.path().join(file);
        let req = serde_json::from_value(
            serde_json::json!({"action":"exportRetained","path":file,"oid":copy.oid}),
        )
        .unwrap();
        git.resource_action(source, &req, Some(&dest), Arc::new(AtomicBool::new(false)))
            .unwrap();
        assert_eq!(fs::read_to_string(&dest).unwrap(), body);
        assert!(
            git.resource_action(source, &req, Some(&dest), Arc::new(AtomicBool::new(false)))
                .is_err()
        );
    }
}

fn verify_rebase_retry(git: &GitSession, source: &Path, head: &str, name: &str) {
    let work = git
        .allocate_worktree_at_commit(source, "sync-lfs", head, None)
        .unwrap();
    let dst = git
        .allocate_worktree_at_commit(source, "dst-lfs", head, None)
        .unwrap();
    let op = git.read();
    let write = |path: &Path, text: &str| {
        fs::write(path.join("both.txt"), text).unwrap();
        let prepared = git.prepare_accept_commit_effect(path, head, text).unwrap();
        git.apply_accept_commit_effect(path, &prepared).unwrap()
    };
    let prior = write(&work.path, "candidate");
    fs::write(dst.path.join(name), b"destination bytes").unwrap();
    let target = write(&dst.path, "target");
    let ptr = op.inventory(&dst.path, None, false).unwrap().files[0].pointer();
    let store = op.lfs_store(source).unwrap();
    let object = ptr.object(&store, false).unwrap();
    let out = store.join("removed-for-test");
    fs::rename(&object, &out).unwrap();
    assert!(matches!(
        git.synchronize_managed_worktree(&work.path, head).unwrap(),
        ManagedWorktreeSynchronization::Current
    ));
    let rejected = git.synchronize_managed_worktree(&work.path, &target);
    assert!(!matches!(
        rejected,
        Ok(ManagedWorktreeSynchronization::Synchronized | ManagedWorktreeSynchronization::Current)
    ));
    assert_eq!(git.resolve_ref(&work.path, "HEAD").unwrap(), prior);
    assert_eq!(
        git.read_material(&work.path).unwrap().operation,
        GitWorktreeOperation::None
    );
    fs::rename(out, object).unwrap();
    assert!(matches!(
        git.synchronize_managed_worktree(&work.path, &target)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(_)
    ));
    let paused = git.read_material(&work.path).unwrap();
    assert!(matches!(
        paused.operation,
        GitWorktreeOperation::Rebase { .. }
    ));
    assert_eq!(
        fs::read(work.path.join(name)).unwrap(),
        b"destination bytes"
    );
    assert!(matches!(
        git.synchronize_managed_worktree(&work.path, &target)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(_)
    ));
    assert_eq!(
        git.read_material(&work.path).unwrap().reference,
        paused.reference
    );
    fs::write(work.path.join("both.txt"), "resolved").unwrap();
    op.run_git(&work.path, &["add", "both.txt"]).unwrap();
    let resolved = git.read_material(&work.path).unwrap();
    assert_ne!(resolved.reference, paused.reference);
    assert!(matches!(
        git.synchronize_managed_worktree(&work.path, &target)
            .unwrap(),
        ManagedWorktreeSynchronization::Precondition(_)
    ));
    op.run_git(
        &work.path,
        &["-c", "core.editor=true", "rebase", "--continue"],
    )
    .unwrap();
    assert!(matches!(
        git.synchronize_managed_worktree(&work.path, &target)
            .unwrap(),
        ManagedWorktreeSynchronization::Current
    ));
    let final_head = git.resolve_ref(&work.path, "HEAD").unwrap();
    assert_ne!(final_head, prior);
    git.verify_lfs_checkout(&work.path, &final_head).unwrap();
    assert_eq!(git.resolve_ref(source, "HEAD").unwrap(), head);
}

#[test]
#[ignore = "requires staged application Git and Git LFS"]
fn alias_observation_and_branch_store_reuse() {
    use crate::git::tests::{committed_repo, exact_head, git};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../.runtime")
        .canonicalize()
        .unwrap();
    let session =
        Git::application(crate::control_plane::process::command_executor(), root).session();
    let repo = committed_repo();
    let p = repo.path().canonicalize().unwrap();
    let store = p.join(".git/lfs");
    let id = "branch-store";
    let name = "model.bin";
    let contents = vec![0x61; 983_040];
    git(
        &p,
        &["config", "filter.assets.process", "git-lfs filter-process"],
    );
    git(&p, &["config", "filter.assets.required", "true"]);
    git(&p, &["config", "lfs.repositoryformatversion", "0"]);
    fs::write(p.join(".gitattributes"), "*.bin filter=assets -text\n").unwrap();
    fs::write(p.join(name), &contents).unwrap();
    session
        .with_write(&p, |op| {
            op.run_git(&p, &["add", ".gitattributes", name])?;
            let pointer = op.run_git(&p, &["show", ":model.bin"])?.stdout;
            fs::write(p.join("note.txt"), pointer).map_err(cleanup_read_failure)?;
            op.run_git(&p, &["add", "note.txt"])?;
            op.run_git(&p, &["commit", "-m", "asset"])
        })
        .unwrap();
    let head = exact_head(&p);
    git(&p, &["config", "lfs.storage", "empty-source-store"]);
    fs::write(
        p.join(".git/branch.inc"),
        format!("[lfs]\n\tstorage = {}\n", store.display()),
    )
    .unwrap();
    git(
        &p,
        &[
            "config",
            &format!("includeIf.onbranch:{}.path", workspace_branch(id).unwrap()),
            "branch.inc",
        ],
    );
    assert_eq!(
        session.missing_checkout_files(&p, &head, None).unwrap(),
        [name]
    );
    assert!(
        session
            .missing_checkout_files(&p, &head, Some(id))
            .unwrap()
            .is_empty()
    );
    let ws = session
        .ensure_workspace_at_commit(&p, id, &head, None)
        .unwrap();
    assert_eq!(fs::read(ws.path.join(name)).unwrap(), contents);
    fs::remove_dir_all(&ws.path).unwrap();
    git(&p, &["config", "--unset", "lfs.repositoryformatversion"]);
    let before_recovery = fs::read(p.join(".git/config")).unwrap();
    let recovery = session.prepare_workspace_recovery(&p, id, &head).unwrap();
    let ws = session.recover_workspace(&p, &recovery).unwrap();
    assert_eq!(fs::read(p.join(".git/config")).unwrap(), before_recovery);
    assert_eq!(fs::read(ws.path.join(name)).unwrap(), contents);
    assert!(
        session
            .missing_checkout_files(&p, &head, Some(id))
            .unwrap()
            .is_empty()
    );
    let reused = session
        .ensure_workspace_at_commit(&p, id, &head, None)
        .unwrap();
    assert_eq!(ws.git_dir, reused.git_dir);
    let index = ws.git_dir.join("index");
    let before = fs::read(&index).unwrap();
    let changed = vec![0x62; contents.len() + 1];
    let ptr = copy_digest(changed.as_slice(), std::io::sink()).unwrap();
    let object = ptr.object(&store, true).unwrap();
    fs::write(ws.path.join(name), &changed).unwrap();
    assert!(session.observe(&ws.path).unwrap().dirty());
    assert_eq!(fs::read(index).unwrap(), before);
    assert!(!object.exists());
    session
        .with_write(&ws.path, |op| op.run_git(&ws.path, &["add", name]))
        .unwrap();
    assert_eq!(fs::read(object).unwrap(), changed);
    git(&p, &["config", "--remove-section", "filter.assets"]);
    let original = session
        .read_selected_commit_files(&ws.path, &head, &[name.to_owned(), "note.txt".into()])
        .unwrap();
    assert!(
        original[Path::new("note.txt")].starts_with(b"version https://git-lfs.github.com/spec/v1")
    );
    assert_eq!(original[Path::new(name)], contents);
    assert_eq!(fs::read(ws.path.join(name)).unwrap(), changed);
}
