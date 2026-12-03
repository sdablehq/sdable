#![cfg(test)]
use super::*;

fn git(root: &std::path::Path, arguments: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .current_dir(root)
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn rework_scene_refreshes_git_without_changing_original_workspace() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    git(root, &["init", "-b", "rework"]);
    std::fs::write(root.join("completed-a.txt"), "成果 A").unwrap();
    git(root, &["add", "completed-a.txt"]);
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "A",
        ],
    );
    let before = observe_workspace(&crate::git::test_session(), root, Ok).unwrap();
    std::fs::write(root.join("problem-b.txt"), "只修 B").unwrap();
    let index = std::fs::read(root.join(".git/index")).unwrap();
    let current = observe_workspace(&crate::git::test_session(), root, Ok).unwrap();
    assert!(!before.git.dirty());
    assert!(current.git.dirty());
    assert_eq!(before.git.head, current.git.head);
    assert_eq!(current.git.branch.as_deref(), Some("rework"));
    assert_eq!(
        current.git.untracked,
        vec![std::path::PathBuf::from("problem-b.txt")]
    );
    assert_ne!(before.verification_basis, current.verification_basis);
    assert!(current.observed_at_ms >= before.observed_at_ms);
    assert_eq!(std::fs::read(root.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read_to_string(root.join("completed-a.txt")).unwrap(),
        "成果 A"
    );
}

#[test]
fn rework_scene_read_failure_keeps_the_original_diagnostic_and_can_be_retried() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing");
    let error = observe_workspace(&crate::git::test_session(), &missing, Ok).unwrap_err();
    assert!(
        error
            .find_source::<crate::git::GitMaterialError>()
            .is_some()
    );
    git(directory.path(), &["init", "-b", "rework"]);
    let primary = sdable_core::error::ErrorScope::named("agentToolFailed")
        .message("runtime basis read failed");
    let error = observe_workspace(&crate::git::test_session(), directory.path(), |_| {
        Err(primary.clone().into())
    })
    .unwrap_err();
    let preserved = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(preserved.code, primary.code);
    assert_eq!(preserved.technical_detail, primary.technical_detail);
    assert!(observe_workspace(&crate::git::test_session(), directory.path(), Ok).is_ok());
}
