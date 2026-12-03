#![cfg(test)]
use super::*;

#[test]
fn only_exact_registered_legacy_ignore_is_upgraded_and_retry_is_idempotent() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("ignore-project".to_owned());
    let control = super::super::ensure_project_control(root.path(), &project).unwrap();
    let ignore = control.join(".gitignore");
    fs::write(&ignore, b"/worktree/\n").unwrap();
    assert!(inspect_project_control(root.path(), &project).is_err());
    upgrade_project_managed_ignore(root.path(), &project).unwrap();
    upgrade_project_managed_ignore(root.path(), &project).unwrap();
    assert_eq!(fs::read(&ignore).unwrap(), b"/worktree/\n/runtime/\n");
    assert_eq!(
        inspect_project_control(root.path(), &project).unwrap(),
        Some(control)
    );
    fs::write(&ignore, b"/worktree/\n# custom\n").unwrap();
    assert!(upgrade_project_managed_ignore(root.path(), &project).is_err());
    assert_eq!(fs::read(&ignore).unwrap(), b"/worktree/\n# custom\n");
}

#[test]
fn generated_ignore_hides_runtime_and_worktrees_from_git() {
    use std::process::Command;
    let root = tempfile::tempdir().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(root.path())
            .status()
            .unwrap()
            .success()
    );
    let project = ProjectId::from("git-ignore-project".to_owned());
    ensure_project_control(root.path(), &project).unwrap();
    for item in [
        ".sdable/runtime/definition/generation/owner.json",
        ".sdable/worktree/attempt/file",
    ] {
        let path = root.path().join(item);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"material").unwrap();
        assert!(
            Command::new("git")
                .args(["check-ignore", "-q", item])
                .current_dir(root.path())
                .status()
                .unwrap()
                .success()
        );
    }
}
