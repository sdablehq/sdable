#![cfg(test)]
use super::*;

fn open_session(store: &mut SessionStore, command: &str) -> SessionId {
    store
        .open_global_session(
            &ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            command.into(),
        )
        .unwrap()
        .id
}

fn begin_turn(store: &mut SessionStore, session: &SessionId, id: &str, at_ms: u64) -> TurnId {
    let turn = TurnId::from(id.to_owned());
    store
        .begin_turn(
            turn.clone(),
            session,
            "model".into(),
            None,
            None,
            None,
            format!("fingerprint:{id}"),
            format!("assistant:{id}"),
            at_ms,
        )
        .unwrap();
    turn
}

#[test]
fn human_source_and_assistant_identity_round_trip_without_a_body_transcript() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.sqlite3");
    let mut store = SessionStore::default();
    let session = open_session(&mut store, "open");

    let command_turn = begin_turn(&mut store, &session, "command", 1);
    let command = store
        .admit_human_anchor(
            &session,
            &command_turn,
            "user:command",
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "Run the confirmed command",
        )
        .unwrap();
    store
        .finish_turn(&command_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();

    let composer_turn = begin_turn(&mut store, &session, "composer", 3);
    let composer = store
        .admit_human_anchor(
            &session,
            &composer_turn,
            "user:composer",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Refine the plan",
        )
        .unwrap();
    let assistant = store
        .settle_assistant_anchor(&composer_turn, Some("provider-turn".into()), true, None)
        .unwrap();
    store
        .finish_turn(
            &composer_turn,
            AgentTurnStatus::Interrupted,
            Some("provider-turn".into()),
            None,
            4,
        )
        .unwrap();
    store.persist(&path).unwrap();

    let restored = SessionStore::load(&path).unwrap();
    let anchors = restored.anchors_for_session(&session);
    assert_eq!(
        anchors,
        vec![command.clone(), composer.clone(), assistant.clone()]
    );
    assert_eq!(anchors[0].source, Some(SessionMessageSource::Sdable));
    assert_eq!(anchors[0].kind, SessionAnchorKind::HumanCommand);
    assert_eq!(anchors[1].source, Some(SessionMessageSource::Composer));
    assert_eq!(anchors[1].kind, SessionAnchorKind::UserMessage);
    assert_eq!(anchors[2].source, None);
    assert_eq!(anchors[2].kind, SessionAnchorKind::AssistantTurn);
    assert_eq!(anchors[2].turn_id.as_ref(), Some(&composer_turn));
    assert_eq!(
        anchors[2].provider_turn_id.as_deref(),
        Some("provider-turn")
    );
    assert!(anchors[2].interrupted);
    assert!(anchors[0].sequence < anchors[1].sequence);
    assert!(anchors[1].sequence < anchors[2].sequence);

    let mut restored = restored;
    assert!(
        restored
            .admit_human_anchor(
                &session,
                &composer_turn,
                "user:composer",
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Sdable,
                "Different source",
            )
            .is_err()
    );
    assert_eq!(restored.anchor(&session, "user:composer"), Some(composer));
}

#[test]
fn source_admission_requires_the_correct_session_and_human_kind() {
    let mut store = SessionStore::default();
    let source_session = open_session(&mut store, "source");
    let other_session = open_session(&mut store, "other");
    let turn = begin_turn(&mut store, &source_session, "owned", 1);
    assert!(
        store
            .admit_human_anchor(
                &other_session,
                &turn,
                "user:wrong-session",
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                "Wrong owner",
            )
            .is_err()
    );
    assert!(
        store
            .admit_human_anchor(
                &source_session,
                &turn,
                "assistant:forged-human",
                SessionAnchorKind::AssistantTurn,
                SessionMessageSource::Composer,
                "Wrong kind",
            )
            .is_err()
    );
    assert!(store.anchors_for_session(&source_session).is_empty());
    assert!(store.anchors_for_session(&other_session).is_empty());
}

#[test]
fn historical_unknown_source_stays_unknown_and_wire_values_are_strict() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("historical.sqlite3");
    let mut store = SessionStore::default();
    let session = open_session(&mut store, "historical");
    let occurrence = store.seed_test_anchor(
        &session,
        "historical:unknown",
        SessionAnchorKind::HistoricalOccurrence,
        None,
    );
    store.persist(&path).unwrap();
    let restored = SessionStore::load(&path).unwrap();
    assert_eq!(
        restored.anchor(&session, "historical:unknown"),
        Some(occurrence.clone())
    );
    assert_eq!(occurrence.source, None);

    let mut wire = serde_json::to_value(&occurrence).unwrap();
    wire.as_object_mut().unwrap().remove("source");
    assert_eq!(
        serde_json::from_value::<SessionAnchor>(wire.clone())
            .unwrap()
            .source,
        None
    );
    wire["source"] = serde_json::json!("invented");
    assert!(serde_json::from_value::<SessionAnchor>(wire).is_err());
}
