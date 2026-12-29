#![cfg(test)]
use super::*;

const MESSAGE: &str = "feat: accepted squash material";
const WORKSPACE: &str = "squash-pending";

fn linked_material() -> (
    tempfile::TempDir,
    VerifiedWorkspace,
    String,
    AcceptCommitEffect,
) {
    let root = tempfile::tempdir().unwrap();
    let source = root.path();
    run(source, &["init", "-b", "main"]);
    run(source, &["config", "user.name", "Squash Test"]);
    run(source, &["config", "user.email", "squash@example.test"]);
    run(source, &["config", "commit.gpgSign", "false"]);
    fs::write(source.join("material.txt"), "base\n").unwrap();
    run(source, &["add", "material.txt"]);
    run(source, &["commit", "-m", "base"]);
    let parent = run(source, &["rev-parse", "HEAD"]);
    let workspace = test_session()
        .ensure_workspace_at_commit(source, WORKSPACE, &parent, Some("main"))
        .unwrap();
    assert_ne!(workspace.git_dir, workspace.common_dir);
    fs::write(workspace.path.join("material.txt"), "accepted contents\n").unwrap();
    run(&workspace.path, &["commit", "-am", "intermediate work"]);
    let verified = test_session()
        .verify_workspace_for(source, WORKSPACE, WorkspaceUse::SettledMaterial)
        .unwrap();
    let basis = test_session()
        .prepare_accept_commit_effect(&workspace.path, &parent, MESSAGE)
        .unwrap();
    (root, verified, parent, basis)
}

#[derive(Clone, Copy, Debug)]
enum Injection {
    PendingAfterObject,
    PendingAfterRef,
    AdvanceHead,
    ChangeFile,
    AliasBranch,
    DetachAfterRef,
}

struct InjectAfterCommand {
    injection: Injection,
    native: Arc<dyn CommandExecutor>,
    once: AtomicBool,
    captured: Mutex<Option<CheckoutSnapshot>>,
}

impl CommandExecutor for InjectAfterCommand {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let args: Vec<_> = command.get_args().map(|arg| arg.to_os_string()).collect();
        let has = |arg: &str| args.iter().any(|value| value == arg);
        let after_ref = matches!(
            self.injection,
            Injection::PendingAfterRef | Injection::DetachAfterRef
        );
        let inject = if after_ref {
            has("update-ref")
        } else {
            has("hash-object") && has("commit")
        };
        let path = args
            .windows(2)
            .find(|pair| pair[0] == "-C")
            .map(|pair| PathBuf::from(&pair[1]))
            .unwrap();
        let output = self.native.output(command, input, timeout, lease)?;
        if inject && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
            match self.injection {
                Injection::PendingAfterObject | Injection::PendingAfterRef => {
                    leave_clean_pending_pick(&path)
                }
                Injection::AdvanceHead => {
                    let old = run(&path, &["rev-parse", "HEAD"]);
                    let tree = run(&path, &["rev-parse", "HEAD^{tree}"]);
                    let next = run(
                        &path,
                        &["commit-tree", &tree, "-p", &old, "-m", "external advance"],
                    );
                    run(&path, &["update-ref", "HEAD", &next, &old]);
                }
                Injection::ChangeFile => {
                    fs::write(path.join("material.txt"), "external edit\n").unwrap()
                }
                Injection::AliasBranch => {
                    let head = run(&path, &["rev-parse", "HEAD"]);
                    run(
                        &path,
                        &["update-ref", "refs/heads/sdable/test-alias", &head],
                    );
                    run(
                        &path,
                        &["symbolic-ref", "HEAD", "refs/heads/sdable/test-alias"],
                    );
                }
                Injection::DetachAfterRef => {
                    let head = run(&path, &["rev-parse", "HEAD"]);
                    run(&path, &["update-ref", "--no-deref", "HEAD", &head]);
                }
            }
            *self.captured.lock().unwrap() = Some(checkout_snapshot(&path));
        }
        Ok(output)
    }
}

fn injected(injection: Injection) -> Arc<InjectAfterCommand> {
    Arc::new(InjectAfterCommand {
        injection,
        native: crate::control_plane::process::command_executor(),
        once: AtomicBool::new(true),
        captured: Mutex::new(None),
    })
}

#[test]
fn pending_operation_blocks_original_basis_and_recovers_after_quit() {
    for applied in [false, true] {
        let (root, workspace, _, basis) = linked_material();
        let path = &workspace.path;
        if applied {
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .unwrap();
        }
        let source = checkout_snapshot(root.path());
        leave_clean_pending_pick(path);
        let before = checkout_snapshot(path);
        let result = test_session().apply_accept_commit_effect(path, &basis);
        assert!(matches!(
            result.unwrap_err().root_failure(),
            GitMaterialError::WorkspaceOperationInProgress(_)
        ));
        assert_eq!(checkout_snapshot(path), before);
        assert_eq!(checkout_snapshot(root.path()), source);
        run(path, &["cherry-pick", "--quit"]);
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .unwrap(),
            basis.commit
        );
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .unwrap(),
            basis.commit
        );
    }
}

#[test]
fn pending_after_object_write_preserves_head_and_retries_same_object() {
    let (root, workspace, _, basis) = linked_material();
    let path = &workspace.path;
    let source = checkout_snapshot(root.path());
    let old = run(path, &["rev-parse", "HEAD"]);
    let executor = injected(Injection::PendingAfterObject);
    let result = test_session()
        .with_executor(executor.clone())
        .apply_accept_commit_effect(path, &basis);
    assert!(matches!(
        result.unwrap_err().root_failure(),
        GitMaterialError::WorkspaceOperationInProgress(_)
    ));
    assert_eq!(
        executor.captured.lock().unwrap().as_ref(),
        Some(&checkout_snapshot(path))
    );
    assert_eq!(run(path, &["rev-parse", "HEAD"]), old);
    assert_eq!(checkout_snapshot(root.path()), source);
    run(path, &["cherry-pick", "--quit"]);
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(path, &basis)
            .unwrap(),
        basis.commit
    );
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(path, &basis)
            .unwrap(),
        basis.commit
    );
}

#[test]
fn pending_after_ref_update_recovers_without_new_commit() {
    let (root, workspace, parent, basis) = linked_material();
    let path = &workspace.path;
    let source = checkout_snapshot(root.path());
    let executor = injected(Injection::PendingAfterRef);
    let result = test_session()
        .with_executor(executor.clone())
        .apply_accept_commit_effect(path, &basis);
    assert!(matches!(
        result.unwrap_err().root_failure(),
        GitMaterialError::WorkspaceOperationInProgress(_)
    ));
    assert_eq!(
        executor.captured.lock().unwrap().as_ref(),
        Some(&checkout_snapshot(path))
    );
    assert_eq!(run(path, &["rev-parse", "HEAD"]), basis.commit);
    assert_eq!(run(path, &["show", "-s", "--format=%P", "HEAD"]), parent);
    assert_eq!(checkout_snapshot(root.path()), source);
    run(path, &["cherry-pick", "--quit"]);
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(path, &basis)
            .unwrap(),
        basis.commit
    );
    assert_eq!(
        test_session()
            .apply_accept_commit_effect(path, &basis)
            .unwrap(),
        basis.commit
    );
}

#[test]
fn changed_material_rejects_old_basis_and_explicit_new_preparation_accepts_change() {
    for change in [Injection::AdvanceHead, Injection::ChangeFile] {
        let (root, workspace, parent, basis) = linked_material();
        let path = &workspace.path;
        let source = checkout_snapshot(root.path());
        let executor = injected(change);
        let result = test_session()
            .with_executor(executor.clone())
            .apply_accept_commit_effect(path, &basis);
        assert!(result.is_err(), "{change:?}");
        let after = checkout_snapshot(path);
        assert_eq!(executor.captured.lock().unwrap().as_ref(), Some(&after));
        assert_eq!(checkout_snapshot(root.path()), source);
        assert!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .is_err()
        );
        assert_eq!(checkout_snapshot(path), after);
        let next = test_session()
            .prepare_accept_commit_effect(path, &parent, MESSAGE)
            .unwrap();
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &next)
                .unwrap(),
            next.commit
        );
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &next)
                .unwrap(),
            next.commit
        );
        let expected = if matches!(change, Injection::ChangeFile) {
            "external edit\n"
        } else {
            "accepted contents\n"
        };
        assert_eq!(
            native(path, &["show", "HEAD:material.txt"]).stdout,
            expected.as_bytes()
        );
        assert_eq!(checkout_snapshot(root.path()), source);
    }
}

#[test]
fn changed_branch_rejects_and_original_basis_recovers_after_restore() {
    for change in [Injection::AliasBranch, Injection::DetachAfterRef] {
        let (root, workspace, _, basis) = linked_material();
        let path = &workspace.path;
        let source = checkout_snapshot(root.path());
        let executor = injected(change);
        let result = test_session()
            .with_executor(executor.clone())
            .apply_accept_commit_effect(path, &basis);
        assert!(result.is_err(), "{change:?}");
        let after = checkout_snapshot(path);
        assert_eq!(executor.captured.lock().unwrap().as_ref(), Some(&after));
        assert_eq!(checkout_snapshot(root.path()), source);
        assert!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .is_err()
        );
        assert_eq!(checkout_snapshot(path), after);
        run(path, &["symbolic-ref", "HEAD", &basis.branch_ref]);
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .unwrap(),
            basis.commit
        );
        assert_eq!(
            test_session()
                .apply_accept_commit_effect(path, &basis)
                .unwrap(),
            basis.commit
        );
        assert_eq!(checkout_snapshot(root.path()), source);
    }
}
