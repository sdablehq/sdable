#![cfg(test)]
use super::*;
use sdable_core::error::ScopedError;
use serde_json::json;

#[test]
fn blocked_source_survives_capture_transport_and_handling_failure() {
    let original = json!({"code": -32600, "message": "source", "data": {"native": 7}});
    let input = session_access_blocked(
        ErrorInput::source(crate::agents::RpcResponseError::from_value(&original)),
        AgentSessionAccessReason::InUse,
    );
    let scope = ErrorScope::named("agentTurnFailed");
    let mut captured = scope.capture(input);
    captured.context["agentSessionAccess"] = json!({"reason": "inUse"});
    let id = captured.error_id().unwrap().to_string();
    let propagated = ErrorScope::named("agentSessionConfigFailed").capture(captured.clone());
    assert_eq!(propagated.error_id(), Some(id.as_str()));
    let input: ErrorInput = propagated.into();
    assert_eq!(
        input
            .find_source::<crate::agents::RpcResponseError>()
            .unwrap()
            .error,
        original
    );
    assert!(is_expected_session_access_block(&input));
    let restored =
        ScopedError::from_diagnostics(captured.code, captured.diagnostic_data(), "source");
    assert_eq!(restored.error_id(), Some(id.as_str()));
    assert!(is_expected_session_access_block(&restored.clone().into()));
    let mut restored = restored;
    restored.handling_failed(ErrorScope::named("errorHandlingFailed").message("cleanup failed"));
    assert!(!is_expected_session_access_block(&restored.into()));
    captured.handling_failed(ErrorScope::named("errorHandlingFailed").message("save failed"));
    let input: ErrorInput = captured.into();
    assert_eq!(
        session_access_reason(&input),
        Some(AgentSessionAccessReason::InUse)
    );
    assert!(!is_expected_session_access_block(&input));
}

#[test]
fn historical_text_and_handling_only_block_never_reclassify_primary_failure() {
    let scope = ErrorScope::named("agentTurnFailed");
    let legacy =
        scope.message("thread 01a19fc1-a5b0-7d11-8945-cc03eb2c8a62 already has an active writer");
    assert_eq!(session_access_reason(&legacy.into()), None);
    let mut primary = scope.message("transport failed");
    primary.handling_failed(scope.capture(session_access_blocked(
        "secondary".into(),
        AgentSessionAccessReason::InUse,
    )));
    assert_eq!(session_access_reason(&primary.into()), None);
}
