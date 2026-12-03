#![cfg(test)]
use super::*;
use sdable_core::ProjectId;
use sdable_core::authority::{AttemptId, ChangeId, Stage};

const PROJECT: &str = "project:bound-workspace";
const CHANGE: &str = "change:bound-workspace";
const ATTEMPT: &str = "attempt:bound-workspace";
const WORKSPACE: &str = "managed-workspace";

fn source() -> std::path::PathBuf {
    std::path::PathBuf::from("/project/source")
}

fn change(workspace_state: &str) -> ChangeRecord {
    serde_json::from_value(serde_json::json!({
        "id": CHANGE,
        "projectId": PROJECT,
        "title": "Bound workspace",
        "stage": "Running",
        "revision": 1,
        "attemptId": ATTEMPT,
        "workspace": {"id": WORKSPACE, "state": workspace_state},
    }))
    .expect("valid Change record")
}

fn bound_session(workspace: &str) -> AgentSession {
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &ProjectId::from(PROJECT.to_string()),
            ChangeId::from(CHANGE.to_string()),
            Vec::new(),
            Stage::Draft,
            Some(AttemptId::from(ATTEMPT.to_string())),
            "codex".to_string(),
            "open:bound-workspace".to_string(),
        )
        .expect("open Change Session");
    store
        .record_provider_session(
            &session.id,
            "provider:bound-workspace".to_string(),
            workspace.to_string(),
        )
        .expect("bind Provider Workspace");
    store.session(&session.id).expect("bound Session").clone()
}

fn managed_path() -> std::path::PathBuf {
    crate::git::workspace_path(&source(), WORKSPACE).expect("managed workspace path")
}

fn available() -> crate::git::WorkspaceAvailability {
    crate::git::WorkspaceAvailability::Available(crate::git::VerifiedWorkspace {
        id: WORKSPACE.to_string(),
        path: managed_path(),
        branch: "sdable/managed-workspace".to_string(),
        head: None,
        git_dir: managed_path().join(".git"),
        common_dir: source().join(".git"),
    })
}

#[test]
fn source_root_binding_survives_change_workspace_retirement() {
    let session = bound_session(&source().to_string_lossy());
    let invalid = confirmed_invalid(&session, &change("removed"), &source(), |_| {
        panic!("retired Workspace must decide from its own fact")
    })
    .unwrap();
    assert!(!invalid);
}

#[test]
fn reclaimed_managed_workspace_rejects_new_input() {
    let session = bound_session(&managed_path().to_string_lossy());
    let invalid = confirmed_invalid(&session, &change("removed"), &source(), |_| {
        panic!("retired Workspace must decide from its own fact")
    })
    .unwrap();
    assert!(invalid);
}

#[test]
fn missing_managed_directory_rejects_new_input() {
    let session = bound_session(&managed_path().to_string_lossy());
    let invalid = confirmed_invalid(&session, &change("active"), &source(), |_| {
        Ok(crate::git::WorkspaceAvailability::Missing {
            path: managed_path(),
        })
    })
    .unwrap();
    assert!(invalid);
}

#[test]
fn available_managed_workspace_accepts_new_input() {
    let session = bound_session(&managed_path().to_string_lossy());
    let invalid =
        confirmed_invalid(&session, &change("active"), &source(), |_| Ok(available())).unwrap();
    assert!(!invalid);
}

#[test]
fn restored_managed_directory_allows_the_original_binding_again() {
    let session = bound_session(&managed_path().to_string_lossy());
    let missing = confirmed_invalid(&session, &change("active"), &source(), |_| {
        Ok(crate::git::WorkspaceAvailability::Missing {
            path: managed_path(),
        })
    })
    .unwrap();
    assert!(missing);
    let restored =
        confirmed_invalid(&session, &change("active"), &source(), |_| Ok(available())).unwrap();
    assert!(!restored);
}

#[test]
fn unmanaged_or_planned_binding_is_not_invalidated_by_change_facts() {
    let session = bound_session(&managed_path().to_string_lossy());
    let invalid = confirmed_invalid(&session, &change("planned"), &source(), |_| {
        panic!("a planned Workspace has no directory to observe")
    })
    .unwrap();
    assert!(!invalid);

    let unmanaged = bound_session("/project/other");
    let invalid = confirmed_invalid(&unmanaged, &change("removed"), &source(), |_| {
        panic!("another directory is not owned by this Change Workspace")
    })
    .unwrap();
    assert!(!invalid);
}
