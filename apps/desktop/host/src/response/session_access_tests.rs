#![cfg(test)]
use super::*;

#[test]
fn access_projection_preserves_identity_and_reports_handling_failure() {
    let mut error = ErrorScope::named("agentTurnFailed").message("original response");
    error.context =
        json!({"agentSessionAccess":{"reason":"inUse"},"acp":{"method":"session/load"}});
    let original = error.diagnostic_data();
    let response = AppResponse::failure(OutputLocale::ZhCn, error.clone());
    let data = &response.completed().data;
    assert_eq!(data["errorId"], original["errorId"]);
    assert_eq!(data["context"], original["context"]);
    assert_eq!(data["sessionAccessBlocked"]["reason"], "inUse");
    assert_eq!(data["reportable"], false);

    error.handling_failed(ErrorScope::named("errorHandlingFailed").message("save failed"));
    let data = failure_data(&error);
    assert_eq!(data["reportable"], true);
    assert_eq!(data["errorId"], original["errorId"]);
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);

    let unknown = ErrorScope::named("agentTurnFailed").message("already has an active writer");
    assert!(failure_data(&unknown).get("reportable").is_none());
    assert!(failure_data(&unknown).get("sessionAccessBlocked").is_none());
}
