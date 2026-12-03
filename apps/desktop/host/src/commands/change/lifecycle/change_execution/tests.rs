#![cfg(test)]
use super::*;
use sdable_core::authority::{AttemptId, Stage, WorkspaceId};
use sdable_core::error::ErrorScope;

fn git(source: &std::path::Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .current_dir(source)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn fixture() -> (
    tempfile::TempDir,
    PathBuf,
    ChangeRecord,
    WorkspaceId,
    String,
) {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    let head = git(&source, &["rev-parse", "HEAD"]);
    let workspace = WorkspaceId::from("workspace:test".to_string());
    crate::git::test_session()
        .ensure_workspace_at_commit(&source, workspace.as_str(), &head, None)
        .unwrap();
    let change: ChangeRecord = serde_json::from_value(serde_json::json!({
        "id":"change:test","projectId":"project:test","title":"test","stage":"Draft","revision":1,
        "attemptId":null,"workspace":{"id":workspace,"state":"active","baseHead":head}
    }))
    .unwrap();
    (root, source, change, workspace, head)
}

#[test]
fn compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence() {
    let (_root, source, mut change, workspace, head) = fixture();
    let path = crate::git::workspace_path(&source, workspace.as_str()).unwrap();
    change.attempt_id = Some(AttemptId::from("attempt:new".to_string()));
    cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || panic!("bound Attempt must not enter filesystem compensation"),
    )
    .unwrap();
    assert!(path.exists());
    change.attempt_id = None;
    let other = WorkspaceId::from("workspace:other".to_string());
    cleanup_current_unbound_workspace(&crate::git::test_session(), &change, &other, &head, || {
        panic!("replacement identity must be preserved")
    })
    .unwrap();
    assert!(path.exists());
    change.stage = Stage::Running;
    cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || panic!("Running material must be preserved"),
    )
    .unwrap();
    assert!(path.exists());
    change.stage = Stage::Draft;
    cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || Ok(source.clone()),
    )
    .unwrap();
    assert!(!path.exists());
    cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || Ok(source.clone()),
    )
    .unwrap();
    assert!(git(&source, &["worktree", "list", "--porcelain"]).contains("source"));
}

#[test]
fn compensation_reports_unknown_material_and_preserves_it_for_explicit_retry() {
    let (_root, source, change, workspace, head) = fixture();
    let path = crate::git::workspace_path(&source, workspace.as_str()).unwrap();
    std::fs::write(path.join(".git"), "unknown material").unwrap();
    let error = cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || Ok(source.clone()),
    )
    .unwrap_err();
    let primary =
        ErrorScope::named("approve_and_run_change").source(std::io::Error::other("Run failed"));
    let id = primary.error_id().unwrap().to_owned();
    let mut primary = primary;
    primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(error));
    let response = crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        primary,
    );
    assert_eq!(response.completed().data["errorId"], id);
    assert_eq!(
        response.completed().data["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(path.exists());
}

#[test]
fn compensation_keeps_the_original_commit_when_workspace_head_changes() {
    let (_root, source, change, workspace, head) = fixture();
    let path = crate::git::workspace_path(&source, workspace.as_str()).unwrap();
    git(
        &path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "later work",
        ],
    );
    let later_head = git(&path, &["rev-parse", "HEAD"]);
    assert_ne!(head, later_head);
    for _ in 0..2 {
        assert!(
            cleanup_current_unbound_workspace(
                &crate::git::test_session(),
                &change,
                &workspace,
                &head,
                || Ok(source.clone())
            )
            .is_err()
        );
        assert_eq!(git(&path, &["rev-parse", "HEAD"]), later_head);
    }
}

#[test]
fn compensation_finishes_original_registration_and_ref_after_directory_disappears() {
    let (_root, source, change, workspace, head) = fixture();
    let path = crate::git::workspace_path(&source, workspace.as_str()).unwrap();
    let branch = git(&path, &["symbolic-ref", "HEAD"]);
    std::fs::remove_dir_all(&path).unwrap();
    assert!(git(&source, &["worktree", "list", "--porcelain"]).contains(&branch));
    cleanup_current_unbound_workspace(
        &crate::git::test_session(),
        &change,
        &workspace,
        &head,
        || Ok(source.clone()),
    )
    .unwrap();
    assert!(!git(&source, &["worktree", "list", "--porcelain"]).contains(&branch));
    assert!(git(&source, &["for-each-ref", "--format=%(refname)", &branch]).is_empty());
}

#[test]
fn legacy_cleanup_requires_original_basis_before_removing_material() {
    let (_root, source, mut change, workspace, head) = fixture();
    let path = crate::git::workspace_path(&source, workspace.as_str()).unwrap();
    change.workspace.base_head = None;
    assert!(cleanup_legacy_draft_workspace(&crate::git::test_session(), &source, &change).is_err());
    assert_eq!(git(&path, &["rev-parse", "HEAD"]), head);
    change.workspace.base_head = Some(head);
    cleanup_legacy_draft_workspace(&crate::git::test_session(), &source, &change).unwrap();
    assert!(!path.exists());
}
