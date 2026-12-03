#![cfg(test)]
use super::*;

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Standalone synchronous response fixture explicitly drives the async native command rejection"
)]
fn real_native_command_rejection_and_common_response_preserve_the_same_identity() {
    let error = tauri::async_runtime::block_on(
        crate::commands::agent_authentication::open_agent_auth_configuration("unsupported".into()),
    )
    .unwrap_err();
    let native = serde_json::to_value(&error).unwrap();
    let response = AppResponse::from_scoped_result::<(), _>(
        ErrorScope::named("open_agent_auth_configuration"),
        OutputLocale::EnUs,
        Err(match error {
            CommandError::Failure(error) => error,
            _ => panic!("unexpected refusal"),
        }),
    );
    assert_eq!(native["code"], response.completed().code);
    assert_eq!(
        native["data"]["scenario"],
        response.completed().data["scenario"]
    );
    assert_eq!(
        native["data"]["technicalDetail"],
        response.completed().data["technicalDetail"]
    );
    assert_eq!(native["data"], response.completed().data);
    assert_eq!(
        native["data"]["errorId"],
        response.completed().data["errorId"]
    );
    assert_eq!(native["message"], response.completed().message);
    assert_ne!(response.completed().code, 90_001);
}

#[test]
fn success_is_unchanged_and_serialization_failure_has_its_own_source_code() {
    struct Unserializable;
    impl Serialize for Unserializable {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("fixture serialization failure"))
        }
    }
    let failed = AppResponse::from_result(OutputLocale::ZhCn, Ok(Unserializable));
    assert_eq!(
        failed.completed().code,
        ErrorScope::named("responseSerialization")
            .descriptor()
            .code
            .get()
    );
    assert_eq!(
        failed.completed().data["sources"][0]["message"],
        "fixture serialization failure"
    );
    let success = AppResponse::from_result(OutputLocale::ZhCn, Ok(json!({"saved":true})));
    assert_eq!(success.completed().code, 0);
    assert_eq!(success.completed().data, json!({"saved":true}));
}

#[test]
fn startup_diagnostic_data_matches_native_error_response() {
    let mut failure = ErrorScope::named("projectPreparation")
        .source(std::io::Error::other("fixture project database cause"));
    failure.context = json!({"phase": "open", "version": 3});
    let mut diagnostics = Vec::new();

    crate::startup::push_diagnostic(
        &mut diagnostics,
        "project",
        "Project data could not be prepared",
        failure.clone(),
        ErrorScope::named("startupLoadFailed"),
    );

    let diagnostic = serde_json::to_value(&diagnostics[0]).unwrap();
    let response = AppResponse::failure(
        OutputLocale::EnUs,
        ErrorScope::named("startupLoadFailed").capture(failure.clone()),
    );
    let native = serde_json::to_value(&response).unwrap();
    assert_eq!(diagnostic["code"], native["code"]);
    assert_eq!(diagnostic["scenario"], "projectPreparation");
    assert_eq!(diagnostic["data"], native["data"]);
    assert_eq!(diagnostic["data"]["errorId"], failure.error_id().unwrap());
    assert_eq!(diagnostic["data"]["context"]["version"], 3);
    assert_eq!(
        diagnostic["data"]["sources"][0]["message"],
        "fixture project database cause"
    );
    assert_eq!(
        diagnostic["technicalDetail"],
        native["data"]["technicalDetail"]
    );
}

#[test]
fn text_cause_reaches_rejection_response_and_rehydration_without_reclassification() {
    let scoped = ErrorScope::named("projectPreparation").capture(
        ErrorInput::from("disk refused the write").context("Preparing the project failed"),
    );
    let native = serde_json::to_value(CommandError::Failure(scoped.clone())).unwrap();
    let response = serde_json::to_value(AppResponse::from_scoped_result::<(), _>(
        ErrorScope::named("startupLoadFailed"),
        OutputLocale::EnUs,
        Err(scoped.clone()),
    ))
    .unwrap();
    assert_eq!(native, response);
    assert_eq!(
        response["data"]["sources"][1]["message"],
        "disk refused the write"
    );
    assert_eq!(response["data"]["errorId"], scoped.error_id().unwrap());
    let recovered = error_from_response(&response).unwrap();
    assert_eq!(
        serde_json::to_value(AppResponse::failure(OutputLocale::EnUs, recovered)).unwrap(),
        response
    );

    let mut historical = response;
    historical["data"]
        .as_object_mut()
        .unwrap()
        .remove("errorId");
    let recovered = error_from_response(&historical).unwrap();
    assert!(recovered.error_id().is_none());
    assert_eq!(
        serde_json::to_value(AppResponse::failure(OutputLocale::EnUs, recovered)).unwrap(),
        historical
    );
}

#[test]
fn force_quit_admission_failure_uses_the_registered_transport_scope() {
    let coordinator = crate::control_plane::exit::ExitCoordinator::default();
    let reason = coordinator
        .authorize_force_quit("unobserved-request")
        .unwrap_err();
    let response = AppResponse::failure(
        OutputLocale::EnUs,
        transport_error(ErrorScope::named("force_quit_app"), reason),
    );
    assert_eq!(response.completed().code, 90113);
    assert_eq!(response.completed().data["scenario"], "force_quit_app");
    assert_eq!(
        response.completed().data["technicalDetail"],
        "force quit requires an attempted normal app exit"
    );
    assert!(response.completed().data["errorId"].is_string());
    assert!(coordinator.phase().unwrap().is_none());
}

#[test]
fn actual_admission_result_crosses_response_and_command_without_fault_identity() {
    let coordinator = crate::control_plane::exit::ExitCoordinator::default();
    coordinator.begin_update().unwrap();
    let refused = coordinator.admit(|| Ok(())).unwrap_err();
    let command = serde_json::to_value(CommandError::capture(
        ErrorScope::named("hostTaskAdmissionFailed"),
        refused.clone(),
    ))
    .unwrap();
    let response = serde_json::to_value(AppResponse::from_scoped_result::<(), _>(
        ErrorScope::named("hostTaskAdmissionFailed"),
        OutputLocale::EnUs,
        Err(refused),
    ))
    .unwrap();
    assert_eq!(
        command,
        json!({"kind":"notAdmitted", "reason":"applicationClosing"})
    );
    assert_eq!(response, command);
    assert!(error_from_response(&response).is_none());
    let source =
        ErrorScope::named("projectPreparation").message("application exit or update is pending");
    let expected = source.error_id().unwrap().to_owned();
    let real = serde_json::to_value(CommandError::capture(
        ErrorScope::named("hostTaskAdmissionFailed"),
        source,
    ))
    .unwrap();
    assert_eq!(real["data"]["errorId"], expected);
    assert_eq!(real["data"]["scenario"], "projectPreparation");
}
