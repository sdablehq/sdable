#![cfg(test)]
use super::super::{
    candidate_gate::read_tests::Fixture, session_realtime::read_tests::while_session_writer_waits,
};
use super::*;

#[test]
fn turn_consumer_returns_old_complete_turns_while_session_writer_waits() {
    let fixture = Fixture::new();
    let before =
        serde_json::to_value(read_agent_turns(&fixture.sessions, &fixture.session).unwrap())
            .unwrap();
    let sessions = fixture.sessions.clone();
    let session = fixture.session.clone();
    let observed = while_session_writer_waits(&fixture, move || {
        serde_json::to_value(read_agent_turns(&sessions, &session).unwrap()).unwrap()
    });
    assert_eq!(observed, before);
    assert_eq!(
        read_agent_turns(&fixture.sessions, &fixture.session)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn turn_consumer_preserves_unavailable_and_closed_session_refusal() {
    let fixture = Fixture::new();
    assert!(
        read_agent_turns(
            &fixture.sessions,
            &sdable_core::session::SessionId::from("absent".to_owned())
        )
        .is_err()
    );
    fixture.sessions.remove(&fixture.project).unwrap();
    assert!(read_agent_turns(&fixture.sessions, &fixture.session).is_err());
}

#[test]
fn routed_scoped_readers_bypass_writer_and_preserve_missing_or_closed_routes() {
    let fixture = Fixture::new();
    let sessions = fixture.sessions.clone();
    let session = fixture.session.clone();
    let turn = read_agent_turns(&sessions, &session).unwrap()[0].id.clone();
    let read_turn = turn.clone();
    while_session_writer_waits(&fixture, move || {
        assert!(sessions.read_optional_session(&session).unwrap().is_some());
        assert!(
            sessions
                .read_turn(&read_turn)
                .unwrap()
                .turn(&read_turn)
                .is_some()
        );
        assert!(
            sessions
                .read_turn_state(&read_turn)
                .unwrap()
                .turn(&read_turn)
                .is_some()
        );
        assert!(
            sessions
                .read_interaction(&session, "absent")
                .unwrap()
                .interaction("absent")
                .is_none()
        );
    });
    let absent = sdable_core::session::SessionId::from("absent".to_owned());
    let absent_turn = sdable_core::session::TurnId::from("absent".to_owned());
    assert!(
        fixture
            .sessions
            .read_optional_session(&absent)
            .unwrap()
            .is_none()
    );
    assert!(fixture.sessions.read_turn(&absent_turn).is_err());
    assert!(fixture.sessions.read_turn_state(&absent_turn).is_err());
    assert!(
        fixture
            .sessions
            .read_interaction(&absent, "absent")
            .is_err()
    );
    fixture.sessions.remove(&fixture.project).unwrap();
    assert!(fixture.sessions.read_session(&fixture.session).is_err());
    assert!(fixture.sessions.read_turn(&turn).is_err());
    assert!(
        fixture
            .sessions
            .read_interaction(&fixture.session, "absent")
            .is_err()
    );
}
