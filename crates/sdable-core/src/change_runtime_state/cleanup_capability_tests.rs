#![cfg(test)]
use super::*;
use crate::authority::cleanup::CleanupKind;

#[test]
fn cleanup_preserves_stopped_and_active_stop_decisions_and_exact_retry_kind() {
    for (activity, expected) in [
        (RunningRuntimeActivity::Idle, CapabilityDecision::Satisfied),
        (
            RunningRuntimeActivity::Executing,
            CapabilityDecision::Allowed,
        ),
    ] {
        let state = ChangeRuntimeState::Running {
            activity,
            attention: None,
            notices: vec![],
        };
        let stop = derive_runtime_capabilities(&state, &ChangeRuntimeIntegrity::Healthy).stop;
        for kind in [CleanupKind::Delete, CleanupKind::Remove] {
            let capabilities = ChangeRuntimeCapabilities::during_cleanup(kind, stop);
            assert_eq!(capabilities.stop, expected);
            assert_eq!(
                capabilities.delete,
                if kind == CleanupKind::Delete {
                    CapabilityDecision::Allowed
                } else {
                    CapabilityDecision::NotApplicable
                }
            );
            assert_eq!(
                capabilities.remove,
                if kind == CleanupKind::Remove {
                    CapabilityDecision::Allowed
                } else {
                    CapabilityDecision::NotApplicable
                }
            );
            assert!(!matches!(capabilities.resume, CapabilityDecision::Allowed));
            assert_eq!(
                capabilities.edit_runtime_selection,
                CapabilityDecision::Blocked {
                    reason: ChangeRuntimeBlocker::CleanupPending
                }
            );
        }
    }
}

#[test]
fn selection_editing_is_independent_of_definition_and_turn_execution() {
    for activity in [
        RunningRuntimeActivity::Idle,
        RunningRuntimeActivity::Executing,
    ] {
        let state = ChangeRuntimeState::Running {
            activity,
            attention: None,
            notices: vec![],
        };
        let capabilities = derive_runtime_capabilities(&state, &ChangeRuntimeIntegrity::Healthy);
        assert_eq!(
            capabilities.edit_runtime_selection,
            CapabilityDecision::Allowed
        );
        assert_eq!(capabilities.edit_draft, CapabilityDecision::NotApplicable);
    }
    let draft = ChangeRuntimeState::Draft {
        activity: DraftRuntimeActivity::Editable,
    };
    assert_eq!(
        derive_runtime_capabilities(&draft, &ChangeRuntimeIntegrity::Healthy)
            .edit_runtime_selection,
        CapabilityDecision::Allowed
    );
    for state in [
        ChangeRuntimeState::Draft {
            activity: DraftRuntimeActivity::RecoverablePreparation,
        },
        ChangeRuntimeState::Ready {
            acceptance: ReadyRuntimeActivity::AwaitingHuman,
        },
        ChangeRuntimeState::Done,
        ChangeRuntimeState::Cancelled,
        ChangeRuntimeState::Running {
            activity: RunningRuntimeActivity::Inconsistent,
            attention: None,
            notices: vec![],
        },
    ] {
        assert_ne!(
            derive_runtime_capabilities(&state, &ChangeRuntimeIntegrity::Healthy)
                .edit_runtime_selection,
            CapabilityDecision::Allowed
        );
    }
}
