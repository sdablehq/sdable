#![cfg(test)]
use super::*;

#[test]
fn success_and_failure_use_the_code_data_message_contract() {
    let success = AppResponse::from_result(OutputLocale::ZhCn, Ok::<_, AppError>(vec!["one"]));
    assert_eq!(success.completed().code, 0);
    assert_eq!(success.completed().data, json!(["one"]));
    assert_eq!(success.completed().message, "");

    let failure = AppResponse::from_result::<()>(
        OutputLocale::ZhCn,
        Err(AppError::new(
            sdable_core::action::ErrorCode::new(40_003),
            "change is not registered for this project",
        )),
    );
    assert_eq!(failure.completed().code, 40_003);
    assert_eq!(failure.completed().message, "没有找到这个 Change。");
    assert!(failure.completed().data["errorId"].as_str().is_some());
    assert_eq!(
        failure.completed().data["technicalDetail"],
        "change is not registered for this project"
    );
}

#[test]
fn git_material_change_crosses_native_transports_unless_handling_fails() {
    let changed = crate::git::GitMaterialError::BasisChanged("worktree moved".into());
    let scope = ErrorScope::named("capture_attempt_preview");
    let input = ErrorInput::source(changed.clone());
    let expected = json!({"kind":"gitMaterialChanged","detail":"worktree moved"});
    assert_eq!(serde_json::to_value(CommandError::capture(scope, input.clone())).unwrap(), expected);
    assert_eq!(serde_json::to_value(AppResponse::from_scoped_result::<(), _>(
        scope, OutputLocale::EnUs, Err(input),
    )).unwrap(), expected);

    let mut fault = scope.source(changed);
    fault.handling_failed(ErrorScope::named("errorHandlingFailed").message("receipt write failed"));
    let response = serde_json::to_value(CommandError::capture(scope, fault.clone())).unwrap();
    assert_eq!(response["data"]["errorId"].as_str(), fault.error_id());
    assert_eq!(response["data"]["handlingErrors"].as_array().unwrap().len(), 1);
}
