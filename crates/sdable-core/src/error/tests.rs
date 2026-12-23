#![cfg(test)]
use super::*;
use crate::diagnostics::ErrorCode;
use serde_json::json;
use std::collections::BTreeSet;
use std::{collections::BTreeMap, error::Error};

#[test]
fn catalog_codes_are_unique_localized_and_domain_owned() {
    let mut codes = BTreeSet::new();
    let domains = BTreeMap::from([
        ("project", 2),
        ("session", 3),
        ("change", 4),
        ("preview", 5),
        ("behavior", 6),
        ("evidence", 7),
        ("acceptance", 8),
        ("system", 9),
    ]);
    for (key, entry) in catalog() {
        assert!(codes.insert(entry.code), "duplicate code: {key}");
        assert_eq!(entry.code.domain(), domains[entry.domain.as_str()], "{key}");
        assert!(!entry.scenario.is_empty());
        for locale in ["zh-CN", "en-US"] {
            assert!(!entry.message[locale].is_empty(), "{key}");
        }
    }
}

#[test]
fn initiative_progress_read_failure_keeps_its_declared_scope() {
    let scope = ErrorScope::named("read_initiative_confirmation_progress");
    let error = scope.capture(ErrorInput::message(
        "The initiative candidate version is unavailable",
    ));
    assert_eq!(error.code, ErrorCode::new(40_143));
    assert_eq!(
        scope.descriptor().message["zh-CN"],
        "读取专项创建进度失败。"
    );
    assert_eq!(
        scope.descriptor().message["en-US"],
        "Reading initiative creation progress failed."
    );
}

#[test]
fn identical_dependency_messages_keep_distinct_operation_identity() {
    let first = ErrorScope::named("install_preview_bundle").message("connection closed");
    let second = ErrorScope::named("install_agent_connector").message("connection closed");
    assert_ne!(first.code, second.code);
    assert_eq!(first.technical_detail, second.technical_detail);
    assert_eq!(first.diagnostic_data()["module"], "preview");
    assert_eq!(second.diagnostic_data()["module"], "session");
}

#[test]
fn cleanup_conflict_diagnostic_keeps_typed_request_and_attempt_context() {
    let error = ScopedError::from(crate::authority::AuthorityError::CleanupConflict {
        request: crate::authority::cleanup::CleanupRequestIdentity {
            project_id: crate::ProjectId::from("project:cleanup".to_string()),
            change_id: crate::authority::ChangeId::from("change:cleanup".to_string()),
            expected_revision: 7,
            request_key: "cleanup:request".into(),
            kind: crate::authority::cleanup::CleanupKind::Delete,
        },
        attempt: crate::authority::cleanup::CleanupConflictAttempt::OrdinaryMutation(
            crate::authority::cleanup::OrdinaryMutationOperation::Update,
        ),
        diagnostic: "cleanup is pending".into(),
    });
    let data = error.diagnostic_data();
    assert_eq!(data["context"]["request"]["projectId"], "project:cleanup");
    assert_eq!(data["context"]["request"]["changeId"], "change:cleanup");
    assert_eq!(data["context"]["request"]["expectedRevision"], 7);
    assert_eq!(data["context"]["request"]["kind"], "delete");
    assert_eq!(data["context"]["attempt"]["class"], "ordinaryMutation");
    assert_eq!(data["context"]["attempt"]["operation"], "update");
}

#[test]
fn cross_module_context_preserves_source_code_and_rust_source() {
    let inner = ErrorScope::named("previewIntegrationWorkspace").source(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "workspace denied",
    ));
    let outer = ErrorScope::named("approve_and_run_change").capture(inner);
    assert_eq!(
        outer.code,
        ErrorScope::named("previewIntegrationWorkspace")
            .descriptor()
            .code
    );
    assert_eq!(
        outer
            .source()
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap()
            .kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let data = outer.diagnostic_data();
    assert_eq!(data["scenario"], "integration.workspace");
    assert_eq!(data["scopes"][1]["scenario"], "approve_and_run_change");
    assert_eq!(data["sources"][0]["message"], "workspace denied");
}

#[test]
fn registry_source_failures_remain_distinct_and_preserve_failed_write_invariants() {
    let root = tempfile::tempdir().unwrap();
    let registry = crate::ProjectRegistry::default();
    let original = serde_json::to_value(&registry).unwrap();
    let missing =
        crate::inspect_project_intake_source(&registry, &root.path().join("missing")).unwrap_err();
    let missing = ErrorScope::named("inspect_project_intake").capture(ScopedError::from(missing));
    assert_eq!(
        missing.code,
        ErrorScope::named("projectSourceMissing").descriptor().code
    );
    std::fs::write(root.path().join("file"), "unchanged").unwrap();
    let file =
        crate::inspect_project_intake_source(&registry, &root.path().join("file")).unwrap_err();
    let file = ErrorScope::named("register_project").capture(ScopedError::from(file));
    assert_ne!(missing.code, file.code);
    assert!(
        file.source()
            .unwrap()
            .downcast_ref::<crate::RegistryError>()
            .is_some()
    );
    assert_eq!(serde_json::to_value(&registry).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(root.path().join("file")).unwrap(),
        "unchanged"
    );
    std::fs::create_dir(root.path().join("missing")).unwrap();
    assert!(crate::inspect_project_intake_source(&registry, &root.path().join("missing")).is_ok());
}

#[test]
fn source_wrappers_context_collisions_and_handling_failures_do_not_change_identity() {
    for context in [
        json!(null),
        json!(7),
        json!([1, 2]),
        json!({"module":"user", "sources":[1], "technicalDetail":"user detail"}),
    ] {
        let mut primary = ScopedError::from(crate::authority::AuthorityError::StaleRevision {
            expected: 1,
            actual: 2,
        });
        primary.context = context.clone();
        let wrapper = std::io::Error::other(primary);
        let mut error = ErrorScope::named("resume_change_execution").source(wrapper);
        error.handling_failed(ErrorScope::named("errorHandlingFailed").message("disk full"));
        assert_eq!(error.code.get(), 40001);
        let data = error.diagnostic_data();
        assert_eq!(data["context"], context);
        assert_eq!(data["module"], "change");
        assert_eq!(data["handlingErrors"][0]["code"], 90508);
        assert!(error.technical_detail.contains("stale revision"));
    }
}

crate::module_failure!(TestChangeFailure, "changeStartupFailed");
crate::module_failure!(TestSessionFailure, "agentTurnFailed");

#[test]
fn declared_module_adapters_inherit_strings_but_never_reclassify_typed_causes() {
    let change = TestChangeFailure::from("same text");
    let session = TestSessionFailure::from("same text");
    assert_ne!(change.0.code, session.0.code);
    let typed = TestSessionFailure::from(crate::authority::AuthorityError::StaleRevision {
        expected: 1,
        actual: 2,
    });
    let outer = TestChangeFailure::from(typed.0);
    assert_eq!(outer.0.code.get(), 40001);
    assert_eq!(
        outer.0.diagnostic_data()["scopes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        outer.0.diagnostic_data()["scopes"][2]["scenario"],
        "changeStartupFailed"
    );
    assert_eq!(
        outer.0.diagnostic_data()["context"],
        json!({"expected":1,"actual":2})
    );
}

#[test]
fn update_rejection_scopes_preserve_operation_identity_without_panicking() {
    for (operation, code) in [
        ("cancel_app_update_confirmation", 90114),
        ("restart_after_uncertain_install", 90115),
    ] {
        let error = ErrorScope::named(operation).message("admission rejected");
        assert_eq!(error.code.get(), code);
        let data = error.diagnostic_data();
        assert_eq!(data["scenario"], operation);
        assert!(error.technical_detail.contains("admission rejected"));
    }
}

#[test]
fn unclassified_source_crosses_context_module_and_command_without_becoming_text() {
    let input = ErrorInput::from(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "settings denied",
    ))
    .context("Reading application settings failed");
    let native = input.find_source::<std::io::Error>().unwrap();
    assert_eq!(native.kind(), std::io::ErrorKind::PermissionDenied);
    let module = TestChangeFailure::from(input);
    let outer = ErrorScope::named("resume_change_execution").capture(ErrorInput::from(module));
    assert_eq!(
        outer.code,
        ErrorScope::named("changeStartupFailed").descriptor().code
    );
    assert!(
        outer.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"] == "settings denied")
    );
    assert!(
        ErrorInput::from(outer)
            .find_source::<std::io::Error>()
            .is_some()
    );
}

#[test]
fn secondary_failures_do_not_replace_primary_identity_context_or_source() {
    let primary = ScopedError::from(crate::authority::AuthorityError::StaleRevision {
        expected: 1,
        actual: 2,
    });
    let mut first = ErrorScope::named("agentTurnFailed").capture(ErrorInput::combined(
        "Turn and cleanup failed",
        vec![
            primary.into(),
            ErrorInput::from(std::io::Error::other("cleanup denied")),
        ],
    ));
    first.handling_failed(ErrorScope::named("errorHandlingFailed").message("report failed"));
    let outer = ErrorScope::named("resume_change_execution")
        .capture(ErrorInput::from(first).context("Dispatch failed"));
    let data = outer.diagnostic_data();
    assert_eq!(outer.code.get(), 40001);
    assert_eq!(data["context"], json!({"expected":1,"actual":2}));
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 2);
    assert_eq!(
        data["handlingErrors"][0]["data"]["technicalDetail"],
        "cleanup denied"
    );
    assert_eq!(
        data["handlingErrors"][1]["data"]["technicalDetail"],
        "report failed"
    );
    assert!(
        ErrorInput::from(outer)
            .find_source::<crate::authority::AuthorityError>()
            .is_some()
    );
}

#[test]
fn occurrence_identity_is_created_once_and_survives_clone_scope_and_context() {
    let root = ErrorScope::named("previewIntegrationProtocol").message("same failure");
    let root_id = root.error_id().unwrap().to_string();
    assert!(!root_id.is_empty());
    assert_eq!(root.clone().error_id(), Some(root_id.as_str()));

    let propagated = ErrorScope::named("inspect_tauri_preview_integration").capture(root.clone());
    assert_eq!(propagated.error_id(), Some(root_id.as_str()));

    let contextual = ErrorScope::named("inspect_tauri_preview_integration")
        .capture(ErrorInput::from(root).context("Inspecting Preview failed"));
    assert_eq!(contextual.error_id(), Some(root_id.as_str()));
    let sources = contextual.diagnostic_data()["sources"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(sources[0]["message"], "Inspecting Preview failed");
    assert_eq!(sources[1]["errorId"], root_id);
    assert_eq!(
        sources.len(),
        2,
        "transparent carriers are not causal nodes"
    );
}

#[test]
fn identical_new_failures_and_real_handling_failures_have_distinct_identity() {
    let first = ErrorScope::named("agentTurnFailed").message("same text");
    let second = ErrorScope::named("agentTurnFailed").message("same text");
    assert_ne!(first.error_id(), second.error_id());

    let mut primary = first.clone();
    primary.handling_failed(first);
    assert!(
        primary.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    primary.handling_failed(second.clone());
    let data = primary.diagnostic_data();
    assert_eq!(
        data["handlingErrors"][0]["data"]["errorId"],
        second.error_id().unwrap()
    );
}

#[test]
fn repeated_primary_observation_keeps_new_nested_handling_evidence() {
    let mut primary = ErrorScope::named("agentTurnFailed").message("turn failed");
    let mut observation = primary.clone();
    let cleanup = ErrorScope::named("errorHandlingFailed").message("cleanup failed");
    let cleanup_id = cleanup.error_id().unwrap().to_owned();
    observation.handling_failed(cleanup);

    primary.handling_failed(observation);
    let handling = primary.diagnostic_data()["handlingErrors"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(handling.len(), 1);
    assert_eq!(handling[0]["data"]["errorId"], cleanup_id);
}

#[test]
fn text_leaf_survives_context_capture_and_diagnostic_rehydration() {
    let input = ErrorInput::from("connection is still closing")
        .context("Stopping the connection failed")
        .context("Project shutdown failed");
    let error = ErrorScope::named("agentTurnFailed").capture(input);
    let data = error.diagnostic_data();
    let messages: Vec<_> = data["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        messages,
        [
            "Project shutdown failed",
            "Stopping the connection failed",
            "connection is still closing"
        ]
    );
    let recovered =
        ScopedError::from_diagnostics(error.code, data.clone(), &error.technical_detail);
    assert_eq!(recovered.diagnostic_data(), data);
    assert_eq!(recovered.error_id(), error.error_id());
    let mut source = recovered.source();
    let mut leaf = None;
    while let Some(node) = source {
        leaf = Some(node.to_string());
        source = node.source();
    }
    assert_eq!(leaf.as_deref(), Some("connection is still closing"));
}

#[test]
fn native_leaf_and_text_leaf_share_traversal_without_erasing_native_type() {
    let native = ErrorInput::source(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "access refused",
    ));
    assert!(native.as_message().is_none());
    let text = ErrorInput::from("access refused");
    assert_eq!(text.as_message(), Some("access refused"));
    for input in [text, native.clone()] {
        let error =
            ErrorScope::named("projectPreparation").capture(input.context("Opening data failed"));
        let data = error.diagnostic_data();
        assert_eq!(data["sources"][0]["message"], "Opening data failed");
        assert_eq!(data["sources"][1]["message"], "access refused");
        assert_eq!(
            data["sources"].as_array().unwrap().last().unwrap()["message"],
            "access refused"
        );
    }
    let error = crate::project_storage::ProjectStorageError::invalid_input(native);
    assert_eq!(
        ErrorInput::from(error)
            .find_source::<std::io::Error>()
            .unwrap()
            .kind(),
        std::io::ErrorKind::PermissionDenied
    );
}

#[test]
fn combined_text_failures_keep_cause_and_handling_relationships_separate() {
    let input = ErrorInput::combined(
        "Work and cleanup failed",
        vec![
            ErrorInput::from("write refused").context("Writing failed"),
            ErrorInput::from("release refused").context("Releasing failed"),
        ],
    );
    assert_eq!(
        input.as_error().to_string(),
        "Work and cleanup failed: Writing failed"
    );
    let error = ErrorScope::named("agentTurnFailed").capture(input);
    let data = error.diagnostic_data();
    assert_eq!(data["sources"][2]["message"], "write refused");
    assert_eq!(
        data["handlingErrors"][0]["data"]["sources"][1]["message"],
        "release refused"
    );
    assert_ne!(
        data["errorId"],
        data["handlingErrors"][0]["data"]["errorId"]
    );
    let empty = ErrorScope::named("agentTurnFailed")
        .capture(ErrorInput::combined("No work completed", vec![]));
    assert_eq!(empty.technical_detail, "No work completed");
    assert!(
        empty.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn generic_causal_wrapper_keeps_classified_identity_and_context() {
    let root = ErrorScope::named("previewIntegrationProtocol").message("Invalid provider response");
    let id = root.error_id().unwrap().to_owned();
    let native = std::io::Error::other(root.clone());
    let outer = ErrorScope::named("agentTurnFailed")
        .capture(ErrorInput::source(native).context("Reading the provider failed"));
    assert_eq!(outer.error_id(), Some(id.as_str()));
    assert_eq!(outer.code, root.code);
    assert!(
        ErrorInput::from(outer.clone())
            .find_source::<std::io::Error>()
            .is_some()
    );
    assert!(
        outer.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node["errorId"] == id)
    );
}

#[test]
fn orchestration_queue_command_scopes_are_declared_and_capture_plain_failures() {
    for (scope, code) in [
        ("get_orchestration_queue", 40606),
        ("rebuild_orchestration_queue", 40608),
        ("move_orchestration_queue_object", 40609),
        ("advance_orchestration_object", 40610),
    ] {
        let captured = ErrorScope::named(scope)
            .capture(crate::error::ErrorInput::message("queue operation failed"));
        assert_eq!(captured.code.get(), code, "{scope}");
    }
}
