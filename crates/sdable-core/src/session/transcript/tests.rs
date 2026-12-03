#![cfg(test)]
use super::*;

fn unread_session() -> (SessionStore, AgentSession) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("project:read-markers".to_string()),
            SessionSpace::Changes,
            "adapter".into(),
            "open".into(),
        )
        .unwrap();
    store.seed_test_anchor(
        &session.id,
        "first",
        SessionAnchorKind::UserMessage,
        Some(SessionMessageSource::Composer),
    );
    store.seed_test_anchor(
        &session.id,
        "second",
        SessionAnchorKind::AssistantTurn,
        None,
    );
    (store, session)
}

#[test]
fn read_marker_merges_stale_revision_without_overwriting_session_updates() {
    let (mut store, session) = unread_session();
    let routed = store
        .record_provider_session(&session.id, "provider:first".into(), "/workspace".into())
        .unwrap();
    let observed = store
        .record_connection(
            &session.id,
            "connected".into(),
            routed.revision,
            SessionStatus::Connected,
            None,
        )
        .unwrap();
    let read_through = store.latest_anchor_sequence(&session.id);
    store
        .record_model_selection(
            &session.id,
            "next-model".into(),
            observed.revision,
            "next-model".into(),
            Some("high".into()),
            Some("fast".into()),
        )
        .unwrap();
    let latest = store
        .record_provider_session(&session.id, "provider:latest".into(), "/workspace".into())
        .unwrap();
    store.seed_test_anchor(
        &session.id,
        "arrived-after-read",
        SessionAnchorKind::AssistantTurn,
        None,
    );
    assert_eq!((observed.revision, latest.revision), (2, 4));

    let marked = store
        .mark_read(
            &session.id,
            "read-observed-prefix".into(),
            observed.revision,
            read_through,
        )
        .expect("a read prefix remains valid after unrelated Session updates");
    let mut expected = latest;
    expected.last_read_sequence = read_through;
    expected.revision += 1;
    assert_eq!(marked, expected);
    assert_eq!(store.unread_event_count(&session.id), 1);
}

#[test]
fn read_markers_merge_out_of_order_without_revision_churn() {
    let (mut store, observed) = unread_session();
    let marked = store
        .mark_read(&observed.id, "later".into(), observed.revision, Some(1))
        .unwrap();
    for (command, sequence) in [("earlier", Some(0)), ("same", Some(1)), ("empty", None)] {
        let result = store
            .mark_read(&observed.id, command.into(), observed.revision, sequence)
            .expect("older observations merge without moving the read marker backwards");
        assert_eq!(result, marked);
    }
    assert_eq!(store.session(&observed.id), Some(marked));
    assert_eq!(store.unread_event_count(&observed.id), 0);
}

#[test]
fn invalid_read_markers_preserve_state_and_typed_failures() {
    let (mut store, observed) = unread_session();
    store
        .mark_read(&observed.id, "read".into(), observed.revision, Some(0))
        .unwrap();
    let before = serde_json::to_value(&store).unwrap();
    assert_eq!(
        store.mark_read(&observed.id, "future".into(), observed.revision, Some(2)),
        Err(SessionError::ReadBeyondTranscript {
            requested: 2,
            latest: 1,
        })
    );
    let missing = SessionId::from("session:missing".to_string());
    assert_eq!(
        store.mark_read(&missing, "missing".into(), 0, Some(0)),
        Err(SessionError::SessionNotFound(missing))
    );
    for (revision, sequence) in [
        (observed.revision, Some(1)),
        (observed.revision + 1, Some(0)),
    ] {
        assert_eq!(
            store.mark_read(&observed.id, "read".into(), revision, sequence),
            Err(SessionError::CommandPayloadMismatch("read".into()))
        );
    }
    assert_eq!(serde_json::to_value(&store).unwrap(), before);

    store
        .mark_read(&observed.id, "future".into(), observed.revision, Some(1))
        .unwrap();
    assert_eq!(store.unread_event_count(&observed.id), 0);
}

#[test]
fn read_marker_commit_failure_retry_and_restart_preserve_receipts() {
    let (original, observed) = unread_session();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &observed.project_id, &original).unwrap();

    let mut next = original.clone();
    let receipt = next
        .mark_read(
            &observed.id,
            "read-first".into(),
            observed.revision,
            Some(0),
        )
        .unwrap();
    let mut connection =
        crate::project_storage::ProjectDatabase::open(&path, &observed.project_id).unwrap();
    connection
        .execute_batch(
            "CREATE TEMP TRIGGER reject_read_receipt BEFORE INSERT ON session_command_receipts
             BEGIN SELECT RAISE(ABORT, 'injected receipt write failure'); END;",
        )
        .unwrap();
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let error = next
        .persist_project_delta_in(&transaction, &observed.project_id, &original)
        .unwrap_err();
    assert!(
        error.to_string().contains("injected receipt write failure"),
        "unexpected persistence failure: {error:?}"
    );
    drop(transaction);
    let after_failure = SessionStore::load_project(&path, &observed.project_id).unwrap();
    assert_eq!(
        serde_json::to_value(&after_failure).unwrap(),
        serde_json::to_value(&original).unwrap()
    );

    connection
        .execute_batch("DROP TRIGGER reject_read_receipt;")
        .unwrap();
    drop(connection);
    let mut retry = after_failure.clone();
    assert_eq!(
        retry
            .mark_read(
                &observed.id,
                "read-first".into(),
                observed.revision,
                Some(0)
            )
            .unwrap(),
        receipt
    );
    retry
        .persist_project_delta(&path, &observed.project_id, &after_failure)
        .unwrap();

    let mut restarted = SessionStore::load_project(&path, &observed.project_id).unwrap();
    let committed = restarted.clone();
    restarted
        .mark_read(
            &observed.id,
            "read-later".into(),
            observed.revision,
            Some(1),
        )
        .unwrap();
    restarted
        .persist_project_delta(&path, &observed.project_id, &committed)
        .unwrap();
    let mut reopened = SessionStore::load_project(&path, &observed.project_id).unwrap();
    let before_replay = serde_json::to_value(&reopened).unwrap();
    assert_eq!(
        reopened
            .mark_read(
                &observed.id,
                "read-first".into(),
                observed.revision,
                Some(0)
            )
            .unwrap(),
        receipt
    );
    assert_eq!(serde_json::to_value(&reopened).unwrap(), before_replay);
    assert_eq!(
        reopened.session(&observed.id).unwrap().last_read_sequence,
        Some(1)
    );
    assert_eq!(reopened.unread_event_count(&observed.id), 0);
}

#[test]
fn command_payload_conflict_preserves_identity_and_declares_input_refusal() {
    let (mut store, session) = unread_session();
    store
        .mark_read(
            &session.id,
            "same-command".into(),
            session.revision,
            Some(0),
        )
        .unwrap();
    let failure = store
        .existing_command("same-command", "different input")
        .unwrap_err();
    assert!(
        matches!(failure.root_failure(), SessionError::CommandPayloadMismatch(id) if id == "same-command")
    );
    assert!(crate::error::ErrorInput::source(failure).is_rejection());
}
