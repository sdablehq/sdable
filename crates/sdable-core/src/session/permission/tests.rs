#![cfg(test)]
use super::*;

#[test]
fn permission_intent_wire_values_remain_stable() {
    for (mode, wire) in
        AgentPermissionMode::ALL
            .into_iter()
            .zip(["requestApproval", "approveForMe", "fullAccess"])
    {
        assert_eq!(serde_json::to_value(mode).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<AgentPermissionMode>(wire.into()).unwrap(),
            mode
        );
    }
}
