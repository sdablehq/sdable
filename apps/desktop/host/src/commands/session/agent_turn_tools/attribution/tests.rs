#![cfg(test)]
use super::*;

#[test]
fn failed_material_readback_retains_completed_outcome_without_issuing_a_receipt() {
    let controller = agent_runtime::SessionController::new();
    let session = SessionId::from("unavailable-session".to_owned());
    let turn = TurnId::from("turn".to_owned());
    let mut outcome =
        agents::ToolOutcome::success("Already completed", serde_json::json!({"saved":true}));
    outcome.meta = Some(serde_json::json!({"original":true}));
    let expected = serde_json::to_value(&outcome).unwrap();
    let error = agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            session_id: session.as_str().into(),
            invocation_id: "call".into(),
        }),
        || project(&controller, &session, &turn, outcome),
    )
    .unwrap_err();
    let error = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("agentToolFailed"),
        error,
    );
    assert_eq!(error.context["completedToolOutcome"], expected);
    assert!(
        error.context["completedToolOutcome"]["_meta"]
            .get(KEY)
            .is_none()
    );
    assert!(error.technical_detail.contains("unavailable-session"));
}
