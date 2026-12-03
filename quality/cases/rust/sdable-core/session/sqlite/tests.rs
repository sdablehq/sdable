#![cfg(test)]
use super::*;

fn fixture() -> (SessionStore, SessionId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("project".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "create".into(),
        )
        .unwrap();
    (store, session.id)
}

fn begin(store: &mut SessionStore, session: &SessionId, id: &str) -> TurnId {
    let turn = TurnId::from(id.to_string());
    store
        .begin_turn(
            turn.clone(),
            session,
            "model".into(),
            None,
            None,
            None,
            format!("fingerprint-{id}"),
            format!("assistant-{id}"),
            1,
        )
        .unwrap();
    turn
}

#[test]
fn fresh_session_17_schema_has_only_identity_and_governance_tables() {
    let dir = tempfile::tempdir().unwrap();
    let db = open_database(&dir.path().join("sessions.sqlite3")).unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, CONVERSATION_SCHEMA_VERSION);
    let tables = db
        .prepare("SELECT name FROM sqlite_schema WHERE type='table'")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<std::result::Result<Vec<_>, _>>()
        .unwrap();
    for required in [
        "session_anchors",
        "definition_proposals",
        "interaction_responses",
        "delegated_facts",
        "pending_delegated_messages",
        "pending_parent_deliveries",
    ] {
        assert!(tables.contains(&required.to_string()), "missing {required}");
    }
    for retired in [
        "transcript_entries",
        "transcript_parts",
        "transcript_branches",
        "turn_checkpoints",
        "turn_checkpoint_parts",
    ] {
        assert!(
            !tables.contains(&retired.to_string()),
            "retired table {retired}"
        );
    }
}

#[test]
fn old_session_schema_is_not_opened_as_current_without_explicit_upgrade() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE sessions (id TEXT PRIMARY KEY); PRAGMA user_version=16;")
        .unwrap();
    assert!(initialize_schema(&db).is_err());
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 16);
}

#[test]
fn sqlite_preserves_turn_identity_and_rejects_two_active_turns() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, session) = fixture();
    let first = begin(&mut store, &session, "first");
    store.persist(&path).unwrap();
    let db = open_database(&path).unwrap();
    assert!(
        db.execute(
            "INSERT INTO turns(id,session_id,event_id,status,phase,started_at_ms,revision)
        VALUES('second',?1,'assistant-second','starting','accepted',2,0)",
            [session.as_str()]
        )
        .is_err()
    );
    drop(db);
    let loaded = SessionStore::load(&path).unwrap();
    assert_eq!(loaded.turns_for_session(&session).len(), 1);
    assert_eq!(
        loaded.turn(&first).unwrap().input_fingerprint.as_deref(),
        Some("fingerprint-first")
    );
}

#[test]
fn restart_marks_dispatched_turn_unknown_without_reconstructing_assistant_body() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, session) = fixture();
    let turn = begin(&mut store, &session, "dispatched");
    store.mark_turn_running(&turn).unwrap();
    store.mark_turn_dispatched(&turn).unwrap();
    store
        .enqueue_message(
            &session,
            TurnId::from("queued-after-restart".to_string()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "fixture".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "do not replay".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store.persist(&path).unwrap();
    let loaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        loaded.turn(&turn).unwrap().outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    assert!(
        loaded
            .turn(&turn)
            .unwrap()
            .error
            .unwrap()
            .contains("outcome is unknown")
    );
    assert!(loaded.anchors_for_session(&session).is_empty());
    let queue = loaded.message_queue(&session).unwrap();
    assert!(queue.paused);
    assert_eq!(queue.pause_reason, Some(QueuePauseReason::Recovered));
    assert_eq!(queue.messages.len(), 1);
    assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
    assert_eq!(queue.messages[0].input.content, "do not replay");
    assert_eq!(loaded.turns_for_session(&session).len(), 1);
}

#[test]
fn restart_before_dispatch_is_a_known_retryable_failure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, session) = fixture();
    let turn = begin(&mut store, &session, "before-dispatch");
    store.persist(&path).unwrap();
    let loaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        loaded.turn(&turn).unwrap().outcome,
        Some(AgentTurnOutcome::Failed)
    );
    assert!(
        loaded
            .turn(&turn)
            .unwrap()
            .error
            .unwrap()
            .contains("before Provider dispatch")
    );
}

#[test]
fn failed_delta_transaction_does_not_publish_a_conflicting_turn() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, session) = fixture();
    let first = begin(&mut store, &session, "first");
    store.persist(&path).unwrap();
    let mut invalid = store.clone();
    let mut conflicting = store.turn(&first).unwrap();
    conflicting.id = TurnId::from("conflict".to_string());
    conflicting.event_id = "assistant-conflict".into();
    conflicting.input_fingerprint = Some("other".into());
    invalid.turns.insert(conflicting.id.clone(), conflicting);
    assert!(invalid.persist_delta(&path, &store).is_err());
    let loaded = SessionStore::load(&path).unwrap();
    assert_eq!(loaded.turns_for_session(&session).len(), 1);
    assert_eq!(loaded.turns_for_session(&session)[0].id, first);
}

#[test]
fn interaction_response_is_durable_idempotent_and_keeps_exact_decision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, session) = fixture();
    let turn = begin(&mut store, &session, "interaction");
    let request = serde_json::json!({"question": "Proceed?"});
    let response = serde_json::json!({"answer": "yes"});
    let first = store
        .record_interaction_response(
            "req-1",
            &session,
            Some(&turn),
            "questions",
            request.clone(),
            response.clone(),
            Some(("assistant-interaction", "part-1")),
        )
        .unwrap();
    assert!(first.created);
    store
        .submit_interaction(
            "durable-source",
            &session,
            Some(&turn),
            InteractionKind::Questions,
            serde_json::json!({"kind":"questions","arguments":{"questions":[]}}),
            false,
        )
        .unwrap();
    store.persist(&path).unwrap();
    let mut loaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        loaded.interaction_response("req-1"),
        Some(first.fact.clone())
    );
    assert!(
        !loaded
            .record_interaction_response(
                "req-1",
                &session,
                Some(&turn),
                "questions",
                request.clone(),
                response,
                Some(("assistant-interaction", "part-1"))
            )
            .unwrap()
            .created
    );
    assert!(matches!(
        loaded.record_interaction_response(
            "req-1",
            &session,
            Some(&turn),
            "questions",
            request.clone(),
            serde_json::json!({"answer":"no"}),
            Some(("assistant-interaction", "part-1"))
        ),
        Err(SessionError::EventPayloadMismatch(_))
    ));
    assert!(matches!(
        loaded.record_interaction_response(
            "expired-new",
            &session,
            Some(&turn),
            "questions",
            request.clone(),
            serde_json::json!({"answer":"yes"}),
            None,
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
    let other = loaded
        .open_global_session(
            &ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "other-response-session".into(),
        )
        .unwrap()
        .id;
    let other_turn = begin(&mut loaded, &other, "other-response-turn");
    assert!(matches!(
        loaded.record_interaction_response(
            "req-1",
            &session,
            Some(&other_turn),
            "questions",
            request.clone(),
            serde_json::json!({"answer":"yes"}),
            Some(("assistant-interaction", "part-1")),
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
    assert!(matches!(
        loaded.record_interaction_response(
            "durable-source",
            &other,
            Some(&other_turn),
            "questions",
            request.clone(),
            serde_json::json!({"answer":"yes"}),
            None,
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
    assert!(loaded.interaction_response("durable-source").is_none());
    loaded.mark_turn_cancelling(&other_turn).unwrap();
    assert!(matches!(
        loaded.record_interaction_response(
            "cancelling-new",
            &other,
            Some(&other_turn),
            "questions",
            request,
            serde_json::json!({"answer":"yes"}),
            None,
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
    assert_eq!(loaded.interaction_response("req-1"), Some(first.fact));
    assert!(loaded.interaction_response("expired-new").is_none());
    assert!(loaded.interaction_response("cancelling-new").is_none());
}

#[test]
fn delta_writes_one_session_without_touching_an_unrelated_anchor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    let (mut store, first) = fixture();
    let second = store
        .open_global_session(
            &ProjectId::from("project".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "second".into(),
        )
        .unwrap()
        .id;
    store.seed_test_anchor(
        &second,
        "second-anchor",
        SessionAnchorKind::UserMessage,
        None,
    );
    store.persist(&path).unwrap();
    let db = open_database(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE mutation_audit(session_id TEXT);
        CREATE TRIGGER audit_anchor_change AFTER UPDATE ON session_anchors BEGIN
          INSERT INTO mutation_audit VALUES(OLD.session_id); END;
        CREATE TRIGGER audit_anchor_delete AFTER DELETE ON session_anchors BEGIN
          INSERT INTO mutation_audit VALUES(OLD.session_id); END;",
    )
    .unwrap();
    drop(db);
    let previous = store.clone();
    store.seed_test_anchor(&first, "first-anchor", SessionAnchorKind::UserMessage, None);
    store.persist_delta(&path, &previous).unwrap();
    assert_eq!(
        SessionStore::load(&path)
            .unwrap()
            .anchors_for_session(&second)
            .len(),
        1
    );
    let db = open_database(&path).unwrap();
    let mutations: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM mutation_audit WHERE session_id=?1",
            [second.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(mutations, 0);
}

#[test]
fn cancellation_wins_provider_completion_race() {
    let (mut store, session) = fixture();
    let turn = begin(&mut store, &session, "cancel");
    store.mark_turn_running(&turn).unwrap();
    store.mark_turn_dispatched(&turn).unwrap();
    let first = store.mark_turn_cancelling(&turn).unwrap();
    assert_eq!(
        store.mark_turn_cancelling(&turn).unwrap().revision,
        first.revision
    );
    store.mark_turn_settling(&turn).unwrap();
    let terminal = store
        .finish_turn(&turn, AgentTurnStatus::Interrupted, None, None, 2)
        .unwrap();
    assert_eq!(
        store
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 3)
            .unwrap(),
        terminal
    );
    assert_eq!(terminal.outcome, Some(AgentTurnOutcome::Interrupted));
}
