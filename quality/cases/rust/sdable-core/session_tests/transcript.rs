#![cfg(test)]
use super::*;

#[test]
fn host_anchors_are_idempotent_and_cannot_rewrite_identity() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".into(),
            "open-anchors".into(),
        )
        .unwrap();
    let turn = TurnId::from("anchor-turn".to_string());
    store
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "assistant-anchor".into(),
            1,
        )
        .unwrap();
    let first = store.admit_human_anchor(&session.id, &turn, "human-anchor",
        SessionAnchorKind::UserMessage, SessionMessageSource::Composer,
        "A concise title followed by private input that must never become a retained event body after the title truncation limit is reached: highly sensitive tail 12345").unwrap();
    assert_eq!(first.sequence, 0);
    assert_eq!(store.admit_human_anchor(&session.id, &turn, "human-anchor",
        SessionAnchorKind::UserMessage, SessionMessageSource::Composer,
        "A concise title followed by private input that must never become a retained event body after the title truncation limit is reached: highly sensitive tail 12345").unwrap(), first);
    assert!(matches!(
        store.admit_human_anchor(
            &session.id,
            &turn,
            "human-anchor",
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "different"
        ),
        Err(SessionError::EventPayloadMismatch(_))
    ));
    assert_eq!(store.anchors_for_session(&session.id).len(), 1);
    let serialized = serde_json::to_string(&store).unwrap();
    assert!(!serialized.contains("highly sensitive tail 12345"));
}

#[test]
fn read_marker_counts_host_occurrences_and_rejects_future_sequence() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".into(),
            "open-read".into(),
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
    assert_eq!(store.unread_event_count(&session.id), 2);
    let marked = store
        .mark_read(&session.id, "mark-first".into(), 0, Some(0))
        .unwrap();
    assert_eq!(marked.last_read_sequence, Some(0));
    assert_eq!(store.unread_event_count(&session.id), 1);
    assert_eq!(
        store
            .mark_read(&session.id, "mark-first".into(), 0, Some(0))
            .unwrap(),
        marked
    );
    assert!(matches!(
        store.mark_read(&session.id, "too-far".into(), 1, Some(8)),
        Err(SessionError::ReadBeyondTranscript {
            requested: 8,
            latest: 1
        })
    ));
    store.seed_test_anchor(
        &session.id,
        "third",
        SessionAnchorKind::HistoricalOccurrence,
        None,
    );
    assert_eq!(store.unread_event_count(&session.id), 2);
}
