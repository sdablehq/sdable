#![cfg(test)]

#[test]
fn ready_transport_requires_complete_message_only_for_submit() {
    use super::message_for_operation;
    use serde_json::json;
    assert!(message_for_operation("submit", &json!({})).is_err());
    assert!(message_for_operation("submit", &json!({"commitMessage":"invalid"})).is_err());
    assert!(message_for_operation("status", &json!({"commitMessage":"feat: hidden"})).is_err());
    assert!(
        message_for_operation("status", &json!({}))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        message_for_operation(
            "submit",
            &json!({"commitMessage":"feat: 完成\r\n\r\n正文\r\n"})
        )
        .unwrap()
        .as_deref(),
        Some("feat: 完成\n\n正文\n")
    );
}
use super::*;
use sdable_core::session::{AgentSession, SessionStore, TurnId};

fn family() -> (SessionStore, AgentSession, AgentSession) {
    let mut store = SessionStore::default();
    let parent = store
        .open_change_session(
            &sdable_core::ProjectId::from("ready-access".to_owned()),
            "change".to_owned().into(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "open:parent".into(),
        )
        .unwrap();
    let turn = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &parent.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    let child = store
        .admit_delegated_session(
            &parent.id,
            &turn,
            "delegate",
            "Complete the bounded tests",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    (store, parent, child)
}

#[test]
fn delegated_ready_catalog_and_host_admission_share_query_only_access() {
    let (store, parent, child) = family();
    assert!(require_operation(&parent, "submit").is_ok());
    assert!(require_operation(&parent, "status").is_ok());
    assert!(require_operation(&child, "status").is_ok());
    let failure = require_operation(&child, "submit").unwrap_err();
    let original = failure
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    let identity = original.error_id().unwrap().to_owned();
    let projected = ErrorScope::named("agentToolFailed").capture(failure);
    assert_eq!(
        projected.code,
        ErrorScope::named("changeAuthorityRejected")
            .descriptor()
            .code
    );
    assert_eq!(projected.error_id(), Some(identity.as_str()));
    assert!(projected.technical_detail.contains("parent Session"));
    assert!(store.turns_for_session(&child.id).is_empty());
    assert_eq!(store.children_of(&parent.id).len(), 1);
}

#[test]
fn delegated_historical_status_and_root_submit_remain_available() {
    let (_, parent, child) = family();
    assert!(require_operation(&child, "status").is_ok());
    assert!(require_operation(&parent, "status").is_ok());
    assert!(require_operation(&parent, "submit").is_ok());
    assert!(require_operation(&child, "unknown").is_err());
    let mut stopped_child = child;
    stopped_child.status = sdable_core::session::SessionStatus::Archived;
    assert!(require_operation(&stopped_child, "status").is_ok());
    assert!(require_operation(&stopped_child, "submit").is_err());
}

use super::test_support::ReadyFixture;

#[test]
fn ready_owner_persists_success_existing_failure_and_unwind_without_changing_identity() {
    use sdable_core::action::ready_request::ReadyRequestStatus;
    for kind in ["success", "failure", "panic"] {
        let fixture = ReadyFixture::new();
        let result = match kind {
            "success" => Ok(serde_json::json!({"status":"continue"})),
            "failure" => Err(ErrorScope::named("agentTurnFailed").message("review failed")),
            _ => crate::response::unwind::sync("ready-test", || panic!("review worker unwound")),
        };
        let primary = result.as_ref().err().cloned();
        settle_ready_result(
            &fixture.change,
            &fixture.project,
            &fixture.id,
            "one",
            result,
        )
        .unwrap();
        let stored = fixture.reopened();
        if let Some(primary) = primary {
            assert_eq!(stored.status, ReadyRequestStatus::Failed);
            assert_eq!(
                stored.result.as_ref().unwrap()["data"]["errorId"],
                primary.error_id().unwrap()
            );
        } else {
            assert_eq!(stored.status, ReadyRequestStatus::Completed);
            assert_eq!(
                stored.result,
                Some(serde_json::json!({"status":"continue"}))
            );
        }
    }
}

#[test]
fn ready_owner_preserves_committed_result_and_exposes_failed_result_recording() {
    let fixture = ReadyFixture::new();
    let success = serde_json::json!({"status":"ready","revision":7});
    settle_ready_result(
        &fixture.change,
        &fixture.project,
        &fixture.id,
        "one",
        Ok(success.clone()),
    )
    .unwrap();
    let before = fixture.reopened();
    settle_ready_result(
        &fixture.change,
        &fixture.project,
        &fixture.id,
        "one",
        Err(ErrorScope::named("hostTaskPanicked").message("late reply unwind")),
    )
    .unwrap();
    assert_eq!(fixture.reopened(), before);

    let fixture = ReadyFixture::new();
    let db = rusqlite::Connection::open(&fixture.path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let primary = ErrorScope::named("hostTaskPanicked").message("worker unwind");
    let identity = primary.error_id().unwrap().to_owned();
    let observed = settle_ready_result(
        &fixture.change,
        &fixture.project,
        &fixture.id,
        "one",
        Err(primary),
    )
    .unwrap_err();
    assert_eq!(observed.error_id(), Some(identity.as_str()));
    assert!(
        observed.diagnostic_data()["handlingErrors"]
            .to_string()
            .contains("database is locked")
    );
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        fixture.reopened().status,
        sdable_core::action::ready_request::ReadyRequestStatus::Working
    );
    settle_ready_result(
        &fixture.change,
        &fixture.project,
        &fixture.id,
        "one",
        Err(observed),
    )
    .unwrap();
    let settled = fixture.reopened();
    assert_eq!(
        settled.status,
        sdable_core::action::ready_request::ReadyRequestStatus::Failed
    );
    assert_eq!(settled.result.unwrap()["data"]["errorId"], identity);
}

#[test]
fn async_ready_refusal_persists_failed_receipt_silently_but_real_io_reports() {
    for rejected in [true, false] {
        let f = ReadyFixture::new();
        let source = if rejected {
            ErrorScope::named("evidenceReviewResultMissing")
                .rejection("Reviewer ended without a formal result")
        } else {
            ErrorScope::named("agentToolFailed")
                .source(std::io::Error::other("review persistence failed"))
        };
        let original_id = source.error_id().unwrap().to_owned();
        let reports = std::cell::RefCell::new(Vec::new());
        settle_and_report_ready_result(&f.change, &f.project, &f.id, "one", Err(source), |error| {
            reports.borrow_mut().push(error)
        })
        .unwrap();
        let saved = f.reopened();
        assert_eq!(
            saved.status,
            sdable_core::action::ready_request::ReadyRequestStatus::Failed
        );
        assert_eq!(reports.borrow().len(), usize::from(!rejected));
        if !rejected {
            assert_eq!(reports.borrow()[0].error_id(), Some(original_id.as_str()));
        }
        let handler = agents::tool_handler(move |_| response(saved.clone()));
        let read = handler(serde_json::json!({})).unwrap();
        assert!(!read.is_error);
        assert_eq!(read.data.unwrap()["status"], "failed");
    }
}

#[test]
fn existing_submission_rejects_changed_message_for_every_persisted_status_before_dispatch() {
    for status in ["working", "continue", "ready", "failed"] {
        let f = ReadyFixture::new();
        if status != "working" {
            let result = if status == "failed" {
                Err(ErrorInput::message("review transport failed"))
            } else {
                Ok(serde_json::json!({"status": status}))
            };
            f.change
                .fixture_update_actions(
                    &f.project,
                    &ActionReadScope::Execution(f.id.clone()),
                    |store| {
                        store
                            .finish_submission(&f.id, "one", result, 4)
                            .map(|_| ())
                            .map_err(ErrorInput::message)
                    },
                )
                .unwrap();
        }
        let before = f.reopened();
        let snapshot = f
            .change
            .action_snapshot(&f.project, &ActionReadScope::Change(f.change_id.clone()))
            .unwrap();
        let attempt = snapshot
            .execution(&f.id)
            .unwrap()
            .attempt_id
            .clone()
            .unwrap();
        let requester =
            sdable_core::session::SessionId::from(format!("requester:{}", f.project.as_str()));
        let mut round = sdable_core::work_round::WorkRound::new(
            f.change_id.clone(),
            attempt,
            0,
            requester.clone(),
            1,
        );
        round.submission_id = Some(before.request_id.clone());
        let report = sdable_core::work_round::WorkReport {
            author_summary: "Test fixture".into(),
            verification: "Test fixture".into(),
            unresolved_gaps: "Test fixture".into(),
        };
        assert!(
            existing_request_for_round(
                &snapshot,
                &round,
                &requester,
                "one",
                "fix: another message\n",
                &report,
            )
            .is_err()
        );
        assert!(
            existing_request_for_round(
                &snapshot,
                &round,
                &requester,
                "two",
                "test: fixture\n",
                &report
            )
            .is_err()
        );
        let equivalent = existing_request_for_round(
            &snapshot,
            &round,
            &requester,
            "one",
            "test: fixture\n",
            &report,
        )
        .unwrap()
        .unwrap();
        assert_eq!(equivalent, before);
        assert_eq!(f.reopened(), before);

        let mut next_interval = round;
        next_interval.submission_id = None;
        assert!(
            existing_request_for_round(
                &snapshot,
                &next_interval,
                &requester,
                "one",
                "test: fixture\n",
                &report,
            )
            .unwrap()
            .is_none()
        );
    }
}
