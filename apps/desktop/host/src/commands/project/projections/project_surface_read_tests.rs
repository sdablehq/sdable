#![cfg(test)]
use super::super::candidate_gate::read_tests::Fixture;
use super::*;

#[test]
fn navigation_consumer_reads_old_complete_facts_before_writers_release() {
    let fixture = Fixture::new();
    let before = serde_json::to_value(
        read_session_navigation(
            &fixture.controller.authority,
            &fixture.project,
            &fixture.session,
        )
        .unwrap(),
    )
    .unwrap();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let session = fixture.session.clone();
    let observed = fixture.while_writers_wait(move || {
        serde_json::to_value(
            read_session_navigation(&controller.authority, &project, &session).unwrap(),
        )
        .unwrap()
    });
    assert_eq!(observed, before);
    let after = serde_json::to_value(
        read_session_navigation(
            &fixture.controller.authority,
            &fixture.project,
            &fixture.session,
        )
        .unwrap(),
    )
    .unwrap();
    assert_ne!(
        after, before,
        "committed archive must be visible on the next read"
    );
}

#[test]
fn navigation_consumer_rejects_a_session_outside_the_project() {
    let fixture = Fixture::new();
    let error = read_session_navigation(
        &fixture.controller.authority,
        &fixture.project,
        &sdable_core::session::SessionId::from("missing".to_owned()),
    )
    .err()
    .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("Session not found in Project")
    );
}
