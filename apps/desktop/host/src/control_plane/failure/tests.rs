#![cfg(test)]
use super::*;
use crate::control_plane::change::ActionReadScope;
use sdable_core::{ProjectId, authority_storage::AuthorityRepository};
use serde_json::json;

fn execution() -> ActionExecution {
    serde_json::from_value(json!({
        "id":"action:test", "projectId":"p", "domain":"change", "actor":{"kind":"human"},
        "kind":"resumeChange", "title":"Resume", "presentation":"dialog", "status":"active",
        "startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,"revision":0,
        "resultSourceTurnId":null,
        "steps":[{"key":"preflight","status":"active","startedAtMs":1}]
    }))
    .unwrap()
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn module_error_receipt_native_response_and_persistence_share_source_identity() {
    for mut error in [
        ScopedError::from(sdable_core::authority::AuthorityError::StaleRevision {
            expected: 1,
            actual: 2,
        }),
        ErrorScope::named("previewServiceStartupFailed").message("provider exited"),
        ErrorScope::named("agentTurnFailed").message("turn failed"),
        ErrorScope::named("acceptFailed").message("integration failed"),
    ] {
        error = ErrorScope::named("resume_change_execution").propagate(error);
        let native =
            serde_json::to_value(crate::response::CommandError::Failure(error.clone())).unwrap();
        let mut receipt = execution();
        project(&mut receipt, &error, true, 2);
        receipt.validate().unwrap();
        let mut mismatched = receipt.clone();
        mismatched.error_code = Some(sdable_core::action::ErrorCode::new(90001));
        assert!(
            mismatched
                .validate()
                .unwrap_err()
                .contains("share one source code")
        );
        let mut completed = receipt.clone();
        completed.complete();
        assert!(completed.result_summary.is_none());
        assert!(completed.error_code.is_none());
        completed.result_summary = Some(json!({"retained": "successful result"}));
        completed.complete();
        assert_eq!(
            completed.result_summary,
            Some(json!({"retained": "successful result"}))
        );
        assert_eq!(receipt.error_code, Some(error.code));
        assert_eq!(receipt.result_summary.as_ref(), Some(&native));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("authority.sqlite3");
        let project_id = ProjectId::from("p".to_string());
        let mut repository = AuthorityRepository::create_project(&path, &project_id).unwrap();
        let scope = ActionReadScope::Execution(receipt.id.clone());
        let stored = repository
            .seed_domains_for_test(&project_id, &scope.fixture_selection(), |work| {
                work.actions
                    .put(receipt)
                    .map_err(sdable_core::error::ErrorInput::source)
            })
            .unwrap();
        drop(repository);
        let repository = AuthorityRepository::open_project(&path, &project_id).unwrap();
        let restored = repository
            .read_fixture_domains(&project_id, &scope.fixture_selection())
            .unwrap()
            .actions;
        assert_eq!(
            restored
                .execution(&stored.id)
                .unwrap()
                .result_summary
                .as_ref(),
            Some(&native)
        );
        let response = AppResponse::from_scoped_result::<(), _>(
            ErrorScope::named("resume_change_execution"),
            OutputLocale::EnUs,
            Err(error),
        );
        assert_eq!(serde_json::to_value(response).unwrap(), native);
    }
}

#[test]
fn module_error_observation_failure_keeps_primary_and_does_not_retry() {
    let mut error = ScopedError::from(sdable_core::authority::AuthorityError::StaleRevision {
        expected: 1,
        actual: 2,
    });
    let mut calls = 0;
    assert!(!observe(&mut error, |_| {
        calls += 1;
        Err("database read-only".into())
    }));
    assert_eq!(calls, 1);
    assert_eq!(error.code.get(), 40001);
    assert_eq!(
        error.diagnostic_data()["context"],
        json!({"expected":1,"actual":2})
    );
    assert_eq!(
        error.diagnostic_data()["handlingErrors"][0]["data"]["technicalDetail"],
        "database read-only"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture verifies the original failure projection and actual persisted readback"
)]
fn accept_failure_preserves_unconfirmed_children_and_original_diagnostic_after_reopen() {
    use sdable_core::{
        acceptance::{
            AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining, AcceptProgress, AcceptStep,
            AcceptStepState,
        },
        action::{ActionDefinition, ActionKey, ActionStep},
    };
    let mut action = execution();
    let definition = ActionDefinition::registered(ActionKey::AcceptChange);
    action.kind = definition.key;
    action.domain = definition.domain;
    action.presentation = definition.presentation;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("authority.sqlite3");
    let project_id = action.project_id.clone();
    let mut repository = AuthorityRepository::create_project(&path, &project_id).unwrap();
    let change = repository
        .create_change(
            &project_id,
            sdable_core::authority::CommandId::from("create:test".to_owned()),
            sdable_core::authority::CreateChangeInput {
                title: "Accept close projection fixture".into(),
                description: "Keep the exact Change owner during SQL readback".into(),
                ..Default::default()
            },
        )
        .unwrap();
    action.change_id = Some(change.id.clone());
    action.source_command_id = Some("accept:test".into());
    action.steps = definition.initial_steps();
    let error = ErrorScope::named("acceptFailed").message("Attempt close failed");
    let diagnostic = json!(AppResponse::failure(OutputLocale::EnUs, error.clone()));
    let mut progress = AcceptProgress::new(
        action.project_id.clone(),
        action.change_id.clone().unwrap(),
        1,
        "accept:test".into(),
    );
    progress.failed = true;
    progress.failure = Some(error.technical_detail.clone());
    let stop = progress.step_mut(AcceptStep::StopChangeSessions).unwrap();
    stop.state = AcceptStepState::Active;
    stop.diagnostic = Some(diagnostic.clone());
    progress.closing = Some(AcceptClosing {
        remaining: vec![AcceptClosingRemaining {
            session_id: "s".into(),
            instance_id: "i".into(),
            observation_id: "o".into(),
            phase: AcceptClosingPhase::OutputDrain,
            reason: "Output owner still closing".into(),
            diagnostic: None,
        }],
        observed_at_ms: 2,
    });
    for (key, status, diagnostic) in [
        ("closed", ActionStepStatus::Completed, None),
        ("failed", ActionStepStatus::Failed, Some(diagnostic)),
        ("pending", ActionStepStatus::Active, None),
    ] {
        action.steps.push(ActionStep {
            key: key.into(),
            parent_key: Some("stopChangeSessions".into()),
            status,
            diagnostic,
            started_at_ms: Some(1),
            finished_at_ms: (status != ActionStepStatus::Active).then_some(2),
            ..Default::default()
        });
    }
    let before = action.steps.clone();
    project_with_accept_progress(&mut action, &error, true, 3, Some(&progress));
    assert_eq!(action.status, ActionStatus::NeedsInput);
    assert_eq!(
        &action.steps[action.steps.len() - 3..],
        &before[before.len() - 3..]
    );
    assert_eq!(
        action.result_summary.as_ref().unwrap()["data"]["errorId"],
        json!(error.error_id())
    );
    action.validate().unwrap();
    let id = action.id.clone();
    let scope = ActionReadScope::Change(change.id);
    let stored = repository
        .seed_domains_for_test(&project_id, &scope.fixture_selection(), |work| {
            work.actions.put(action).map_err(ErrorInput::source)
        })
        .unwrap();
    drop(repository);
    let repository = AuthorityRepository::open_project(&path, &project_id).unwrap();
    let read = repository
        .read_fixture_domains(&project_id, &scope.fixture_selection())
        .unwrap();
    assert_eq!(read.actions.execution(&id), Some(&stored));
    let mut unknown = stored;
    project(&mut unknown, &error, true, 4);
    assert_eq!(unknown.status, ActionStatus::NeedsInput);
    assert_eq!(
        unknown.steps.last().unwrap().status,
        ActionStepStatus::Active
    );
    assert!(unknown.steps.last().unwrap().finished_at_ms.is_none());
    unknown.validate().unwrap();
}

#[test]
fn git_material_change_preserves_completed_steps_and_affected_step() {
    let mut receipt = execution();
    receipt.steps = sdable_core::action::startup::plan(&[]).unwrap();
    let finished = receipt.steps[0].key.clone();
    let affected = receipt.steps[1].key.clone();
    receipt.steps[0].status = ActionStepStatus::Completed;
    receipt.steps[1].status = ActionStepStatus::Active;
    let error = ErrorScope::named("resume_change_execution").source(
        crate::git::GitMaterialError::BasisChanged("workspace moved".into())
    );
    project(&mut receipt, &error, true, 2);
    assert_eq!(receipt.steps[0].status, ActionStepStatus::Completed);
    assert_eq!(receipt.steps[1].diagnostic.as_ref().unwrap()["kind"], "gitMaterialChanged");
    assert_eq!(receipt.status, ActionStatus::Cancelled);
    assert!(receipt.error_code.is_none());
    assert_eq!(receipt.steps[0].key, finished);
    assert_eq!(receipt.result_summary.as_ref().unwrap()["step"], affected);
    receipt.validate().unwrap();
}
