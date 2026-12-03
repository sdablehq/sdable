#![cfg(test)]
use super::*;
use sdable_core::{
    action::{ActionExecution, ActionExecutionId, ActionStatus},
    authority::{CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
    change_history::HistoryQuery,
    session::{AgentTurnStatus, SessionId, SessionStore, TurnId, TurnLifecycleCommand},
};

#[test]
fn owned_turn_receipt_settles_durably_while_project_is_closing() {
    use std::sync::{Arc, mpsc};
    for phase in ["Quiescing", "Closing"] {
        let dir = tempfile::tempdir().unwrap();
        let project = ProjectId::from(format!("receipt-{phase}"));
        let path = dir.path().join("project.sqlite3");
        let change = create_project_with_change(&path, &project, "Receipt");
        let mut initial = SessionStore::default();
        let session = initial
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        initial
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
        let changes = ChangeController::new(BehaviorController::new(
            crate::config_store::principle_fixture(&dir.path().join("principles.json")),
            dir.path().join("principles.json"),
            None,
        ));
        let images = dir.path().join("images");
        std::fs::create_dir(&images).unwrap();
        changes
            .register_with_lifecycle(
                project.clone(),
                AuthorityRepository::open_project(&path, &project).unwrap(),
                images,
                lifecycle.clone(),
            )
            .unwrap();
        let sessions = Arc::new(agent_runtime::SessionController::new());
        sessions
            .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
            .unwrap();
        let turn = TurnId::from(format!("turn-{phase}"));
        let action_id = ActionExecutionId::from(format!("action-{phase}"));
        let action: ActionExecution = serde_json::from_value(serde_json::json!({
            "id":action_id.as_str(), "projectId":project.as_str(), "changeId":change.id.as_str(),
            "sessionId":session.id.as_str(), "domain":"session", "actor":{"kind":"human"},
            "kind":"agentTurn", "title":"Agent Turn", "presentation":"inline", "status":"active",
            "startedAtMs":1, "updatedAtMs":1, "deadlineAtMs":100, "revision":0,
            "resultSourceTurnId":null, "steps":[{"key":"dispatching","status":"active"},{"key":"generating","status":"pending"}]
        })).unwrap();
        changes
            .fixture_update_actions(
                &project,
                &ActionReadScope::Session(session.id.clone()),
                |actions| {
                    actions
                        .put(action)
                        .map_err(sdable_core::error::ErrorInput::source)?;
                    Ok(())
                },
            )
            .unwrap();
        let (cancel, _) = mpsc::channel();
        let mut owner = sessions
            .register_turn(
                format!("key-{phase}"),
                project.clone(),
                session.id.clone(),
                "model".into(),
                None,
                None,
                None,
                turn.clone(),
                "input".into(),
                "assistant".into(),
                cancel,
            )
            .unwrap();
        owner
            .bind_turn_receipt(action_id.as_str().to_owned())
            .unwrap();
        lifecycle.set(phase);
        assert!(sessions.lock_family(&session.id).is_err());
        assert!(
            changes
                .authority
                .write_owned(&project, |_| Ok::<(), ErrorInput>(()))
                .is_err()
        );
        {
            sessions
                .with_scope_continuation_owned(
                    &project,
                    &sdable_core::session::SessionReadScope::Turn(turn.clone()),
                    owner.continuation(),
                    |store| {
                        let mut next = store.clone();
                        next.apply_turn_command_for_test(TurnLifecycleCommand::Completed {
                            turn_id: turn.clone(),
                            provider_turn_id: None,
                            finished_at_ms: 2,
                            anchor: None,
                        })
                        .unwrap();
                        store.persist(next)
                    },
                )
                .unwrap();
        }
        owner.mark_terminal_persisted_for_test();
        let fault = rusqlite::Connection::open(&path).unwrap();
        fault.execute_batch("CREATE TRIGGER fail_owned_receipt BEFORE UPDATE ON work_actions BEGIN SELECT RAISE(ABORT,'owned receipt failure'); END;").unwrap();
        assert!(
            changes
                .settle_owned_turn_receipt(&owner, action_id.as_str())
                .is_err()
        );
        fault
            .execute_batch("DROP TRIGGER fail_owned_receipt;")
            .unwrap();
        assert_eq!(
            SessionStore::read_project_snapshot(&path, &project)
                .unwrap()
                .pending_terminal_receipts()
                .len(),
            1
        );
        let before = AuthorityRepository::open_project(&path, &project).unwrap();
        assert_eq!(
            before
                .action_receipts(&project, &action_id)
                .unwrap()
                .execution(&action_id)
                .unwrap()
                .status,
            ActionStatus::Active
        );
        assert_eq!(
            before
                .change_history(&project, &change.id, &HistoryQuery::default())
                .unwrap()
                .items
                .iter()
                .filter(|item| item.kind == "actionSettled")
                .count(),
            0
        );
        drop(before);
        let changed = changes
            .settle_owned_turn_receipt(&owner, action_id.as_str())
            .unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].status, ActionStatus::Completed);
        assert!(
            changes
                .settle_owned_turn_receipt(&owner, action_id.as_str())
                .unwrap()
                .is_empty()
        );
        drop(owner);
        let stored = SessionStore::read_project_snapshot(&path, &project).unwrap();
        assert!(stored.pending_terminal_receipts().is_empty());
        let authority = AuthorityRepository::open_project(&path, &project).unwrap();
        let work = authority
            .read_fixture_domains(
                &project,
                &sdable_core::work_storage::FixtureSelection::Action(action_id.clone()),
            )
            .unwrap();
        assert_eq!(
            work.actions.execution(&action_id).unwrap().status,
            ActionStatus::Completed
        );
        assert_eq!(
            authority
                .change_history(&project, &change.id, &HistoryQuery::default())
                .unwrap()
                .items
                .iter()
                .filter(|item| item.kind == "actionSettled")
                .count(),
            1
        );
    }
}

fn create_project_with_change(
    path: &std::path::Path,
    project: &ProjectId,
    title: &str,
) -> sdable_core::authority::ChangeRecord {
    sdable_core::project_storage::ProjectDatabase::create(path, project).unwrap();
    let mut repository = AuthorityRepository::open_project(path, project).unwrap();
    repository
        .create_change(
            project,
            CommandId::from(format!("create-{title}")),
            CreateChangeInput {
                title: title.into(),
                ..Default::default()
            },
        )
        .unwrap()
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn terminal_receipt_settlement_is_atomic_and_replays_without_a_second_event() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    let authority_path = dir.path().join("project.sqlite3");
    let change = create_project_with_change(&authority_path, &project, "Receipt");
    let images = dir.path().join("images");
    std::fs::create_dir(&images).unwrap();
    let changes = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&dir.path().join("principles.json")),
        dir.path().join("principles.json"),
        None,
    ));
    changes
        .register(
            project.clone(),
            AuthorityRepository::open_project(&authority_path, &project).unwrap(),
            images.clone(),
        )
        .unwrap();

    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn_id = TurnId::from("turn-1".to_string());
    let action_id = ActionExecutionId::from("outer-action".to_string());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:one".into(),
            1,
        )
        .unwrap();
    store
        .bind_turn_receipt(&turn_id, action_id.as_str().to_string())
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let session_path = authority_path.clone();
    store
        .persist_project_delta(&session_path, &project, &SessionStore::default())
        .unwrap();
    let sessions = agent_runtime::SessionController::new();
    sessions.register(&project, session_path.clone()).unwrap();
    let action: ActionExecution = serde_json::from_value(serde_json::json!({
        "id": action_id.as_str(), "projectId": project.as_str(), "changeId": change.id.as_str(),
        "sessionId": session.id.as_str(), "domain": "session", "actor": {"kind":"human"},
        "kind": "agentTurn", "title": "Agent Turn", "presentation": "inline", "status": "active",
        "startedAtMs": 1, "updatedAtMs": 1, "deadlineAtMs": 100, "revision": 0,
        "resultSourceTurnId": null,
        "steps": [{"key":"dispatching","status":"active"},{"key":"generating","status":"pending"}]
    }))
    .unwrap();
    changes
        .fixture_update_actions(
            &project,
            &ActionReadScope::Session(session.id.clone()),
            |actions| {
                actions
                    .put(action)
                    .map_err(sdable_core::error::ErrorInput::source)?;
                Ok(())
            },
        )
        .unwrap();

    let session_snapshot = sessions.lock_family(&session.id).unwrap();
    let turn = session_snapshot.turn(&turn_id).unwrap();
    let mut foreign_turn = turn.clone();
    foreign_turn.session_id = SessionId::from("foreign-session".to_string());
    assert!(
        changes
            .authority
            .write_owned(&project, |authority| {
                authority
                    .settle_turn_receipt(
                        &project,
                        &session_snapshot,
                        &foreign_turn,
                        action_id.as_str(),
                    )
                    .map_err(ErrorInput::from)
            })
            .is_err()
    );
    assert_eq!(
        SessionStore::load_project(&session_path, &project)
            .unwrap()
            .pending_terminal_receipts()
            .len(),
        1
    );

    let authority_fault = rusqlite::Connection::open(&authority_path).unwrap();
    authority_fault.execute_batch("CREATE TRIGGER fail_action BEFORE UPDATE ON work_actions BEGIN SELECT RAISE(ABORT,'action receipt failure'); END;").unwrap();
    let action_error = changes
        .authority
        .write_owned(&project, |authority| {
            authority
                .settle_turn_receipt(&project, &session_snapshot, &turn, action_id.as_str())
                .map_err(ErrorInput::from)
        })
        .unwrap_err();
    assert!(
        action_error
            .as_error()
            .to_string()
            .contains("action receipt failure"),
        "{action_error}",
        action_error = action_error.as_error()
    );
    authority_fault
        .execute_batch("DROP TRIGGER fail_action")
        .unwrap();
    assert_eq!(
        changes
            .action_snapshot(&project, &ActionReadScope::Session(session.id.clone()))
            .unwrap()
            .execution(&action_id)
            .unwrap()
            .status,
        ActionStatus::Active
    );
    assert_eq!(
        SessionStore::load_project(&session_path, &project)
            .unwrap()
            .pending_terminal_receipts()
            .len(),
        1
    );

    let session_fault = rusqlite::Connection::open(&session_path).unwrap();
    session_fault.execute_batch("CREATE TRIGGER fail_session_ack BEFORE DELETE ON pending_action_receipts BEGIN SELECT RAISE(ABORT,'session ack failure'); END;").unwrap();
    let ack_error = changes
        .authority
        .write_owned(&project, |authority| {
            authority
                .settle_turn_receipt(&project, &session_snapshot, &turn, action_id.as_str())
                .map_err(ErrorInput::from)
        })
        .unwrap_err();
    assert!(
        ack_error
            .as_error()
            .to_string()
            .contains("session ack failure"),
        "{ack_error}",
        ack_error = ack_error.as_error()
    );
    session_fault
        .execute_batch("DROP TRIGGER fail_session_ack")
        .unwrap();
    let committed = changes
        .action_snapshot(&project, &ActionReadScope::Session(session.id.clone()))
        .unwrap()
        .execution(&action_id)
        .unwrap()
        .clone();
    assert_eq!(committed.status, ActionStatus::Active);
    assert_eq!(
        SessionStore::load_project(&session_path, &project)
            .unwrap()
            .pending_terminal_receipts()
            .len(),
        1
    );
    let settled_count = |changes: &ChangeController| {
        changes
            .authority
            .read_owned(&project, |repository| {
                repository
                    .change_history(&project, &change.id, &HistoryQuery::default())
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .items
            .into_iter()
            .filter(|item| item.kind == "actionSettled")
            .count()
    };
    assert_eq!(settled_count(&changes), 0);
    drop(session_snapshot);
    drop(session_fault);
    drop(authority_fault);
    drop(changes);
    drop(sessions);

    let changes = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&dir.path().join("principles.json")),
        dir.path().join("principles.json"),
        None,
    ));
    changes
        .register(
            project.clone(),
            AuthorityRepository::open_project(&authority_path, &project).unwrap(),
            images,
        )
        .unwrap();
    let sessions = agent_runtime::SessionController::new();
    sessions.register(&project, session_path.clone()).unwrap();
    changes
        .settle_turn_receipt(&sessions, &project, &turn_id, action_id.as_str())
        .unwrap();
    let committed = changes
        .action_snapshot(&project, &ActionReadScope::Session(session.id.clone()))
        .unwrap()
        .execution(&action_id)
        .unwrap()
        .clone();
    assert_eq!(
        changes
            .action_snapshot(&project, &ActionReadScope::Session(session.id))
            .unwrap()
            .execution(&action_id),
        Some(&committed)
    );
    assert_eq!(settled_count(&changes), 1);
    assert!(
        SessionStore::load_project(&session_path, &project)
            .unwrap()
            .pending_terminal_receipts()
            .is_empty()
    );
    changes
        .settle_turn_receipt(&sessions, &project, &turn_id, action_id.as_str())
        .unwrap();
    assert_eq!(settled_count(&changes), 1);
    drop(changes);
    drop(sessions);
    let reopened = AuthorityRepository::open_project(&authority_path, &project).unwrap();
    assert_eq!(
        reopened
            .action_receipts(&project, &action_id)
            .unwrap()
            .execution(&action_id),
        Some(&committed)
    );
    assert_eq!(
        reopened
            .change_history(&project, &change.id, &HistoryQuery::default())
            .unwrap()
            .items
            .into_iter()
            .filter(|item| item.kind == "actionSettled")
            .count(),
        1
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn postcommit_journal_notification_failure_keeps_successful_action_and_event_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_string());
    let authority_path = dir.path().join("project.sqlite3");
    let change = create_project_with_change(&authority_path, &project, "Notify");
    let images = dir.path().join("images");
    std::fs::create_dir(&images).unwrap();
    let changes = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&dir.path().join("principles.json")),
        dir.path().join("principles.json"),
        None,
    ));
    changes
        .register(
            project.clone(),
            AuthorityRepository::open_project(&authority_path, &project).unwrap(),
            images,
        )
        .unwrap();
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let turn_id = TurnId::from("turn-notify".to_string());
    let action_id = ActionExecutionId::from("outer-notify".to_string());
    store
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:notify".into(),
            1,
        )
        .unwrap();
    store
        .bind_turn_receipt(&turn_id, action_id.as_str().to_string())
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let session_path = authority_path.clone();
    store
        .persist_project_delta(&session_path, &project, &SessionStore::default())
        .unwrap();
    let sessions = agent_runtime::SessionController::new();
    sessions.register(&project, session_path.clone()).unwrap();
    let action: ActionExecution = serde_json::from_value(serde_json::json!({
        "id": action_id.as_str(), "projectId": project.as_str(), "changeId": change.id.as_str(),
        "sessionId": session.id.as_str(), "domain": "session", "actor": {"kind":"human"},
        "kind": "agentTurn", "title": "Agent Turn", "presentation": "inline", "status": "active",
        "startedAtMs": 1, "updatedAtMs": 1, "deadlineAtMs": 100, "revision": 0,
        "resultSourceTurnId": null,
        "steps": [{"key":"dispatching","status":"active"},{"key":"generating","status":"pending"}]
    }))
    .unwrap();
    changes
        .fixture_update_actions(
            &project,
            &ActionReadScope::Session(session.id.clone()),
            |actions| {
                actions
                    .put(action)
                    .map_err(sdable_core::error::ErrorInput::source)?;
                Ok(())
            },
        )
        .unwrap();
    let blocked_notification = dir.path().join("journal-notification");
    std::fs::create_dir(&blocked_notification).unwrap();
    let journal = sdable_core::action::ActionJournal::new(blocked_notification);
    let changed = changes
        .settle_turn_receipt(&sessions, &project, &turn_id, action_id.as_str())
        .unwrap();
    assert_eq!(changed.len(), 1);
    assert!(journal.append(&changed[0]).is_err());
    let committed = changes
        .action_snapshot(&project, &ActionReadScope::Execution(action_id.clone()))
        .unwrap()
        .execution(&action_id)
        .unwrap()
        .clone();
    assert_eq!(committed.status, ActionStatus::Completed);
    drop(changes);
    drop(sessions);
    let reopened = AuthorityRepository::open_project(&authority_path, &project).unwrap();
    assert_eq!(
        reopened
            .action_receipts(&project, &action_id)
            .unwrap()
            .execution(&action_id),
        Some(&committed)
    );
    assert_eq!(
        reopened
            .change_history(&project, &change.id, &HistoryQuery::default())
            .unwrap()
            .items
            .into_iter()
            .filter(|item| item.kind == "actionSettled")
            .count(),
        1
    );
    assert!(
        SessionStore::load_project(&session_path, &project)
            .unwrap()
            .pending_terminal_receipts()
            .is_empty()
    );
}
