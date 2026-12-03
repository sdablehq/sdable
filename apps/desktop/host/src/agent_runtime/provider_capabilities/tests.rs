#![cfg(test)]
use super::*;

#[test]
fn declared_execution_capability_comes_from_the_provider() {
    for adapter in ["codex", "claude", "cursor", "opencode"] {
        assert!(
            !supports_durable_correction(adapter, false),
            "{adapter} must not claim a capability its Provider does not declare"
        );
    }
}

#[test]
fn unknown_adapters_and_custom_agents_declare_nothing() {
    assert!(!supports_durable_correction("not-an-agent", false));
    assert!(!supports_durable_correction("deepseek", false));
    assert!(!supports_durable_correction("anything", true));
}

#[test]
fn one_mapping_owns_the_adapter_to_provider_relation() {
    assert_eq!(adapter_provider("codex"), Some(AcpProviderId::Codex));
    assert_eq!(adapter_provider("claude"), Some(AcpProviderId::Claude));
    assert_eq!(adapter_provider("cursor"), Some(AcpProviderId::Cursor));
    assert_eq!(adapter_provider("opencode"), Some(AcpProviderId::OpenCode));
    assert_eq!(adapter_provider("pi"), None);
}
