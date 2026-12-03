#![cfg(test)]
use super::*;
use std::{
    future::Future,
    task::{Context, Poll, Waker},
};

#[test]
fn scheduling_without_durable_turn_admission_cannot_complete_startup() {
    let (admitted, admission) = tokio::sync::oneshot::channel();
    let (_settled, finished) = tokio::sync::oneshot::channel();
    let mut waiting = Box::pin(await_turn_admission(admission, finished));
    let mut context = Context::from_waker(Waker::noop());
    assert!(waiting.as_mut().poll(&mut context).is_pending());
    admitted
        .send(super::super::agent_turn_submission::TurnAdmissionOutcome::Admitted)
        .unwrap();
    assert!(matches!(
        waiting.as_mut().poll(&mut context),
        Poll::Ready(Ok(
            super::super::agent_turn_submission::TurnAdmissionOutcome::Admitted
        ))
    ));
}

#[test]
fn failed_admission_retains_original_error_and_missing_ack_never_means_success() {
    let primary = ErrorScope::named("agentTurnFailed")
        .message("Provider route rejected before Turn admission");
    let (admitted, admission) = tokio::sync::oneshot::channel();
    let (settled, finished) = tokio::sync::oneshot::channel();
    let mut waiting = Box::pin(await_turn_admission(admission, finished));
    drop(admitted);
    let mut context = Context::from_waker(Waker::noop());
    assert!(waiting.as_mut().poll(&mut context).is_pending());
    settled.send(Err(primary.clone())).unwrap();
    let Poll::Ready(Err(failure)) = waiting.as_mut().poll(&mut context) else {
        panic!("Original failure must reach startup");
    };
    let failure = ErrorScope::named("changeStartupFailed").capture(failure);
    assert_eq!(failure.error_id(), primary.error_id());
    assert_eq!(failure.code, primary.code);

    let (admitted, admission) = tokio::sync::oneshot::channel();
    let (settled, finished) = tokio::sync::oneshot::channel();
    drop(admitted);
    settled.send(Ok(())).unwrap();
    let mut waiting = Box::pin(await_turn_admission(admission, finished));
    assert!(matches!(
        waiting.as_mut().poll(&mut context),
        Poll::Ready(Err(_))
    ));
}

#[test]
fn an_unsupported_declared_permission_fails_before_dispatch_with_every_fact() {
    let supported = [agents::AgentPermissionMode::RequestApproval];
    require_declared_permission(
        "opencode",
        agents::AgentPermissionMode::RequestApproval,
        &supported,
    )
    .unwrap();
    let error = require_declared_permission(
        "opencode",
        agents::AgentPermissionMode::ApproveForMe,
        &supported,
    )
    .unwrap_err();
    let text = error.as_error().to_string();
    assert!(text.contains("ApproveForMe"), "{text}");
    assert!(text.contains("opencode"), "{text}");
    assert!(text.contains("RequestApproval"), "{text}");
}

#[test]
fn a_pause_before_admission_is_observed_without_claiming_a_turn_started() {
    use super::super::agent_turn_submission::TurnAdmissionOutcome;
    let (admitted, admission) = tokio::sync::oneshot::channel();
    let (_settled, finished) = tokio::sync::oneshot::channel();
    admitted.send(TurnAdmissionOutcome::Paused).unwrap();
    let mut waiting = Box::pin(await_turn_admission(admission, finished));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        waiting.as_mut().poll(&mut context),
        Poll::Ready(Ok(TurnAdmissionOutcome::Paused))
    ));
}
