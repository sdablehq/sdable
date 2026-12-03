#![cfg(test)]
use super::*;

#[test]
fn terminal_deletion_capabilities_cannot_be_widened_by_inconsistent_runtime() {
    for integrity in [
        ChangeRuntimeIntegrity::Healthy,
        ChangeRuntimeIntegrity::Inconsistent(vec![]),
    ] {
        let done = derive_runtime_capabilities(&ChangeRuntimeState::Done, &integrity);
        assert_eq!(done.delete, CapabilityDecision::NotApplicable);
        assert_eq!(done.remove, CapabilityDecision::NotApplicable);
        let cancelled = derive_runtime_capabilities(&ChangeRuntimeState::Cancelled, &integrity);
        assert_eq!(cancelled.delete, CapabilityDecision::NotApplicable);
        assert_eq!(cancelled.remove, CapabilityDecision::Allowed);
    }
}
