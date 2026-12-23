#![cfg(test)]
use crate::{ProjectId, project_storage::ProjectDatabase};
use rusqlite::Connection;

use super::*;
use crate::session::sqlite::SessionReadScope;

fn fixture() -> (SessionStore, ProjectId, SessionId, TurnId) {
    let mut store = SessionStore::default();
    let project = ProjectId::from("part-categories".to_owned());
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let turn = add_turn(&mut store, &session, "core-turn", "native-turn");
    (store, project, session, turn)
}
fn add_turn(store: &mut SessionStore, session: &SessionId, name: &str, native: &str) -> TurnId {
    let turn = TurnId::from(name.to_owned());
    store
        .begin_turn(
            turn.clone(),
            session,
            "model".into(),
            None,
            None,
            None,
            format!("input:{name}"),
            format!("event:{name}"),
            1,
        )
        .unwrap();
    store
        .record_provider_turns(
            &turn,
            "native-session",
            &[SessionProviderTurn {
                provider_turn_id: native.into(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }],
        )
        .unwrap();
    turn
}
fn category() -> SessionPartCategory {
    SessionPartCategory {
        provider_session_id: "native-session".into(),
        provider_turn_id: "native-turn".into(),
        provider_item_id: "item".into(),
        part_id: "acp-reasoning:item:summary".into(),
        part_kind: SessionMessagePartKind::Reasoning,
        activity_kind: SessionActivityKind::ReasoningSummary,
        ordinal: None,
    }
}

#[test]
fn category_observation_order_survives_sqlite_cold_read() {
    let (mut store, project, session, turn) = fixture();
    let mut summary = category();
    summary.ordinal = Some(0);
    let mut raw = summary.clone();
    raw.part_id = "acp-reasoning:item:raw".into();
    raw.activity_kind = SessionActivityKind::Thinking;
    raw.ordinal = Some(1);
    let observed = vec![summary, raw];
    store
        .record_part_categories(&turn, "native-session", &observed)
        .unwrap();
    assert_eq!(store.part_categories_for_session(&session), observed);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let loaded = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert_eq!(loaded.part_categories_for_session(&session), observed);
}

#[test]
fn late_observed_position_is_retained_and_conflicts_reject_the_batch() {
    let (mut store, project, session, turn) = fixture();
    let summary = category();
    store
        .record_part_categories(&turn, "native-session", &[summary.clone()])
        .unwrap();
    let mut raw = summary.clone();
    raw.part_id = "raw".into();
    raw.activity_kind = SessionActivityKind::Thinking;
    raw.ordinal = Some(0);
    let mut located_summary = summary.clone();
    located_summary.ordinal = Some(1);
    store
        .record_part_categories(
            &turn,
            "native-session",
            &[raw.clone(), located_summary.clone()],
        )
        .unwrap();
    store
        .record_part_categories(&turn, "native-session", &[summary])
        .unwrap();
    let before = store.part_categories_for_session(&session);
    let mut conflicting = located_summary.clone();
    conflicting.ordinal = Some(0);
    assert!(
        store
            .record_part_categories(&turn, "native-session", &[conflicting])
            .is_err()
    );
    assert_eq!(store.part_categories_for_session(&session), before);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .part_categories_for_session(&session),
        vec![raw, located_summary]
    );
}

#[test]
fn category_owner_roundtrips_through_project_scopes_delta_without_body() {
    let (mut store, project, session, turn) = fixture();
    let observed = category();
    let status = store.turn(&turn).unwrap().status;
    assert!(
        store
            .record_part_categories(&turn, "native-session", &[observed.clone()])
            .unwrap()
    );
    assert!(
        !store
            .record_part_categories(&turn, "native-session", &[observed.clone()])
            .unwrap()
    );
    assert_eq!(store.turn(&turn).unwrap().status, status);
    let peer = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "custom".into(),
            "peer".into(),
        )
        .unwrap()
        .id;
    let peer_turn = add_turn(&mut store, &peer, "peer-turn", "peer-native");
    let mut peer_category = observed.clone();
    peer_category.provider_turn_id = "peer-native".into();
    store
        .record_part_categories(&peer_turn, "native-session", &[peer_category.clone()])
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let scopes = [
        SessionReadScope::Project,
        SessionReadScope::Session(session.clone()),
        SessionReadScope::Family(session.clone()),
        SessionReadScope::Turn(turn.clone()),
        SessionReadScope::Interaction {
            session: session.clone(),
            interaction: "none".into(),
        },
        SessionReadScope::ReviewAdmission {
            command: "unknown".into(),
            requester: session.clone(),
            turn: turn.clone(),
        },
        SessionReadScope::InitialReviewDispatch {
            reviewer: session.clone(),
            requester: None,
            turn: None,
        },
        SessionReadScope::FirstMessageAdmission {
            command: "open".into(),
            source: None,
        },
    ];
    for scope in scopes {
        let loaded = SessionStore::read_project_scope(&path, &project, &scope).unwrap();
        assert_eq!(
            loaded.part_categories_for_session(&session),
            vec![observed.clone()],
            "scope {scope:?}"
        );
        if !matches!(scope, SessionReadScope::Project) {
            assert!(loaded.part_categories_for_session(&peer).is_empty());
        }
    }
    for scope in [
        SessionReadScope::Index,
        SessionReadScope::Admission {
            command: "unknown".into(),
            requester: Some(session.clone()),
        },
        SessionReadScope::Change(ChangeId::from("unrelated".to_owned())),
        SessionReadScope::ReadMarker {
            session: session.clone(),
            command: "read".into(),
        },
        SessionReadScope::NavigationPage(None),
    ] {
        assert!(
            SessionStore::read_project_scope(&path, &project, &scope)
                .unwrap()
                .part_categories
                .is_empty()
        );
    }
    let previous = SessionStore::read_project_scope(
        &path,
        &project,
        &SessionReadScope::Session(session.clone()),
    )
    .unwrap();
    let mut next = previous.clone();
    let mut raw = observed.clone();
    raw.part_id = "acp-reasoning:item:raw".into();
    raw.activity_kind = SessionActivityKind::Thinking;
    next.record_part_categories(&turn, "native-session", &[raw.clone()])
        .unwrap();
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    let loaded = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let actual = loaded.part_categories_for_session(&session);
    assert_eq!(actual.len(), 2);
    assert!(actual.contains(&observed) && actual.contains(&raw));
    assert_eq!(
        loaded.part_categories_for_session(&peer),
        vec![peer_category]
    );
    let db = ProjectDatabase::open(&path, &project).unwrap();
    let raw: String = db
        .query_row(
            "SELECT category_json FROM session_part_categories WHERE turn_id=?1 AND part_id=?2",
            [turn.as_str(), observed.part_id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(
        value.get("text").is_none()
            && value.get("arguments").is_none()
            && value.get("result").is_none()
    );
}

#[test]
fn invalid_identity_and_channel_conflicts_reject_whole_batch_without_partial_state() {
    let (mut store, _, session, turn) = fixture();
    let observed = category();
    store
        .record_part_categories(&turn, "native-session", &[observed.clone()])
        .unwrap();
    let original = store.part_categories_for_session(&session);
    let revision = store.turn(&turn).unwrap().revision;
    let mut new = observed.clone();
    new.part_id = "another".into();
    let mut conflict = observed.clone();
    conflict.activity_kind = SessionActivityKind::Thinking;
    assert!(
        store
            .record_part_categories(&turn, "native-session", &[new.clone(), conflict])
            .is_err()
    );
    for field in 0..6 {
        let mut invalid = new.clone();
        match field {
            0 => invalid.provider_session_id.clear(),
            1 => invalid.provider_turn_id = "another-native-turn".into(),
            2 => invalid.provider_item_id.clear(),
            3 => invalid.part_id.clear(),
            4 => invalid.part_kind = SessionMessagePartKind::Text,
            _ => invalid.provider_item_id = "conflicting-item".into(),
        }
        if field == 5 {
            invalid.part_id = observed.part_id.clone();
        }
        assert!(
            store
                .record_part_categories(&turn, "native-session", &[invalid])
                .is_err()
        );
    }
    assert!(
        store
            .record_part_categories(&turn, "wrong-session", &[new])
            .is_err()
    );
    assert_eq!(store.part_categories_for_session(&session), original);
    assert_eq!(store.turn(&turn).unwrap().revision, revision);
}

#[test]
fn category_sql_failure_rolls_back_turn_revision_and_can_retry_same_fact() {
    let (store, project, session, turn) = fixture();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let previous = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let mut next = previous.clone();
    let mut observed = category();
    observed.ordinal = Some(3);
    next.record_part_categories(&turn, "native-session", &[observed.clone()])
        .unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TEMP TRIGGER fail_category BEFORE INSERT ON session_part_categories BEGIN SELECT RAISE(ABORT, 'injected category write failure'); END;").unwrap();
    let tx = db.unchecked_transaction().unwrap();
    let error = next
        .persist_project_delta_in(&tx, &project, &previous)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("injected category write failure"),
        "{error}"
    );
    tx.rollback().unwrap();
    db.execute_batch("DROP TRIGGER fail_category;").unwrap();
    drop(db);
    let loaded = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert!(loaded.part_categories_for_session(&session).is_empty());
    assert_eq!(
        loaded.turn(&turn).unwrap().revision,
        previous.turn(&turn).unwrap().revision
    );
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .part_categories_for_session(&session),
        vec![observed]
    );
}

#[test]
fn explicit_tool_category_updates_and_session_deletion_use_existing_owners() {
    let (mut store, project, session, turn) = fixture();
    let mut tool = category();
    tool.part_id = "tool".into();
    tool.part_kind = SessionMessagePartKind::ToolCall;
    tool.activity_kind = SessionActivityKind::ApprovalReview;
    store
        .record_part_categories(&turn, "native-session", &[tool.clone()])
        .unwrap();
    tool.activity_kind = SessionActivityKind::ContextCompaction;
    store
        .record_part_categories(&turn, "native-session", &[tool.clone()])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let previous = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert_eq!(previous.part_categories_for_session(&session), vec![tool]);
    let mut next = previous.clone();
    next.finish_turn(&turn, AgentTurnStatus::Interrupted, None, None, 2)
        .unwrap();
    let revision = next.session(&session).unwrap().revision;
    next.delete_session(&session, "delete".into(), revision)
        .unwrap();
    assert!(next.part_categories.is_empty());
    next.persist_project_delta(&path, &project, &previous)
        .unwrap();
    let db = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM session_part_categories", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap(),
        0
    );
}

#[test]
fn change_cleanup_removes_owned_turn_facts_and_preserves_peer_on_retry() {
    let (mut store, project, peer, peer_turn) = fixture();
    let change = ChangeId::from("reviewed-change".to_owned());
    let reviewer = store
        .open_change_session(
            &project,
            change.clone(),
            vec![],
            Stage::Running,
            None,
            "codex".into(),
            "reviewer".into(),
        )
        .unwrap()
        .id;
    let review_turn = add_turn(
        &mut store,
        &reviewer,
        "ready-request:test:evidence-review:turn",
        "native-review",
    );
    for (turn, native, receipt) in [
        (&review_turn, "native-review", "review-action"),
        (&peer_turn, "native-turn", "peer-action"),
    ] {
        let mut observed = category();
        observed.provider_turn_id = native.into();
        store
            .record_part_categories(turn, "native-session", &[observed])
            .unwrap();
        store.bind_turn_receipt(turn, receipt.into()).unwrap();
        store
            .finish_turn(turn, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();

    for attempt in 0..2 {
        let previous = SessionStore::read_project_snapshot(&path, &project).unwrap();
        let mut next = previous.clone();
        let removed = next.delete_for_change(&project, &change);
        if attempt == 0 {
            assert_eq!(removed, [reviewer.clone()]);
        } else {
            assert!(removed.is_empty());
        }
        next.persist_project_delta(&path, &project, &previous)
            .unwrap();
        assert!(!next.pending_action_receipts.contains_key(&review_turn));
        let reopened = SessionStore::read_project_snapshot(&path, &project).unwrap();
        assert!(reopened.session(&reviewer).is_none());
        assert!(reopened.turn(&review_turn).is_none());
        assert_eq!(reopened.part_categories_for_session(&peer), [category()]);
        assert_eq!(reopened.pending_terminal_receipts().len(), 1);
        assert_eq!(
            reopened.turn_for_action_receipt("peer-action").unwrap().id,
            peer_turn
        );
    }
}
