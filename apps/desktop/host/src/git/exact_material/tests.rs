#![cfg(test)]
use super::super::tests::{committed_repo, test_session};
use super::*;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicBool, Ordering};

struct ChangeAfterDiff {
    native: Arc<dyn CommandExecutor>,
    file: PathBuf,
    changed: AtomicBool,
    switch_on_cached_diff: bool,
}

impl CommandExecutor for ChangeAfterDiff {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        let matching_diff = command.get_args().any(|arg| arg == "diff")
            && command.get_args().any(|arg| arg == "--cached") == self.switch_on_cached_diff;
        let output = self.native.output(command, input, timeout, lease)?;
        if matching_diff && output.status.success() && !self.changed.swap(true, Ordering::SeqCst) {
            fs::write(&self.file, "changed during material read\n").map_err(ErrorInput::from)?;
        }
        Ok(output)
    }
}

#[test]
fn working_file_change_after_cached_diff_rejects_mixed_material() {
    let source = committed_repo();
    let file = source.path().join("README.md");
    let native = crate::control_plane::process::command_executor();
    let session = Git::new(native.clone()).session();
    let before = session.read_material(source.path()).unwrap();
    let executor = Arc::new(ChangeAfterDiff {
        native,
        file: file.clone(),
        changed: AtomicBool::new(false),
        switch_on_cached_diff: true,
    });
    let error = session
        .with_executor(executor.clone())
        .read_material(source.path())
        .expect_err("the cached diff and working diff cannot become one settled observation");
    assert!(executor.changed.load(Ordering::SeqCst));
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::BasisChanged(_)
    ));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "changed during material read\n"
    );
    let current = session.read_material(source.path()).unwrap();
    assert_ne!(before.reference, current.reference);
    assert_eq!(before.head, current.head);
    assert_eq!(before.index, current.index);
    assert!(
        current
            .working_diff
            .contains("+changed during material read")
    );
}

#[test]
fn changing_working_bytes_during_fingerprint_is_a_recoverable_material_change() {
    let source = committed_repo();
    let file = source.path().join("README.md");
    let native = crate::control_plane::process::command_executor();
    let service = Git::new(native.clone()).session();
    let before = service.material_fingerprint(source.path()).unwrap();
    let executor = Arc::new(ChangeAfterDiff {
        native,
        file,
        changed: AtomicBool::new(false),
        switch_on_cached_diff: false,
    });
    let error = service
        .with_executor(executor)
        .observe_material(source.path())
        .unwrap_err();
    let outcome = crate::agents::continue_on_git_change::<serde_json::Value>(
        Err(ErrorInput::source(error)),
        "Read current material again",
    )
    .unwrap();
    assert!(!outcome.is_error);
    let data = outcome.data.unwrap();
    assert_eq!(data["reason"], "basisChanged");
    assert!(data.get("errorId").is_none());
    let (status, current) = service.observe_material(source.path()).unwrap();
    assert!(status.dirty());
    assert_ne!(before, current);
}

#[cfg(unix)]
#[test]
fn changing_an_untracked_symlink_to_equal_content_invalidates_the_observation() {
    let source = committed_repo();
    let targets = tempfile::tempdir().unwrap();
    let first = targets.path().join("first");
    let second = targets.path().join("second");
    fs::write(&first, "identical target bytes\n").unwrap();
    fs::write(&second, "identical target bytes\n").unwrap();
    let link = source.path().join("selected-link");
    symlink(&first, &link).unwrap();
    let git = test_session();
    let observed = git.read_material(source.path()).unwrap();
    let fingerprint = git.material_fingerprint(source.path()).unwrap();
    fs::remove_file(&link).unwrap();
    symlink(&second, &link).unwrap();
    let current = git.read_material(source.path()).unwrap();
    assert_ne!(
        observed.reference, current.reference,
        "Git stores the link target itself"
    );
    assert_ne!(
        fingerprint,
        git.material_fingerprint(source.path()).unwrap(),
        "sealing uses the same exact material"
    );
    assert_eq!(current.untracked[0].content.as_deref(), second.to_str());
}

#[cfg(unix)]
#[test]
fn changing_untracked_executable_mode_invalidates_the_observation() {
    let source = committed_repo();
    let selected = source.path().join("selected-script");
    fs::write(&selected, "echo selected\n").unwrap();
    fs::set_permissions(&selected, fs::Permissions::from_mode(0o644)).unwrap();
    let git = test_session();
    let observed = git.read_material(source.path()).unwrap();
    let fingerprint = git.material_fingerprint(source.path()).unwrap();
    fs::set_permissions(&selected, fs::Permissions::from_mode(0o755)).unwrap();
    assert_ne!(
        observed.reference,
        git.read_material(source.path()).unwrap().reference
    );
    assert_ne!(
        fingerprint,
        git.material_fingerprint(source.path()).unwrap()
    );
}

#[test]
fn unreadable_porcelain_path_is_rejected_without_lossy_material_identity() {
    let status = b"# branch.oid (initial)\0# branch.head main\0? selected-\xff\0";
    let error = super::super::observation::parse_status(status).unwrap_err();
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::ReadFailed(_)
    ));
}
