#![cfg(test)]
use super::*;

fn queued_turn() -> (SessionStore, SessionId, TurnId, QueuedMessageInput) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("phase-project".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "phase-session".into(),
        )
        .unwrap();
    let turn_id = TurnId::from("phase-turn".to_owned());
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "Undelivered Human input".into(),
        images: Vec::new(),
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    store
        .enqueue_message(&session.id, turn_id.clone(), input.clone())
        .unwrap();
    assert_eq!(
        store
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id,
        turn_id
    );
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "fingerprint".into(),
            "assistant:phase-turn".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&turn_id).unwrap();
    store.mark_turn_dispatched(&turn_id).unwrap();
    (store, session.id, turn_id, input)
}

#[test]
fn core_schema_omits_agent_body_tables_and_persists_occurrence_anchors() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("anchors.sqlite3");
    let (mut store, session, turn, _) = queued_turn();
    let assistant = store
        .settle_assistant_anchor(&turn, Some("provider-turn".into()), false, None)
        .unwrap();
    store
        .finish_turn(
            &turn,
            AgentTurnStatus::Completed,
            Some("provider-turn".into()),
            None,
            2,
        )
        .unwrap();
    store.persist(&path).unwrap();

    let connection = open_database(&path).unwrap();
    let mut table_statement = connection
        .prepare("SELECT name FROM sqlite_master WHERE type='table'")
        .unwrap();
    let tables = table_statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(tables.iter().all(|name| !matches!(
        name.as_str(),
        "transcript_entries" | "transcript_parts" | "turn_checkpoints" | "turn_checkpoint_parts"
    )));
    let mut column_statement = connection
        .prepare("PRAGMA table_info(session_anchors)")
        .unwrap();
    let columns = column_statement
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(
        !columns
            .iter()
            .any(|name| matches!(name.as_str(), "content" | "parts"))
    );
    drop(table_statement);
    drop(column_statement);
    drop(connection);

    let restored = SessionStore::load(&path).unwrap();
    let anchors = restored.anchors_for_session(&session);
    assert_eq!(anchors.len(), 2);
    assert_eq!(anchors[0].event_id, "user:phase-turn");
    assert_eq!(anchors[0].kind, SessionAnchorKind::UserMessage);
    assert_eq!(anchors[0].source, Some(SessionMessageSource::Composer));
    assert_eq!(anchors[1], assistant);
    assert_eq!(anchors[1].turn_id.as_ref(), Some(&turn));
    assert_eq!(
        anchors[1].provider_turn_id.as_deref(),
        Some("provider-turn")
    );
    assert_eq!(
        restored.turn(&turn).unwrap().input_fingerprint.as_deref(),
        Some("fingerprint")
    );
    assert!(
        restored
            .turn_for_submission(&turn, &session, "wrong fingerprint")
            .is_err()
    );
}

#[test]
fn unknown_dispatched_turn_keeps_pending_input_without_inventing_completion() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("unknown.sqlite3");
    let (store, session, turn, input) = queued_turn();
    store.persist(&path).unwrap();

    let mut recovered = SessionStore::load(&path).unwrap();
    let interrupted = recovered.turn(&turn).unwrap();
    assert_eq!(interrupted.status, AgentTurnStatus::Interrupted);
    assert_eq!(interrupted.outcome, Some(AgentTurnOutcome::Unknown));
    assert!(recovered.anchor(&session, "assistant:phase-turn").is_none());
    let human = recovered.anchor(&session, "user:phase-turn").unwrap();
    assert_eq!(human.kind, SessionAnchorKind::UserMessage);
    assert_eq!(human.turn_id.as_ref(), Some(&turn));
    let queue = recovered.message_queue(&session).unwrap();
    assert_eq!(queue.messages[0].state, QueueMessageState::Dispatched);
    assert_eq!(queue.messages[0].input.content, input.content);
    assert_eq!(queue.messages[0].original_input.content, input.content);
    assert!(recovered.claim_queued_message(&session).unwrap().is_none());
    assert!(
        recovered
            .turn_for_submission(&turn, &session, "wrong fingerprint")
            .is_err()
    );
}

#[test]
fn known_terminal_turn_scrubs_pending_body_but_keeps_input_identity() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known.sqlite3");
    let (mut store, session, turn, input) = queued_turn();
    store
        .finish_turn(
            &turn,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            2,
        )
        .unwrap();
    store.persist(&path).unwrap();

    let mut recovered = SessionStore::load(&path).unwrap();
    assert_eq!(
        recovered.turn(&turn).unwrap().outcome,
        Some(AgentTurnOutcome::Failed)
    );
    let queue = recovered.message_queue(&session).unwrap();
    let message = &queue.messages[0];
    assert!(message.input.content.is_empty());
    assert!(message.original_input.content.is_empty());
    assert!(!message.original_input_digest.is_empty());
    assert_eq!(
        recovered
            .anchor(&session, "user:phase-turn")
            .unwrap()
            .turn_id,
        Some(turn.clone())
    );
    assert!(
        recovered
            .turn_for_submission(&turn, &session, "wrong fingerprint")
            .is_err()
    );
    recovered
        .enqueue_message(&session, turn.clone(), input.clone())
        .unwrap();
    let mut conflicting = input;
    conflicting.content = "Different Human input".into();
    assert!(
        recovered
            .enqueue_message(&session, turn, conflicting)
            .is_err()
    );
}
