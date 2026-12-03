#![cfg(test)]
use super::super::*;
use super::*;
use crate::agents::AgentPermissionMode;

#[test]
fn every_permission_mode_disables_both_native_delegation_paths() {
    for mode in [
        AgentPermissionMode::RequestApproval,
        AgentPermissionMode::ApproveForMe,
        AgentPermissionMode::FullAccess,
    ] {
        let env = provider_definition(AcpProviderId::Codex)
            .shared
            .permission_mapping
            .unwrap()
            .launch_environment(mode);
        let config: serde_json::Value =
            serde_json::from_str(&env["CODEX_CONFIG"].to_string_lossy()).unwrap();
        assert_eq!(config["features"]["multi_agent"], false);
        assert_eq!(config["features"]["multi_agent_v2"], false);
        assert_eq!(config["agents"]["enabled"], false);
    }
}

#[test]
fn probe_requires_both_known_controls_to_confirm_false() {
    assert!(native_delegation_disabled(
        "multi_agent stable false\nmulti_agent_v2 stable false\n"
    ));
    assert!(!native_delegation_disabled("multi_agent stable false\n"));
    assert!(!native_delegation_disabled(
        "multi_agent stable false\nmulti_agent_v2 stable true\n"
    ));
    assert!(!native_delegation_disabled(
        "not_multi_agent stable false\nmulti_agent_v2 stable false\n"
    ));
}
