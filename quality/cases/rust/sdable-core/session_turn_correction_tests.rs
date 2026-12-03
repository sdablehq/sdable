#![cfg(test)]
use super::*;

fn interrupted_fixture(with_action: bool) -> (SessionStore, SessionId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("project:correction".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "open-correction".into(),
        )
        .unwrap();
    let turn = TurnId::from("original-turn".to_string());
    store
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "original-input".into(),
            "assistant-original".into(),
            1,
        )
        .unwrap();
    store
        .admit_human_anchor(
            &session.id,
            &turn,
            "user-original",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "mistyped",
        )
        .unwrap();
    if with_action {
        store.turns.get_mut(&turn).unwrap().action_execution_id = Some("action-1".into());
    }
    store
        .settle_assistant_anchor(&turn, Some("provider-turn".into()), true, None)
        .unwrap();
    (store, session.id)
}

fn corrected(id: &str, sequence: u64, kind: SessionEventKind) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None, provider_turns: Vec::new(), images: Vec::new(), source: None, event_id: id.into(), sequence, kind,
        content: "Corrected title with extensive context that exceeds the title limit and contains private tail 98765".into(),
        parts: vec![], provider_turn_id: None,
        interrupted: false, replaces_event_id: None }
}

#[test]
fn correction_replaces_only_host_anchors_and_retains_original_identity() {
    let (mut store, session) = interrupted_fixture(false);
    let original = store.correction_target(&session, "user-original").unwrap();
    assert_eq!(original.provider_turn_id, "provider-turn");
    let mut user = corrected("user:corrected-turn", 0, SessionEventKind::UserMessage);
    user.replaces_event_id = Some("user-original".into());
    let mut assistant = corrected("assistant-corrected", 1, SessionEventKind::AssistantMessage);
    assistant.provider_turn_id = Some("provider-corrected".into());
    store
        .commit_correction(&session, "user-original", user, assistant)
        .unwrap();
    let anchors = store.anchors_for_session(&session);
    assert_eq!(anchors.len(), 4);
    assert!(!anchors[0].active && !anchors[1].active);
    assert_eq!(
        anchors[2].replaces_event_id.as_deref(),
        Some("user-original")
    );
    assert!(anchors[2].active && anchors[3].active);
    assert_eq!(
        anchors[3].provider_turn_id.as_deref(),
        Some("provider-corrected")
    );
    assert!(
        !serde_json::to_string(&store)
            .unwrap()
            .contains("private tail 98765")
    );
}

#[test]
fn historical_turn_with_governed_effect_cannot_be_corrected() {
    let (store, session) = interrupted_fixture(true);
    assert!(matches!(
        store.correction_target(&session, "user-original"),
        Err(SessionError::InvalidSessionTransition)
    ));
}

#[test]
fn invalid_replacement_identity_does_not_deactivate_existing_anchors() {
    let (mut store, session) = interrupted_fixture(false);
    let before = store.anchors_for_session(&session);
    let mut user = corrected("not-a-user-turn", 0, SessionEventKind::UserMessage);
    user.replaces_event_id = Some("user-original".into());
    let assistant = corrected("assistant-corrected", 1, SessionEventKind::AssistantMessage);
    assert!(
        store
            .commit_correction(&session, "user-original", user, assistant)
            .is_err()
    );
    assert_eq!(store.anchors_for_session(&session), before);
}
