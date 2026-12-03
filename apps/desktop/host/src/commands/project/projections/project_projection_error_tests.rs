#![cfg(test)]
use super::*;
use crate::response::CommandError;
use sdable_core::error::ErrorScope;
use sdable_core::session::{SessionError, SessionId};

type Factory = fn(ErrorInput) -> CommandError;

fn factories() -> [(&'static str, Factory); 2] {
    [
        ("get_project_projection", |error| {
            project_read_result::<()>(Err(error)).unwrap_err()
        }),
        ("query_changes", |error| {
            super::super::change_query::count_read_result::<()>(Err(error)).unwrap_err()
        }),
    ]
}

#[test]
fn unclassified_dependency_failure_uses_declared_owner_and_stable_transport() {
    for (scope, factory) in factories() {
        let error = factory(ErrorInput::message(String::from(
            "fixture dependency read failed",
        )));
        let native = serde_json::to_value(&error).unwrap();
        assert_eq!(
            native["code"],
            ErrorScope::named(scope).descriptor().code.get()
        );
        assert_eq!(native["data"]["scenario"], scope);
        assert!(
            error
                .failure()
                .technical_detail
                .contains("fixture dependency read failed")
        );
        assert!(
            native["data"]["errorId"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
        );
        assert_eq!(serde_json::to_value(&error).unwrap(), native);
    }
}

#[test]
fn session_dependency_failure_keeps_its_original_typed_source() {
    for (scope, factory) in factories() {
        let session = SessionId::from("fixture:missing-session".to_owned());
        let error = factory(ErrorInput::source(SessionError::SessionNotFound(
            session.clone(),
        )));
        assert_eq!(
            error.failure().code,
            ErrorScope::named(scope).descriptor().code
        );
        let source = std::error::Error::source(error.failure()).unwrap();
        assert!(
            matches!(source.downcast_ref::<SessionError>(), Some(SessionError::SessionNotFound(id)) if id == &session)
        );
        let native = serde_json::to_value(&error).unwrap();
        assert!(
            native["data"]["technicalDetail"]
                .as_str()
                .unwrap()
                .contains(session.as_str())
        );
    }
}

#[test]
fn session_cause_with_existing_identity_keeps_primary_code_and_occurrence() {
    for (_, factory) in factories() {
        let primary =
            ErrorScope::named("projectPreparation").message("fixture project storage cause");
        let expected_code = primary.code;
        let expected_id = primary.error_id().unwrap().to_owned();
        let error = factory(ErrorInput::source(
            SessionError::Persistence("fixture Session read failed".into()).with_cause(primary),
        ));
        assert_eq!(error.failure().code, expected_code);
        assert_eq!(error.failure().error_id(), Some(expected_id.as_str()));
        let native = serde_json::to_value(&error).unwrap();
        assert_eq!(native["data"]["scenario"], "projectPreparation");
        assert_eq!(native["data"]["errorId"], expected_id);
        assert_eq!(
            error.failure().technical_detail,
            "fixture project storage cause"
        );
    }
}
