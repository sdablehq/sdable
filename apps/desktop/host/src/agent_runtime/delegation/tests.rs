#![cfg(test)]
use super::*;

#[test]
fn protocol_compatibility_does_not_imply_delegation_admission() {
    assert!(require_managed_delegation("codex").is_ok());
    for adapter in ["claude", "cursor", "opencode", "custom", "unknown"] {
        assert!(require_managed_delegation(adapter).is_err());
    }
}
