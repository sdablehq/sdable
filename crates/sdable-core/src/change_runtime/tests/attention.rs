#![cfg(test)]
use super::*;
use crate::session::{InteractionKind, InteractionResult, TurnId};
fn fixture() -> (
    AuthorityStore,
    ChangeRecord,
    SessionStore,
    crate::session::SessionId,
) {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "questions");
    let mut sessions = SessionStore::default();
    let source = sessions
        .open_change_session(
            &running.project_id,
            running.id.clone(),
            vec![],
            Stage::Running,
            running.attempt_id.clone(),
            "agent".into(),
            "source".into(),
        )
        .unwrap();
    (authority, running, sessions, source.id)
}
fn question(sessions: &mut SessionStore, source: &crate::session::SessionId, id: &str) {
    sessions
        .submit_interaction(
            id,
            source,
            None,
            InteractionKind::Form,
            serde_json::json!({}),
            true,
        )
        .unwrap();
}
fn runtime(
    change: ChangeRecord,
    authority: &AuthorityStore,
    sessions: &SessionStore,
    actions: &ActionStore,
) -> ChangeRuntime {
    ChangeRuntime::build(
        change,
        authority,
        sessions,
        actions,
        &EvidenceStore::default(),
        &CandidateStore::default(),
        &CandidateGateStore::default(),
    )
}
fn ids(runtime: &ChangeRuntime) -> Vec<String> {
    match &runtime.state {
        ChangeRuntimeState::Running {
            attention: Some(attention),
            ..
        } => attention.interaction_ids.clone(),
        _ => vec![],
    }
}
#[test]
fn multiple_interactions_survive_store_reload_and_runtime_projection() {
    let (authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "a");
    question(&mut sessions, &source, "b");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    sessions.persist(&path).unwrap();
    let reloaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        ids(&runtime(
            running,
            &authority,
            &reloaded,
            &ActionStore::default()
        )),
        vec!["a", "b"]
    );
}
#[test]
fn source_session_survives_without_the_optional_origin_turn() {
    let (authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    assert_eq!(
        sessions.interactions_for_change(&running.id)[0].source_session_id,
        Some(source)
    );
    assert_eq!(
        ids(&runtime(
            running,
            &authority,
            &sessions,
            &ActionStore::default()
        )),
        vec!["question"]
    );
}
#[test]
fn stop_and_reload_preserve_questions_without_a_run_permit() {
    let (mut authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    let stopped = authority
        .stop_change(
            &running.project_id,
            &running.id,
            CommandId::from("stop".to_owned()),
            running.revision,
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    sessions.persist(&path).unwrap();
    let reloaded = SessionStore::load(&path).unwrap();
    assert_eq!(
        stopped.execution_state,
        crate::authority::ExecutionState::Idle
    );
    assert_eq!(
        ids(&runtime(
            stopped,
            &authority,
            &reloaded,
            &ActionStore::default()
        )),
        vec!["question"]
    );
}
#[test]
fn active_turn_and_questions_coexist_without_becoming_ready_gates() {
    let (authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    sessions
        .begin_turn(
            TurnId::from("active".to_owned()),
            &source,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    sessions
        .admit_human_anchor(
            &source,
            &TurnId::from("active".to_owned()),
            "human",
            crate::session::SessionAnchorKind::UserMessage,
            crate::session::SessionMessageSource::Composer,
            "Continue",
        )
        .unwrap();
    let view = runtime(running, &authority, &sessions, &ActionStore::default());
    assert!(matches!(
        view.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Executing,
            attention: Some(_),
            ..
        }
    ));
    assert_eq!(view.capabilities.request_ready, CapabilityDecision::Allowed);
    assert_eq!(
        view.capabilities.report_blocker,
        CapabilityDecision::Allowed
    );
}
#[test]
fn later_action_or_attempt_does_not_replace_a_sessions_unanswered_request() {
    let (authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    let mut actions = ActionStore::default();
    actions
        .put(implementation("later-action", &running))
        .unwrap();
    assert_eq!(
        ids(&runtime(running.clone(), &authority, &sessions, &actions)),
        vec!["question"]
    );
    sessions
        .process_interaction("question", 0, InteractionResult::Ignored)
        .unwrap();
    assert!(ids(&runtime(running, &authority, &sessions, &actions)).is_empty());
    assert_eq!(
        sessions.interaction("question").unwrap().result,
        Some(InteractionResult::Ignored)
    );
}
#[test]
fn inconsistent_runtime_preserves_questions_and_real_integrity_gate() {
    let (authority, mut running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    running.attempt_id = None;
    let view = runtime(running, &authority, &sessions, &ActionStore::default());
    assert_eq!(ids(&view), vec!["question"]);
    assert!(matches!(
        view.state,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Inconsistent,
            ..
        }
    ));
    assert!(matches!(
        view.capabilities.request_ready,
        CapabilityDecision::Blocked { .. }
    ));
}
#[test]
fn repeated_attention_projection_is_read_only() {
    let (authority, running, mut sessions, source) = fixture();
    question(&mut sessions, &source, "question");
    let before = serde_json::to_value(&sessions).unwrap();
    for _ in 0..2 {
        assert_eq!(
            ids(&runtime(
                running.clone(),
                &authority,
                &sessions,
                &ActionStore::default()
            )),
            vec!["question"]
        );
    }
    assert_eq!(serde_json::to_value(&sessions).unwrap(), before);
}
