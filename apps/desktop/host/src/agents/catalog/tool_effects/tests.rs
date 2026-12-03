#![cfg(test)]
use super::*;
use serde_json::json;

#[test]
fn unknown_dimensions_keep_mcp_defaults_without_claiming_read_only() {
    assert_eq!(
        ToolEffects::unknown().annotations(),
        json!({"readOnlyHint":false})
    );
}

#[test]
fn read_only_normalizes_effects_without_inventing_world_scope() {
    let effects = ToolEffects::new(true, Some(true), Some(false), None);
    assert!(effects.is_read_only());
    assert_eq!(
        effects.annotations(),
        json!({
            "readOnlyHint":true,"destructiveHint":false,"idempotentHint":true
        })
    );
    assert_eq!(
        ToolEffects::read_only(Some(true)).annotations()["openWorldHint"],
        true
    );
    assert_eq!(
        ToolEffects::read_only(Some(false)).annotations()["openWorldHint"],
        false
    );
}

#[test]
fn additive_and_idempotent_writes_are_independent_declarations() {
    assert_eq!(
        ToolEffects::new(false, Some(false), None, Some(false)).annotations(),
        json!({
            "readOnlyHint":false,"destructiveHint":false,"openWorldHint":false
        })
    );
    assert_eq!(
        ToolEffects::new(false, Some(true), Some(true), Some(true)).annotations(),
        json!({
            "readOnlyHint":false,"destructiveHint":true,"idempotentHint":true,"openWorldHint":true
        })
    );
}
