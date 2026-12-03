#![cfg(test)]
use super::*;

fn project() -> ProjectId {
    ProjectId::from("project:session".to_string())
}

pub(super) fn open_project_session_with_turn(
    store: &mut SessionStore,
    project: &ProjectId,
    turn: &str,
) -> AgentSession {
    let session = store
        .open_global_session(
            project,
            SessionSpace::Changes,
            "codex".into(),
            turn.into(),
        )
        .unwrap();
    let turn_id = TurnId::from(turn.to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            format!("event:{turn}"),
            1,
        )
        .unwrap();
    store
        .admit_human_anchor(
            &session.id,
            &turn_id,
            &format!("human:{turn}"),
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "prepare",
        )
        .unwrap();
    store.session(&session.id).unwrap()
}

#[test]
fn opening_session_is_disconnected_until_an_adapter_reports_connected() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "unconfigured".to_string(),
            "open".to_string(),
        )
        .expect("open");
    assert_eq!(session.status, SessionStatus::Disconnected);
    assert_eq!(session.revision, 0);
    assert!(session.last_error.is_none());
    let connected = store
        .record_connection(
            &session.id,
            "connect".to_string(),
            0,
            SessionStatus::Connected,
            None,
        )
        .expect("connect");
    assert_eq!(connected.status, SessionStatus::Connected);
    assert_eq!(connected.revision, 1);
}

#[test]
fn known_failed_turn_preserves_session_connection_and_human_message() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-known-failure".to_string(),
        )
        .expect("open");
    store.seed_test_anchor(
        &session.id,
        "first-human-message",
        SessionAnchorKind::UserMessage,
        Some(SessionMessageSource::Composer),
    );
    let turn_id = TurnId::from("turn:known-failure".to_string());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".to_string(),
            None,
            None,
            None,
            "known-failure-input".to_string(),
            "assistant-known-failure".to_string(),
            1,
        )
        .expect("admit turn");
    store.mark_turn_running(&turn_id).expect("run turn");
    let revision = store
        .session(&session.id)
        .expect("human message session")
        .revision;
    store
        .record_connection(
            &session.id,
            "provider-dispatched".to_string(),
            revision,
            SessionStatus::Connected,
            None,
        )
        .expect("observe provider connection");
    store.mark_turn_dispatched(&turn_id).expect("dispatch turn");
    let failed = store
        .finish_turn(
            &turn_id,
            AgentTurnStatus::Failed,
            None,
            Some("provider rejected turn".to_string()),
            2,
        )
        .expect("settle known failure");

    assert_eq!(failed.outcome, Some(AgentTurnOutcome::Failed));
    assert_eq!(failed.error.as_deref(), Some("provider rejected turn"));
    assert_eq!(store.anchors_for_session(&session.id).len(), 1);
    let observed = store.session(&session.id).expect("established session");
    assert_eq!(observed.status, SessionStatus::Connected);
    assert!(observed.last_error.is_none());
}

#[test]
fn turn_identity_is_durable_and_reconciles_after_host_restart() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "codex".to_string(),
            "open-turn".to_string(),
        )
        .expect("open");
    let turn_id = TurnId::from("turn:one".to_string());
    let turn = store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "gpt-example".to_string(),
            Some("high".to_string()),
            Some("fast".to_string()),
            Some("requestApproval".to_string()),
            "fingerprint-one".to_string(),
            "assistant-event".to_string(),
            10,
        )
        .expect("begin turn");
    assert_eq!(turn.status, AgentTurnStatus::Starting);
    assert_eq!(turn.model.as_deref(), Some("gpt-example"));
    assert_eq!(turn.reasoning_effort.as_deref(), Some("high"));
    assert_eq!(turn.service_tier.as_deref(), Some("fast"));
    assert_eq!(
        store
            .turn_for_submission(&turn_id, &session.id, "fingerprint-one")
            .expect("matching submission")
            .expect("existing turn")
            .id,
        turn_id
    );
    assert!(matches!(
        store.turn_for_submission(&turn_id, &session.id, "different-fingerprint"),
        Err(SessionError::TurnInputMismatch(_))
    ));
    assert!(matches!(
        store.begin_turn(
            turn_id.clone(),
            &session.id,
            "gpt-example".to_string(),
            Some("high".to_string()),
            Some("fast".to_string()),
            Some("requestApproval".to_string()),
            "fingerprint-one".to_string(),
            "assistant-event".to_string(),
            10,
        ),
        Err(SessionError::TurnAlreadyExists(_))
    ));
    assert!(matches!(
        store.begin_turn(
            TurnId::from("turn:two".to_string()),
            &session.id,
            "gpt-next".to_string(),
            None,
            None,
            None,
            "fingerprint-two".to_string(),
            "another-event".to_string(),
            11,
        ),
        Err(SessionError::ActiveTurnExists(_))
    ));
    store.mark_turn_running(&turn_id).expect("running");
    store.mark_turn_dispatched(&turn_id).expect("dispatched");
    assert_eq!(store.reconcile_interrupted_turns(20), 1);
    let reconciled = store
        .turns_for_session(&session.id)
        .pop()
        .expect("stored turn");
    assert_eq!(reconciled.status, AgentTurnStatus::Interrupted);
    assert_eq!(reconciled.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(reconciled.finished_at_ms, Some(20));
}

#[test]
fn eventless_scaffolding_is_not_an_established_session() {
    let mut store = SessionStore::default();
    let change_id = ChangeId::from("change:execution-gate".to_string());
    let scaffold = store
        .open_change_session(
            &project(),
            change_id.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-execution-scaffold".to_string(),
        )
        .expect("open scaffold");
    store
        .record_connection(
            &scaffold.id,
            "connect-execution-scaffold".to_string(),
            scaffold.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connect scaffold");

    assert!(
        store
            .established_sessions_for_project(&project())
            .is_empty()
    );

    store.seed_test_anchor(
        &scaffold.id,
        "execution-user-message",
        SessionAnchorKind::UserMessage,
        None,
    );

    assert_eq!(store.established_sessions_for_project(&project()).len(), 1);
}

#[test]
fn a_human_run_command_establishes_session_without_fabricating_a_chat_message() {
    let mut store = SessionStore::default();
    let change_id = ChangeId::from("change:human-run".to_string());
    let session = store
        .open_change_session(
            &project(),
            change_id.clone(),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-human-run".to_string(),
        )
        .expect("open Session");
    let session = store
        .record_connection(
            &session.id,
            "connect-human-run".to_string(),
            session.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connect Session");
    let turn_id = TurnId::from("turn:human-run".to_string());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "human-run-input".into(),
            "assistant-human-run".into(),
            1,
        )
        .expect("admit command");
    store
        .admit_human_anchor(
            &session.id,
            &turn_id,
            "human-run-command",
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "Run Change Example",
        )
        .expect("record Human Run intent");

    assert_eq!(store.established_sessions_for_project(&project()).len(), 1);
    assert_eq!(
        store.session(&session.id).and_then(|session| session.title),
        Some("Run Change Example".to_string())
    );
    assert!(
        store
            .anchors_for_session(&session.id)
            .iter()
            .all(|event| event.kind != SessionAnchorKind::UserMessage)
    );
}

#[test]
fn deleting_a_change_removes_even_archived_sessions_and_replay_history() {
    let mut store = SessionStore::default();
    let change_id = ChangeId::from("change:delete-sessions".to_string());
    let session = store
        .open_change_session(
            &project(),
            change_id.clone(),
            Vec::new(),
            Stage::Draft,
            None,
            "codex".to_string(),
            "open-delete-session".to_string(),
        )
        .expect("open");
    store
        .archive_session(
            &session.id,
            "archive-delete-session".to_string(),
            session.revision,
        )
        .expect("archive");

    let deleted = store.delete_for_change(&project(), &change_id);

    assert_eq!(deleted, vec![session.id.clone()]);
    assert!(store.session(&session.id).is_none());
    assert!(store.anchors_for_session(&session.id).is_empty());
    assert!(store.command_payloads.is_empty());
    assert!(store.command_outcomes.is_empty());
}

#[test]
fn behavior_session_uses_a_collection_scope_with_an_optional_immutable_subject() {
    let mut store = SessionStore::default();
    let collection = store
        .open_global_session(
            &project(),
            SessionSpace::Principles,
            "codex".into(),
            "open-principles".into(),
        )
        .expect("open collection");
    assert_eq!(collection.session_space, Some(SessionSpace::Principles));
    assert_eq!(collection.subject, None);

    let subject = SessionSubject::Principle {
        key: "principle:1".into(),
    };
    let bound = store
        .open_subject_session(
            &project(),
            SessionSpace::Principles,
            subject.clone(),
            "codex".into(),
            "open-one-principle".into(),
        )
        .expect("open subject");
    assert_eq!(bound.subject, Some(subject));

    assert!(matches!(
        store.open_subject_session(
            &project(),
            SessionSpace::Specs,
            SessionSubject::Principle {
                key: "principle:1".into(),
            },
            "codex".into(),
            "invalid-cross-space".into(),
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
}

#[test]
fn model_reasoning_and_speed_selection_are_recorded_atomically_and_idempotently() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "codex".to_string(),
            "open-selection".to_string(),
        )
        .expect("open");
    let selected = store
        .record_model_selection(
            &session.id,
            "select-model-and-effort".to_string(),
            session.revision,
            "gpt-example".to_string(),
            Some("high".to_string()),
            Some("fast".to_string()),
        )
        .expect("selection");
    assert_eq!(selected.model.as_deref(), Some("gpt-example"));
    assert_eq!(selected.reasoning_effort.as_deref(), Some("high"));
    assert_eq!(selected.service_tier.as_deref(), Some("fast"));
    assert_eq!(selected.revision, 1);
    let replay = store
        .record_model_selection(
            &session.id,
            "select-model-and-effort".to_string(),
            session.revision,
            "gpt-example".to_string(),
            Some("high".to_string()),
            Some("fast".to_string()),
        )
        .expect("idempotent replay");
    assert_eq!(replay, selected);
}

#[test]
fn creation_stage_is_captured_and_survives_later_session_updates() {
    let mut store = SessionStore::default();
    assert!(matches!(
        store.open_scoped_session(
            &project(),
            SessionSpace::Changes,
            Some(SessionSubject::Change {
                change_id: ChangeId::from("change:missing-stage".to_string())
            }),
            Vec::new(),
            None,
            None,
            "codex".to_string(),
            "open-without-stage".to_string(),
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
    let session = store
        .open_change_session(
            &project(),
            ChangeId::from("change:stage-origin".to_string()),
            Vec::new(),
            Stage::Running,
            None,
            "codex".to_string(),
            "open-at-running".to_string(),
        )
        .expect("open");
    assert_eq!(session.created_stage, Some(Stage::Running));

    let connected = store
        .record_connection(
            &session.id,
            "connect-at-running".to_string(),
            session.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connect");
    assert_eq!(connected.created_stage, Some(Stage::Running));
}

#[test]
fn delete_removes_session_and_transcript_and_is_command_idempotent() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-delete".to_string(),
        )
        .expect("open");
    store.seed_test_anchor(
        &session.id,
        "delete-event",
        SessionAnchorKind::HistoricalOccurrence,
        None,
    );
    store
        .delete_session(&session.id, "delete".to_string(), session.revision)
        .expect("delete");
    assert!(store.session(&session.id).is_none());
    assert!(store.anchors_for_session(&session.id).is_empty());
    store
        .delete_session(&session.id, "delete".to_string(), session.revision)
        .expect("idempotent retry");
}

#[test]
fn adapter_can_report_connecting_before_connected() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-connecting".to_string(),
        )
        .expect("open");
    let connecting = store
        .record_connection(
            &session.id,
            "connecting".to_string(),
            session.revision,
            SessionStatus::Connecting,
            None,
        )
        .expect("connecting");
    assert_eq!(connecting.status, SessionStatus::Connecting);
    let connected = store
        .record_connection(
            &session.id,
            "connected".to_string(),
            connecting.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connected");
    assert_eq!(connected.status, SessionStatus::Connected);
    assert_eq!(connected.revision, 2);
}

#[test]
fn a_new_open_command_creates_a_new_session_without_resetting_the_old_one() {
    let mut store = SessionStore::default();
    let first = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-1".to_string(),
        )
        .expect("open first");
    let connected = store
        .record_connection(
            &first.id,
            "connect-1".to_string(),
            0,
            SessionStatus::Connected,
            None,
        )
        .expect("connect first");
    let second = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-2".to_string(),
        )
        .expect("open second");
    assert_ne!(first.id, second.id);
    assert_eq!(second.status, SessionStatus::Disconnected);
    assert_eq!(
        store
            .sessions_for_project(&project())
            .into_iter()
            .find(|session| session.id == first.id)
            .expect("first session")
            .status,
        connected.status
    );
}

#[test]
fn loading_store_preserves_conversation_but_not_process_local_transport() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open".to_string(),
        )
        .expect("open");
    store
        .record_connection(
            &session.id,
            "connect".to_string(),
            0,
            SessionStatus::Connected,
            None,
        )
        .expect("connect");
    store.persist(&path).expect("persist");
    let loaded = SessionStore::load(&path).expect("load");
    let restored = loaded
        .sessions_for_project(&project())
        .pop()
        .expect("session");
    assert_eq!(restored.id, session.id);
    assert_eq!(restored.status, SessionStatus::Disconnected);
    assert_eq!(restored.revision, 1);
    assert!(restored.last_error.is_none());
}

#[test]
fn loading_store_does_not_invent_transport_failure() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-disconnected".to_string(),
        )
        .expect("open");
    store.persist(&path).expect("persist");

    let loaded = SessionStore::load(&path).expect("load");
    let restored = loaded.session(&session.id).expect("session");

    assert_eq!(restored.status, SessionStatus::Disconnected);
    assert!(restored.last_error.is_none());
}

#[test]
fn loading_store_clears_legacy_unobserved_connection_error() {
    let folder = tempfile::tempdir().expect("temp folder");
    let path = folder.path().join("sessions.sqlite3");
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-legacy-placeholder".to_string(),
        )
        .expect("open");
    store
        .record_connection(
            &session.id,
            "legacy-placeholder".to_string(),
            session.revision,
            SessionStatus::Disconnected,
            Some("agent adapter is not connected".to_string()),
        )
        .expect("seed old placeholder");
    let failed = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-observed-failure".to_string(),
        )
        .expect("open failed session");
    store
        .record_connection(
            &failed.id,
            "observed-failure".to_string(),
            failed.revision,
            SessionStatus::Disconnected,
            Some("protocol initialization failed".to_string()),
        )
        .expect("record observed failure");
    store.persist(&path).expect("persist");

    let loaded = SessionStore::load(&path).expect("load");
    let restored = loaded.session(&session.id).expect("session");
    assert_eq!(restored.status, SessionStatus::Disconnected);
    assert!(restored.last_error.is_none());
    assert_eq!(
        loaded
            .session(&failed.id)
            .expect("failed session")
            .last_error,
        Some("protocol initialization failed".to_string())
    );
}

#[test]
fn first_user_message_becomes_the_persistent_session_title() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-title".to_string(),
        )
        .expect("open");
    let turn_id = TurnId::from("turn:title".to_string());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "title-input".into(),
            "assistant-title".into(),
            1,
        )
        .expect("admit");
    store
        .admit_human_anchor(
            &session.id,
            &turn_id,
            "user-title",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "  Make   session titles stable across restart  ",
        )
        .expect("anchor and derive title");
    assert_eq!(
        store.session(&session.id).and_then(|session| session.title),
        Some("Make session titles stable across restart".to_string())
    );
}

#[test]
fn archive_is_cas_checked_and_idempotent() {
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &project(),
            ChangeId::from("change-1".to_string()),
            Vec::new(),
            Stage::Draft,
            None,
            "adapter".to_string(),
            "open".to_string(),
        )
        .expect("open");
    let archived = store
        .archive_session(&session.id, "archive".to_string(), 0)
        .expect("archive");
    assert_eq!(archived.status, SessionStatus::Archived);
    assert_eq!(archived.change_id().map(ChangeId::as_str), Some("change-1"));
    assert_eq!(archived.created_stage, Some(Stage::Draft));
    let retry = store
        .archive_session(&session.id, "archive".to_string(), 0)
        .expect("idempotent archive");
    assert_eq!(retry, archived);
    let new_retry = store
        .archive_session(&session.id, "archive-again".to_string(), 1)
        .expect("new archive is idempotent");
    assert_eq!(new_retry, archived);
    assert!(matches!(
        store.record_connection(
            &session.id,
            "reconnect".to_string(),
            1,
            SessionStatus::Connected,
            None,
        ),
        Err(SessionError::InvalidSessionTransition)
    ));
}

#[test]
fn archive_all_archives_live_sessions_but_preserves_disconnected_history() {
    let mut store = SessionStore::default();
    let connected = store
        .open_change_session(
            &project(),
            ChangeId::from("change-1".to_string()),
            Vec::new(),
            Stage::Running,
            None,
            "adapter".to_string(),
            "open-connected".to_string(),
        )
        .expect("open connected");
    store
        .record_connection(
            &connected.id,
            "connect".to_string(),
            connected.revision,
            SessionStatus::Connected,
            None,
        )
        .expect("connect");
    let connecting = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-connecting".to_string(),
        )
        .expect("open connecting");
    store
        .record_connection(
            &connecting.id,
            "connecting".to_string(),
            connecting.revision,
            SessionStatus::Connecting,
            None,
        )
        .expect("connecting");
    let disconnected = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "adapter".to_string(),
            "open-disconnected".to_string(),
        )
        .expect("open disconnected");

    let archived = store
        .archive_all(&project(), "archive-all".to_string())
        .expect("archive all");
    assert_eq!(archived.len(), 2);
    assert!(
        archived
            .iter()
            .all(|session| session.status == SessionStatus::Archived)
    );
    assert!(archived.iter().all(|session| session.revision == 2));
    let archived_session = archived
        .iter()
        .find(|session| session.id == connected.id)
        .expect("archived session");
    assert_eq!(
        archived_session.change_id().map(ChangeId::as_str),
        Some("change-1")
    );
    assert_eq!(archived_session.created_stage, Some(Stage::Running));
    assert_eq!(
        store
            .session(&disconnected.id)
            .expect("disconnected")
            .status,
        SessionStatus::Disconnected
    );
    assert_eq!(
        store
            .archive_all(&project(), "archive-all".to_string())
            .expect("retry"),
        archived
    );
}

#[test]
fn provider_binding_requires_both_identity_and_workspace() {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project(),
            SessionSpace::Changes,
            "codex".into(),
            "open-provider-binding".into(),
        )
        .unwrap();
    let mut bound = session.clone();
    bound.provider_session_id = Some("provider:session".into());
    bound.provider_workspace = Some("/project/source".into());
    assert_eq!(
        bound.provider_binding(),
        Some(("provider:session", "/project/source"))
    );

    let mut partial = bound.clone();
    partial.provider_session_id = None;
    assert_eq!(partial.provider_binding(), None);
    partial = bound.clone();
    partial.provider_workspace = Some("   ".into());
    assert_eq!(partial.provider_binding(), None);
}

#[path = "session_tests/transcript.rs"]
mod transcript;


#[path = "session_turn_correction_tests.rs"]
mod turn_correction;
