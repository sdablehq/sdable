#![cfg(test)]
use super::super::candidate_gate::read_tests::Fixture;
use super::*;
use sdable_core::{
    authority::CommandId,
    authority_storage::AuthorityRepository,
    session::SessionStore,
};
use std::{sync::mpsc, time::Duration};

pub(in crate::commands) fn while_session_writer_waits<T: Send + 'static>(
    fixture: &Fixture,
    read: impl FnOnce() -> T + Send + 'static,
) -> T {
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let session = fixture.session.clone();
    let path = fixture.directory.path().join("project.sqlite3");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let sessions = fixture.sessions.clone();
    let active = std::thread::spawn(move || {
        let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
        let mut previous = sessions.lock_change(&project, &change).unwrap();
        let (_, committed) = repository
            .update_change_with_sessions(
                &project,
                &change,
                &[CommandId::from("realtime-joint".to_owned())],
                &previous,
                |_, next| {
                    next.open_change_session(
                        &project,
                        change.clone(),
                        vec![],
                        sdable_core::authority::Stage::Draft,
                        None,
                        "claude".into(),
                        "new-adapter".into(),
                    )
                    .map_err(ErrorInput::source)?;
                    let turn = crate::commands::definition_recovery::test_support::human_turn(
                        next,
                        &session,
                        "next",
                        sdable_core::session::SessionAnchorKind::UserMessage,
                    );
                    next.finish_turn(
                        &turn.id,
                        sdable_core::session::AgentTurnStatus::Completed,
                        None,
                        None,
                        30,
                    )
                    .map_err(ErrorInput::source)?;
                    entered_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
                    Ok(())
                },
            )
            .unwrap();
        previous.adopt_committed(committed).unwrap();
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let controller = fixture.sessions.clone();
    let project = fixture.project.clone();
    let (waiting_tx, waiting_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let waiting = std::thread::spawn(move || {
        waiting_tx.send(()).unwrap();
        let mut writer = controller.lock(&project).unwrap();
        let mut next: SessionStore = writer.clone();
        next.open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "queued".into(),
            "queued".into(),
        )
        .unwrap();
        writer.persist(next).unwrap();
        done_tx.send(()).unwrap();
    });
    waiting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(done_rx.recv_timeout(Duration::from_millis(50)).is_err());
    let (read_tx, read_rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        assert!(read_tx.send(read()).is_ok());
    });
    let observed = read_rx.recv_timeout(Duration::from_secs(2));
    let writer_still_waits = done_rx.try_recv().is_err();
    release_tx.send(()).unwrap();
    active.join().unwrap();
    waiting.join().unwrap();
    reader.join().unwrap();
    assert!(
        writer_still_waits,
        "consumer must finish before the active transaction releases"
    );
    observed.expect("production consumer must bypass Session writer")
}

#[test]
fn change_adapter_consumer_returns_old_complete_set_while_session_writer_waits() {
    let fixture = Fixture::new();
    let sessions = fixture.sessions.clone();
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let observed = while_session_writer_waits(&fixture, move || {
        change_scope_adapters(&sessions, &project, &change).unwrap()
    });
    assert_eq!(observed, BTreeSet::from(["codex".into()]));
    assert_eq!(
        change_scope_adapters(&fixture.sessions, &fixture.project, &fixture.change).unwrap(),
        BTreeSet::from(["codex".into(), "claude".into()])
    );
}

#[test]
fn change_adapter_consumer_preserves_empty_scope_and_closed_project_refusal() {
    let fixture = Fixture::new();
    assert!(
        change_scope_adapters(
            &fixture.sessions,
            &fixture.project,
            &ChangeId::from("absent".to_owned())
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        change_scope_adapters(
            &fixture.sessions,
            &ProjectId::from("other".to_owned()),
            &fixture.change
        )
        .is_err()
    );
    fixture.sessions.remove(&fixture.project).unwrap();
    assert!(change_scope_adapters(&fixture.sessions, &fixture.project, &fixture.change).is_err());
}
