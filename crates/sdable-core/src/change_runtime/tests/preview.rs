#![cfg(test)]
use super::*;
use crate::change_runtime_state::ReadyRuntimeActivity;

#[test]
fn preview_admission_is_independent_of_awaiting_run_and_preserves_change() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "preview-independent");
    let attempt = running.attempt_id.clone().unwrap();
    let stopped = authority
        .stop_change(
            &project(),
            &running.id,
            CommandId::from("stop-preview-change".to_string()),
            running.revision,
        )
        .unwrap();
    let before = serde_json::to_value(&stopped).unwrap();
    let runtime = build(stopped, &authority, &ActionStore::default());
    for _ in 0..2 {
        assert_eq!(runtime.preview_attempt(&attempt).unwrap().id, attempt);
        assert_eq!(serde_json::to_value(&runtime.change).unwrap(), before);
    }
    assert!(
        runtime
            .preview_attempt(&AttemptId::from("foreign".to_string()))
            .is_none()
    );
}

#[test]
fn preview_admission_preserves_integrity_and_destructive_operation_boundaries() {
    let mut authority = AuthorityStore::default();
    let running = running_change(&mut authority, "preview-boundaries");
    let attempt = running.attempt_id.clone().unwrap();
    let mut runtime = build(running, &authority, &ActionStore::default());
    assert!(runtime.preview_attempt(&attempt).is_some());
    runtime.state = ChangeRuntimeState::Ready {
        acceptance: ReadyRuntimeActivity::AwaitingHuman,
    };
    assert!(runtime.preview_attempt(&attempt).is_some());
    for state in [
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Integrating {
                command_id: "accept".into(),
            },
        },
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::Recoverable {
                command_id: "accept".into(),
            },
        },
        ChangeRuntimeState::Done,
        ChangeRuntimeState::Cancelled,
    ] {
        runtime.state = state;
        assert!(runtime.preview_attempt(&attempt).is_none());
    }
    runtime.state = ChangeRuntimeState::Running {
        activity: RunningRuntimeActivity::Idle,
        attention: None,
        notices: vec![],
    };
    runtime.attempt.as_mut().unwrap().state = AttemptState::Retired;
    assert!(runtime.preview_attempt(&attempt).is_none());
    runtime.attempt.as_mut().unwrap().state = AttemptState::Bound;
    runtime.integrity = ChangeRuntimeIntegrity::Inconsistent(vec![]);
    assert!(runtime.preview_attempt(&attempt).is_none());
    runtime.integrity = ChangeRuntimeIntegrity::Healthy;
    assert!(runtime.preview_attempt(&attempt).is_some());
}
