#![cfg(test)]
use super::*;
use crate::commands::evidence_review_submission::test_support::fixture;
use sdable_core::session::{AgentTurnStatus, SessionStore, TurnId};

#[test]
fn initial_review_reads_requester_and_turn_from_persisted_change_scope() {
    let f = fixture();
    let path = f.directory.path().join("project.sqlite3");
    let repository = sdable_core::authority_storage::AuthorityRepository::open_project(
        &path,
        &f.input.project_id,
    )
    .unwrap();
    let reviewer_only = repository
        .read_session_scope(
            &f.input.project_id,
            &sdable_core::session::SessionReadScope::Session(f.reviewer.id.clone()),
        )
        .unwrap();
    let (authority, work) = repository
        .read_change_fixture(&f.input.project_id, &f.input.change_id)
        .unwrap();
    let former_error =
        sdable_core::authority_storage::AuthorityRepository::review_initial_dispatch_input(
            &f.reviewer,
            &reviewer_only,
            &authority,
            &work.review_facts(),
            &f.input.material_basis,
        )
        .unwrap_err();
    assert!(
        former_error
            .as_error()
            .to_string()
            .contains("Review requester Session is unavailable")
    );
    require_initial_review_request(&repository, &f.reviewer, &f.input.material_basis)
        .expect("persisted requester must be available after SQL reopen");

    let previous = SessionStore::read_project_snapshot(&path, &f.input.project_id).unwrap();
    let mut next = previous.clone();
    next.finish_turn(
        &TurnId::from("worker-turn".to_owned()),
        AgentTurnStatus::Completed,
        None,
        None,
        200,
    )
    .unwrap();
    next.persist_project_delta(&path, &f.input.project_id, &previous)
        .unwrap();
    require_initial_review_request(&repository, &f.reviewer, &f.input.material_basis)
        .expect("normal completion is not cancellation");
}

#[test]
fn initial_review_still_rejects_failed_requester_turn() {
    let f = fixture();
    let path = f.directory.path().join("project.sqlite3");
    let previous = SessionStore::read_project_snapshot(&path, &f.input.project_id).unwrap();
    let mut next = previous.clone();
    next.finish_turn(
        &TurnId::from("worker-turn".to_owned()),
        AgentTurnStatus::Failed,
        Some("requester failed".into()),
        None,
        200,
    )
    .unwrap();
    next.persist_project_delta(&path, &f.input.project_id, &previous)
        .unwrap();
    let error = require_initial_review_request(&f.repository, &f.reviewer, &f.input.material_basis)
        .unwrap_err();
    assert!(error.is_rejection());
    assert_eq!(
        error
            .find_source::<sdable_core::error::ScopedError>()
            .expect("requester admission keeps its structured refusal")
            .code,
        sdable_core::error::ErrorScope::named("changeAuthorityRejected")
            .descriptor()
            .code
    );
}

#[test]
fn initial_review_still_rejects_missing_requester_session() {
    let f = fixture();
    let path = f.directory.path().join("project.sqlite3");
    let previous = SessionStore::read_project_snapshot(&path, &f.input.project_id).unwrap();
    let mut next = previous.clone();
    next.finish_turn(
        &TurnId::from("worker-turn".to_owned()),
        AgentTurnStatus::Completed,
        None,
        None,
        200,
    )
    .unwrap();
    let revision = next.session(&f.worker.id).unwrap().revision;
    next.delete_session(&f.worker.id, "delete-requester".into(), revision)
        .unwrap();
    next.persist_project_delta(&path, &f.input.project_id, &previous)
        .unwrap();
    let error = require_initial_review_request(&f.repository, &f.reviewer, &f.input.material_basis)
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Review requester Session is unavailable")
    );
}
