#![cfg(test)]
use super::*;
use std::collections::BTreeMap;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

fn native(path: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_EDITOR", "true")
        .output()
        .unwrap()
}
fn run(path: &Path, args: &[&str]) -> String {
    let output = native(path, args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
fn bytes(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, dir: &Path, result: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for item in fs::read_dir(dir).unwrap() {
            let item = item.unwrap();
            if item.file_name() == ".git" || item.file_name() == ".sdable" {
                continue;
            }
            let path = item.path();
            if item.file_type().unwrap().is_dir() {
                visit(root, &path, result);
            } else {
                result.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    fs::read(path).unwrap(),
                );
            }
        }
    }
    let mut result = BTreeMap::new();
    if path.is_dir() {
        visit(path, path, &mut result);
    }
    result
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CheckoutSnapshot {
    head: String,
    head_bytes: Vec<u8>,
    index: Vec<u8>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    sequencer: BTreeMap<PathBuf, Vec<u8>>,
    cherry_pick_head: Option<Vec<u8>>,
    merge_message: Option<Vec<u8>>,
    auto_merge: Option<Vec<u8>>,
}
pub(crate) fn checkout_snapshot(path: &Path) -> CheckoutSnapshot {
    let git_path = |name| path.join(run(path, &["rev-parse", "--git-path", name]));
    let operation_bytes = |name| match fs::read(git_path(name)) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => panic!("read operation file {name}: {error}"),
    };
    CheckoutSnapshot {
        head: run(path, &["rev-parse", "HEAD"]),
        head_bytes: fs::read(git_path("HEAD")).unwrap(),
        index: fs::read(git_path("index")).unwrap(),
        files: bytes(path),
        sequencer: bytes(&git_path("sequencer")),
        cherry_pick_head: operation_bytes("CHERRY_PICK_HEAD"),
        merge_message: operation_bytes("MERGE_MSG"),
        auto_merge: operation_bytes("AUTO_MERGE"),
    }
}

pub(crate) fn leave_clean_pending_pick(path: &Path) {
    let head = run(path, &["rev-parse", "HEAD"]);
    let tree = run(path, &["rev-parse", "HEAD^{tree}"]);
    let first = run(
        path,
        &[
            "-c",
            "user.name=Pending Test",
            "-c",
            "user.email=pending@example.test",
            "commit-tree",
            &tree,
            "-p",
            &head,
            "-m",
            "empty first",
        ],
    );
    let second = run(
        path,
        &[
            "-c",
            "user.name=Pending Test",
            "-c",
            "user.email=pending@example.test",
            "commit-tree",
            &tree,
            "-p",
            &first,
            "-m",
            "empty second",
        ],
    );
    let output = native(
        path,
        &[
            "-c",
            "user.name=Pending Test",
            "-c",
            "user.email=pending@example.test",
            "cherry-pick",
            &first,
            &second,
        ],
    );
    assert!(!output.status.success(), "empty pick must stop");
    assert!(
        path.join(run(path, &["rev-parse", "--git-path", "sequencer"]))
            .is_dir()
    );
    assert_eq!(run(path, &["rev-parse", "HEAD"]), head);
    let observation = test_session().observe(path).unwrap();
    assert!(!observation.dirty(), "{observation:?}");
}

fn residual_target() -> (tempfile::TempDir, String, String) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    run(path, &["init", "-b", "main"]);
    run(path, &["config", "user.name", "Integration Test"]);
    run(path, &["config", "user.email", "integration@example.test"]);
    run(path, &["config", "commit.gpgSign", "false"]);
    fs::write(path.join("file.txt"), "base\n").unwrap();
    run(path, &["add", "."]);
    run(path, &["commit", "-m", "base"]);
    run(path, &["checkout", "-b", "feature"]);
    fs::write(path.join("file.txt"), "feature\n").unwrap();
    run(path, &["commit", "-am", "feature"]);
    fs::write(path.join("next.txt"), "second\n").unwrap();
    run(path, &["add", "."]);
    run(path, &["commit", "-m", "next"]);
    run(path, &["checkout", "main"]);
    fs::write(path.join("file.txt"), "current\n").unwrap();
    run(path, &["commit", "-am", "current"]);
    assert!(
        !native(path, &["cherry-pick", "main..feature"])
            .status
            .success()
    );
    fs::write(path.join("file.txt"), "resolved\n").unwrap();
    run(path, &["add", "file.txt"]);
    run(path, &["commit", "--no-edit"]);
    assert!(run(path, &["status", "--porcelain"]).is_empty());
    assert!(!path.join(".git/CHERRY_PICK_HEAD").exists());
    assert!(path.join(".git/sequencer").is_dir());
    assert_eq!(
        test_session().read_material(path).unwrap().operation,
        GitWorktreeOperation::Sequencer
    );
    let parent = run(path, &["rev-parse", "HEAD"]);
    let tree = run(path, &["rev-parse", "HEAD^{tree}"]);
    let candidate = test_session()
        .commit_material_tree(path, &tree, &parent, "accepted child")
        .unwrap();
    run(path, &["branch", "sdable/integration-test", &candidate]);
    (root, parent, candidate)
}

#[test]
fn fast_forward_rejects_clean_residual_sequencer_and_retries_after_explicit_quit() {
    let (root, parent, candidate) = residual_target();
    let path = root.path();
    let before = checkout_snapshot(path);
    let blocked = test_session().fast_forward_managed_branch(
        path,
        "sdable/integration-test",
        "main",
        &parent,
        &candidate,
    );
    let after = checkout_snapshot(path);
    run(path, &["cherry-pick", "--quit"]);
    let retry = test_session().fast_forward_managed_branch(
        path,
        "sdable/integration-test",
        "main",
        &parent,
        &candidate,
    );
    let final_head = run(path, &["rev-parse", "HEAD"]);
    assert!(
        matches!(&blocked, Err(GitMaterialError::TargetWriteNotIssued(_)))
            && before == after
            && retry.as_ref().is_ok_and(|head| head == &candidate)
            && final_head == candidate,
        "pending={blocked:?}; preserved={}; retry={retry:?}; final={final_head}",
        before == after
    );
}

struct PendingAfterMerge {
    native: Arc<dyn CommandExecutor>,
    once: AtomicBool,
    captured: Mutex<Option<CheckoutSnapshot>>,
}
impl CommandExecutor for PendingAfterMerge {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let merge = command.get_args().any(|arg| arg == "merge");
        let mut args = command.get_args();
        let path = args
            .find(|arg| *arg == "-C")
            .and_then(|_| args.next())
            .map(PathBuf::from)
            .expect("Git checkout argument");
        let output = self.native.output(command, input, timeout, lease)?;
        if merge && output.status.success() && self.once.swap(false, Ordering::SeqCst) {
            leave_clean_pending_pick(&path);
            *self.captured.lock().unwrap() = Some(checkout_snapshot(&path));
        }
        Ok(output)
    }
}

#[test]
fn fast_forward_rejects_pending_operation_created_after_successful_native_merge() {
    let (root, parent, candidate) = residual_target();
    let path = root.path();
    run(path, &["cherry-pick", "--quit"]);
    let executor = Arc::new(PendingAfterMerge {
        native: crate::control_plane::process::command_executor(),
        once: AtomicBool::new(true),
        captured: Mutex::new(None),
    });
    let result = test_session()
        .with_executor(executor.clone())
        .fast_forward_managed_branch(path, "sdable/integration-test", "main", &parent, &candidate);
    let after = checkout_snapshot(path);
    let captured = executor.captured.lock().unwrap();
    let head = run(path, &["rev-parse", "HEAD"]);
    let clean = run(path, &["status", "--porcelain"]).is_empty();
    let pending =
        test_session().read_material(path).unwrap().operation != GitWorktreeOperation::None;
    assert!(
        result
            .as_ref()
            .is_err_and(|error| !matches!(error, GitMaterialError::TargetWriteNotIssued(_)))
            && captured.as_ref() == Some(&after)
            && head == candidate
            && clean
            && pending,
        "result={result:?}; injected={}; preserved={}; head={head}; clean={clean}; pending={pending}",
        captured.is_some(),
        captured.as_ref() == Some(&after)
    );
}

#[cfg(test)]
mod material;
