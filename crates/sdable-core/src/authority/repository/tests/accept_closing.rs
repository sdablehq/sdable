#![cfg(test)]

use super::*;
use crate::acceptance::{
    AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining, AcceptClosingState, AcceptProgress,
    AcceptStep, AcceptStepState,
};
use crate::action::{ActionDefinition, ActionKey, ActionStatus};

fn pending_close() -> (
    tempfile::TempDir,
    AuthorityRepository,
    ChangeRecord,
    AcceptProgress,
) {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let (ready, basis) = ready_with_basis(&mut repo, &running);
    let mut progress = AcceptProgress::new(
        p(),
        ready.id.clone(),
        ready.revision,
        "accept:original".into(),
    );
    progress.presented_basis = Some(basis);
    for step in &mut progress.steps {
        match step.step {
            AcceptStep::StopChangeSessions => {
                step.state = AcceptStepState::Active;
                step.result = Some("Normal close observation ended with remaining owners".into());
            }
            AcceptStep::CleanupWorktree => {}
            _ => {
                step.state = AcceptStepState::Completed;
                step.receipt_id = Some(ReceiptId::from(format!("receipt:{}", step.step.key())));
                step.result = Some("Original integration result".into());
            }
        }
    }
    progress.closing = Some(AcceptClosing {
        remaining: vec![AcceptClosingRemaining {
            session_id: "session:original".into(),
            instance_id: "connection:original".into(),
            observation_id: "observation:original".into(),
            phase: AcceptClosingPhase::ResourceVerification,
            reason: "Original owner still has connection resources".into(),
            diagnostic: Some(serde_json::json!({
                "code": 50103,
                "message": "Original connection close diagnostic",
                "data": {"errorId": "error:original", "handlingErrors": []}
            })),
        }],
        observed_at_ms: 42,
    });
    repo.update_change(&p(), &ready.id, &[], &[], |store| {
        store
            .set_accept_progress(progress.clone())
            .map_err(Into::into)
    })
    .unwrap();
    (dir, repo, ready, progress)
}

#[test]
fn current_accept_reads_restore_close_scope_and_recoverable_action_after_reopen() {
    let (dir, repo, ready, original) = pending_close();
    let path = dir.path().join("authority.sqlite3");
    drop(repo);
    let repo = AuthorityRepository::open_project(&path, &p()).unwrap();
    let restored = repo.accept_progress(&ready.id).unwrap().unwrap();
    assert_eq!(restored, original);
    assert_eq!(
        restored.closing_state(),
        AcceptClosingState::AwaitingDecision
    );
    assert!(!restored.workspace_cleanup_admissible());
    assert_eq!(repo.change(&p(), &ready.id).unwrap(), ready);
    assert_eq!(
        repo.change_snapshot(&p(), &ready.id)
            .unwrap()
            .accept_progress(&ready.id),
        Some(original)
    );

    let definition = ActionDefinition::registered(ActionKey::AcceptChange);
    let mut action = crate::action::test_support::sample_execution();
    action.project_id = p();
    action.change_id = Some(ready.id);
    action.kind = definition.key;
    action.domain = definition.domain;
    action.presentation = definition.presentation;
    action.source_command_id = Some(restored.command_id.clone());
    action.steps = definition.initial_steps();
    let observed = action.observe_accept_progress(&restored).unwrap();
    assert_eq!(observed.status, ActionStatus::NeedsInput);
    assert_eq!(
        observed.result_reason.as_deref(),
        Some("accept.closePending")
    );
    assert_eq!(
        observed.blocker.as_deref(),
        Some("Original owner still has connection resources")
    );
    assert!(observed.recoverable);
}

#[test]
fn recovery_transaction_retains_close_identity_and_completed_effects_on_failure_and_retry() {
    let (dir, mut repo, ready, original) = pending_close();
    let failed = repo
        .update_change(&p(), &ready.id, &[], &[], |store| {
            let mut progress = store.accept_progress(&ready.id).unwrap();
            assert_eq!(progress.closing, original.closing);
            progress.failed = true;
            progress.failure = Some("Original close failed".into());
            store.set_accept_progress(progress.clone())?;
            Ok(progress)
        })
        .unwrap();
    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    repo.recover_after_restart().unwrap();
    assert_eq!(
        repo.accept_progress(&ready.id).unwrap(),
        Some(failed.clone())
    );
    assert_eq!(failed.closing_state(), AcceptClosingState::Failed);

    repo.configure_test_writer(
        "CREATE TEMP TRIGGER reject_close_update BEFORE UPDATE ON change_accept_progress
         BEGIN SELECT RAISE(ABORT,'injected close persistence failure'); END;",
    )
    .unwrap();
    let retry = |store: &mut AuthorityStore| -> Result<AcceptProgress, crate::error::ErrorInput> {
        let mut progress = store.accept_progress(&ready.id).unwrap();
        progress.begin_closing_observation();
        store.set_accept_progress(progress.clone())?;
        Ok(progress)
    };
    let error = repo
        .update_change(&p(), &ready.id, &[], &[], retry)
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("injected close persistence failure")
    );
    assert_eq!(repo.accept_progress(&ready.id).unwrap(), Some(failed));
    repo.configure_test_writer("DROP TRIGGER reject_close_update")
        .unwrap();

    let resumed = repo
        .update_change(&p(), &ready.id, &[], &[], retry)
        .unwrap();
    let mut expected = original.clone();
    expected.begin_closing_observation();
    assert_eq!(resumed, expected);
    assert_eq!(resumed.closing_state(), AcceptClosingState::Observing);
    assert!(!resumed.workspace_cleanup_admissible());
    assert_eq!(repo.accept_progress(&ready.id).unwrap(), Some(resumed));

    let closed = repo
        .update_change(&p(), &ready.id, &[], &[], |store| {
            let mut progress = store.accept_progress(&ready.id).unwrap();
            progress.closing.as_mut().unwrap().remaining.clear();
            progress
                .step_mut(AcceptStep::StopChangeSessions)
                .unwrap()
                .state = AcceptStepState::Completed;
            store.set_accept_progress(progress.clone())?;
            Ok(progress)
        })
        .unwrap();
    assert_eq!(
        repo.accept_progress(&ready.id).unwrap(),
        Some(closed.clone())
    );
    assert_eq!(closed.closing_state(), AcceptClosingState::Closed);
    assert!(closed.workspace_cleanup_admissible());
    assert_eq!(closed.command_id, original.command_id);
    assert_eq!(closed.presented_basis, original.presented_basis);
    for step in &original.steps {
        if step.state == AcceptStepState::Completed {
            assert_eq!(closed.step(step.step), Some(step));
        }
    }
    assert!(!closed.done);
    assert_eq!(repo.change(&p(), &ready.id).unwrap().stage, Stage::Ready);
}
