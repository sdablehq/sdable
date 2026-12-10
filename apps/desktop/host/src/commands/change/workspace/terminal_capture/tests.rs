#![cfg(test)]
use super::*;

fn fixture() -> (
    tempfile::TempDir,
    ProjectId,
    AuthorityRepository,
    AttemptId,
    AttemptId,
    PathBuf,
    PathBuf,
) {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("terminal-capture-project".to_owned());
    let repository =
        AuthorityRepository::create_project(&root.path().join("project.sqlite3"), &project)
            .unwrap();
    let first = AttemptId::from("attempt-a".to_owned());
    let second = AttemptId::from("attempt-b".to_owned());
    let first_workspace = crate::git::workspace_path(root.path(), "workspace-a").unwrap();
    let second_workspace = crate::git::workspace_path(root.path(), "workspace-b").unwrap();
    std::fs::create_dir_all(&first_workspace).unwrap();
    std::fs::create_dir_all(&second_workspace).unwrap();
    (
        root,
        project,
        repository,
        first,
        second,
        first_workspace,
        second_workspace,
    )
}

#[test]
fn allocation_retry_resumes_without_truncating_existing_output() {
    let (_root, project, mut repository, attempt, _, workspace, _) = fixture();
    let prepared = prepare_registered(
        &mut repository,
        &project,
        &attempt,
        "key",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    let path = PathBuf::from(&prepared.output_path);
    std::fs::write(&path, b"partial command output\n").unwrap();

    let retried = prepare_registered(
        &mut repository,
        &project,
        &attempt,
        "key",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    assert_eq!(retried.capture_id, prepared.capture_id);
    assert_eq!(retried.output_path, prepared.output_path);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"partial command output\n",
        "a resumed allocation keeps bytes already written by the command"
    );

    let other = prepare_registered(
        &mut repository,
        &project,
        &attempt,
        "other",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    assert_ne!(other.output_path, prepared.output_path);
}

#[test]
fn interrupted_allocation_completes_on_retry_and_missing_ready_files_are_reported() {
    let (_root, project, mut repository, attempt, _, workspace, _) = fixture();
    let capture = capture_id(&attempt, "interrupted");
    repository
        .reserve_terminal_capture(&project, &attempt, "interrupted", "workspace-a", &capture)
        .unwrap();
    assert!(
        read_registered(
            &repository,
            &project,
            &attempt,
            &workspace,
            "workspace-a",
            &capture,
        )
        .is_err(),
        "an unfinished registration is not readable"
    );
    let prepared = prepare_registered(
        &mut repository,
        &project,
        &attempt,
        "interrupted",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    assert_eq!(prepared.capture_id, capture);
    std::fs::remove_file(&prepared.output_path).unwrap();
    assert!(
        prepare_registered(
            &mut repository,
            &project,
            &attempt,
            "interrupted",
            &workspace,
            "workspace-a",
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("missing"),
        "a ready registration whose file disappeared asks for a new requestKey"
    );
}

#[test]
fn read_and_release_use_the_registration_and_clean_only_one_attempt() {
    let (root, project, mut repository, first, second, first_workspace, second_workspace) =
        fixture();
    let first_capture = prepare_registered(
        &mut repository,
        &project,
        &first,
        "first",
        &first_workspace,
        "workspace-a",
    )
    .unwrap();
    let second_capture = prepare_registered(
        &mut repository,
        &project,
        &second,
        "second",
        &second_workspace,
        "workspace-b",
    )
    .unwrap();
    std::fs::write(&first_capture.output_path, b"first output").unwrap();
    std::fs::write(&second_capture.output_path, b"second output").unwrap();

    assert_eq!(
        read_registered(
            &repository,
            &project,
            &first,
            &first_workspace,
            "workspace-a",
            &first_capture.capture_id,
        )
        .unwrap(),
        b"first output"
    );
    assert!(
        read_registered(
            &repository,
            &project,
            &first,
            &first_workspace,
            "workspace-b",
            &first_capture.capture_id,
        )
        .is_err(),
        "a registration cannot be read as another Workspace"
    );

    release_registered(&mut repository, &project, &first, root.path()).unwrap();
    assert!(!Path::new(&first_capture.output_path).exists());
    assert!(Path::new(&second_capture.output_path).exists());
    assert_eq!(
        repository
            .terminal_captures_for_attempt(&project, &second)
            .unwrap()
            .len(),
        1,
        "retiring one Attempt keeps another Attempt's log"
    );
    assert!(
        read_registered(
            &repository,
            &project,
            &first,
            &first_workspace,
            "workspace-a",
            &first_capture.capture_id,
        )
        .is_err(),
        "a released registration can no longer become Evidence"
    );

    release_registered(&mut repository, &project, &second, root.path()).unwrap();
    assert!(!Path::new(&second_capture.output_path).exists());
}

#[test]
fn missing_removed_and_symlinked_logs_are_reported() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let path = terminal_path(&workspace, "capture");
    assert!(require_registered_file(&workspace, &path).is_err());

    allocate(&workspace, &path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(
        require_registered_file(&workspace, &path)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("missing")
    );

    #[cfg(unix)]
    {
        std::fs::write(workspace.join("outside.txt"), b"outside").unwrap();
        std::os::unix::fs::symlink(workspace.join("outside.txt"), &path).unwrap();
        assert!(read_registered_file(&workspace, &path).is_err());
    }
}

#[test]
fn log_paths_are_derived_from_the_attempt_capture_identity() {
    let attempt = AttemptId::from("attempt-a".to_owned());
    let first = capture_id(&attempt, "request-key");
    assert_eq!(first, capture_id(&attempt, "request-key"));
    assert_ne!(first, capture_id(&attempt, "other-key"));
    assert_ne!(
        first,
        capture_id(&AttemptId::from("attempt-b".to_owned()), "request-key")
    );
    assert!(canonical_request_key(" padded ").is_err());
    assert!(canonical_request_key(&"x".repeat(129)).is_err());
    assert_eq!(canonical_request_key("key").unwrap(), "key");
}

#[test]
fn reopened_storage_resumes_the_same_registration_and_bytes() {
    let (root, project, mut repository, attempt, _, workspace, _) = fixture();
    let prepared = prepare_registered(
        &mut repository,
        &project,
        &attempt,
        "restart",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    std::fs::write(&prepared.output_path, b"before restart\n").unwrap();
    drop(repository);

    let mut reopened =
        AuthorityRepository::open_project(&root.path().join("project.sqlite3"), &project).unwrap();
    let resumed = prepare_registered(
        &mut reopened,
        &project,
        &attempt,
        "restart",
        &workspace,
        "workspace-a",
    )
    .unwrap();
    assert_eq!(resumed.capture_id, prepared.capture_id);
    assert_eq!(resumed.output_path, prepared.output_path);
    assert_eq!(
        read_registered(
            &reopened,
            &project,
            &attempt,
            &workspace,
            "workspace-a",
            &resumed.capture_id,
        )
        .unwrap(),
        b"before restart\n"
    );
}
