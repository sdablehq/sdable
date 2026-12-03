#![cfg(test)]
use super::*;

fn session(store: &mut SessionStore) -> AgentSession {
    store
        .open_global_session(
            &ProjectId::from("project".to_string()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
}

fn turn(store: &mut SessionStore, session: &AgentSession) -> AgentTurn {
    store
        .begin_turn(
            TurnId::from("turn".to_string()),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap()
}

#[test]
fn scope_and_identity_cannot_be_relabelled_after_creation() {
    let mut store = SessionStore::default();
    let session = session(&mut store);
    assert!(
        store
            .bind_intent(&session.id, AgentTrigger::EvidenceReview)
            .is_err()
    );
    store
        .bind_intent(&session.id, AgentTrigger::ProjectAssistant)
        .unwrap();
    assert!(
        store
            .bind_intent(&session.id, AgentTrigger::ChangesNewSession)
            .is_err()
    );
    assert_eq!(
        store
            .bind_intent(&session.id, AgentTrigger::ProjectAssistant)
            .unwrap()
            .adapter,
        "agent"
    );
    let turn = turn(&mut store, &session);
    let snapshot = IntentPromptSnapshot {
        intent: AgentIntent::Discuss,
        configuration_revision: 7,
        prompt: "original".into(),
        subagent_model_preference: None,
    };
    store.bind_turn_intent(&turn.id, snapshot.clone()).unwrap();
    let mut changed = snapshot.clone();
    changed.prompt = "changed".into();
    assert!(store.bind_turn_intent(&turn.id, changed).is_err());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    store.persist(&path).unwrap();
    let loaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        loaded.session(&session.id).unwrap().trigger,
        Some(AgentTrigger::ProjectAssistant)
    );
    assert_eq!(
        loaded.turns_for_session(&session.id)[0].intent_snapshot,
        Some(snapshot)
    );
}

#[test]
fn historical_session_with_turns_cannot_receive_a_guessed_identity() {
    let mut store = SessionStore::default();
    let session = session(&mut store);
    turn(&mut store, &session);
    assert!(
        store
            .bind_intent(&session.id, AgentTrigger::ProjectAssistant)
            .is_err()
    );
    assert_eq!(store.session(&session.id).unwrap().trigger, None);
}

#[test]
fn trigger_contract_is_closed_and_execute_is_not_a_stage_inference() {
    assert_eq!(AgentTrigger::Rerun.intent(), AgentIntent::Execute);
    assert_eq!(AgentTrigger::ChangeNewSession.intent(), AgentIntent::Draft);
    assert_eq!(AgentTrigger::EvidenceReview.intent(), AgentIntent::Review);
    assert!(serde_json::from_str::<AgentTrigger>("\"thinking\"").is_err());
    assert!(serde_json::from_str::<AgentIntent>("\"default\"").is_err());
}

#[test]
fn review_snapshot_requires_core_policy() {
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &ProjectId::from("project".to_string()),
            ChangeId::from("change".to_string()),
            vec![],
            Stage::Running,
            None,
            "agent".into(),
            "review".into(),
        )
        .unwrap();
    store
        .bind_intent(&session.id, AgentTrigger::EvidenceReview)
        .unwrap();
    assert!(
        store
            .enqueue_message(
                &session.id,
                TurnId::from("human-review".to_string()),
                QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: Some(IntentPromptSnapshot {
                        intent: AgentIntent::Review,
                        configuration_revision: 1,
                        prompt: crate::evidence::review::POLICY.into(),
                        subagent_model_preference: None,
                    }),
                    model: "model".into(),
                    reasoning_effort: None,
                    service_tier: None,
                    content: "ordinary human message".into(),
                    images: vec![],
                    output_locale: "en-US".into(),
                    permission_mode: "requestApproval".into(),
                }
            )
            .is_err()
    );
    let turn = turn(&mut store, &session);
    let mut snapshot = IntentPromptSnapshot {
        intent: AgentIntent::Review,
        configuration_revision: 1,
        prompt: "replacement policy".into(),
        subagent_model_preference: None,
    };
    assert!(store.bind_turn_intent(&turn.id, snapshot.clone()).is_err());
    snapshot.prompt = crate::evidence::review::turn_prompt("Check recovery");
    store.bind_turn_intent(&turn.id, snapshot).unwrap();
    assert!(crate::session::review_prompt_is_bound(
        crate::evidence::review::POLICY
    ));
    assert!(crate::session::review_prompt_is_bound(
        &crate::session::with_session_role_revision(crate::evidence::review::POLICY, 7)
    ));
    assert!(!crate::session::review_prompt_is_bound(&format!(
        "{}\nreplacement",
        crate::evidence::review::POLICY
    )));
    assert!(!crate::session::review_prompt_is_bound(&format!(
        "{}{}not-a-revision",
        crate::evidence::review::POLICY,
        crate::session::SESSION_ROLE_REVISION_PREFIX
    )));
    let stamped = crate::session::with_session_role_revision("base guidance", 9);
    assert_eq!(crate::session::session_role_revision(&stamped), Some(9));
    assert_eq!(
        crate::session::strip_session_role_revision(&stamped),
        "base guidance"
    );
    assert_eq!(
        crate::session::strip_session_role_revision("base guidance"),
        "base guidance"
    );
}

#[test]
fn archived_session_cannot_acquire_an_identity() {
    let mut store = SessionStore::default();
    let session = session(&mut store);
    store.sessions.get_mut(&session.id).unwrap().status = SessionStatus::Archived;
    assert!(
        store
            .bind_intent(&session.id, AgentTrigger::ProjectAssistant)
            .is_err()
    );
}

#[test]
fn model_preference_is_part_of_the_immutable_admission_snapshot() {
    let mut store = SessionStore::default();
    let session = session(&mut store);
    store
        .bind_intent(&session.id, AgentTrigger::ProjectAssistant)
        .unwrap();
    let turn = turn(&mut store, &session);
    let captured = IntentPromptSnapshot {
        intent: AgentIntent::Discuss,
        configuration_revision: 11,
        prompt: "original guidance".into(),
        subagent_model_preference: Some(SubagentModelPreference::Cost),
    };
    store.bind_turn_intent(&turn.id, captured.clone()).unwrap();
    let mut changed = captured.clone();
    changed.subagent_model_preference = Some(SubagentModelPreference::Capability);
    assert!(store.bind_turn_intent(&turn.id, changed).is_err());
    assert_eq!(
        store.turn(&turn.id).unwrap().intent_snapshot,
        Some(captured)
    );
    let legacy =
        serde_json::json!({"intent":"discuss","configurationRevision":11,"prompt":"original"});
    assert!(serde_json::from_value::<IntentPromptSnapshot>(legacy.clone()).is_err());
    let mut upgraded = legacy;
    upgraded["subagentModelPreference"] = serde_json::Value::Null;
    assert_eq!(
        serde_json::from_value::<IntentPromptSnapshot>(upgraded)
            .unwrap()
            .subagent_model_preference,
        None
    );
}
