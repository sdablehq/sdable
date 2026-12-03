#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    error::ErrorScope,
    runtime::{
        AttemptRuntimeBasis, AttemptServiceBinding, ProjectServiceConfiguration,
        ProjectServiceDefinition, ServiceBundleReference, ServiceFailureKind, ServiceId,
    },
    runtime_instance::RuntimePresentationKind,
};
use std::path::PathBuf;

fn binding() -> AttemptServiceBinding {
    let service = ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle: ServiceBundleReference {
                id: "web".into(),
                version: "2.0.0".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({}),
            depends_on_service_ids: Vec::new(),
            presentation: Some(RuntimePresentationKind::EmbeddedWeb),
            timeout_seconds: 5,
        },
    );
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("project:worker-test".to_string()),
        change_id: ChangeId::from("change:worker-test".to_string()),
        attempt_id: AttemptId::from("attempt:worker-test".to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![service.id.clone()],
        effective_services: vec![service.clone()],
        node_runtime_basis: Some("node:test".into()),
        digest: "basis:worker-test".into(),
        created_at_ms: 1,
    };
    AttemptServiceBinding::new(&basis, &service, PathBuf::from("workspace"))
}

#[test]
fn operation_diagnostic_and_returned_error_share_the_captured_identity() {
    let mut binding = binding();
    let original_phase = binding.phase.clone();
    let source = ErrorScope::named("previewServiceStartupFailed").message("service exited");
    let error_id = source.error_id().unwrap().to_owned();
    let mut published = None;

    let returned = finish_operation(
        &mut binding,
        Err(source.into()),
        ServiceFailureKind::ProcessExited,
        |binding| {
            published = Some(serde_json::to_value(binding).map_err(ErrorInput::from)?);
            Ok(())
        },
    )
    .unwrap_err();

    assert_eq!(binding.state, ServiceRuntimeState::Failed);
    assert_eq!(binding.phase, original_phase);
    assert_eq!(
        binding.diagnostic.as_ref().unwrap()["data"]["errorId"],
        error_id
    );
    assert_eq!(
        binding
            .preview
            .as_ref()
            .unwrap()
            .diagnostic
            .as_ref()
            .unwrap()["data"]["errorId"],
        error_id
    );
    let persisted = published.unwrap();
    let restored = crate::response::error_from_response(&persisted["diagnostic"]).unwrap();
    assert_eq!(restored.error_id(), Some(error_id.as_str()));
    let returned = ErrorScope::named("previewServiceStartupFailed").capture(returned);
    assert_eq!(returned.error_id(), Some(error_id.as_str()));
}

#[test]
fn publish_failure_keeps_operation_primary_and_adds_independent_handling_identity() {
    let mut binding = binding();
    let source = ErrorScope::named("previewServiceStartupFailed").message("service exited");
    let primary_id = source.error_id().unwrap().to_owned();

    let returned = finish_operation(
        &mut binding,
        Err(source.into()),
        ServiceFailureKind::ProcessExited,
        |_| Err("binding publication denied".into()),
    )
    .unwrap_err();

    let projected = ErrorScope::named("previewServiceStartupFailed").capture(returned);
    let diagnostic = projected.diagnostic_data();
    assert_eq!(diagnostic["errorId"], primary_id);
    assert_eq!(diagnostic["handlingErrors"].as_array().unwrap().len(), 1);
    let handling_id = diagnostic["handlingErrors"][0]["data"]["errorId"]
        .as_str()
        .unwrap();
    assert_ne!(handling_id, primary_id);
    assert_eq!(
        binding.diagnostic.as_ref().unwrap()["data"]["errorId"],
        primary_id
    );
}

#[test]
fn successful_operation_publish_failure_is_reported_and_a_later_publish_recovers() {
    let mut binding = binding();
    let failed_publish = finish_operation(
        &mut binding,
        Ok(()),
        ServiceFailureKind::ProcessExited,
        |_| Err("binding publication denied".into()),
    )
    .unwrap_err();
    let projected = ErrorScope::named("errorHandlingFailed").capture(failed_publish);
    assert_eq!(
        projected.diagnostic_data()["handlingErrors"],
        serde_json::json!([])
    );
    assert_eq!(projected.technical_detail, "binding publication denied");

    let mut published = None;
    finish_operation(
        &mut binding,
        Ok(()),
        ServiceFailureKind::ProcessExited,
        |binding| {
            published = Some(serde_json::to_value(binding).map_err(ErrorInput::from)?);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(binding.state, ServiceRuntimeState::Stopped);
    assert!(binding.diagnostic.is_none());
    assert_eq!(published.unwrap()["state"], "stopped");
}

#[test]
fn worker_uses_shared_materials_and_project_resources() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared installation");
    let project = root.path().join("project/resources/runtime");
    let (installed, node, mut binding, service) = crate::service_bundle::tests::fixture(&shared);
    binding.orchestration_directory = Some(project.join("tilt/generation"));
    fs::create_dir_all(binding.orchestration_directory.as_ref().unwrap()).unwrap();
    let config = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    let providers =
        provider_registry(&project, Some(installed.installation_root()), &config).unwrap();

    let started = providers
        .start_blocking(&binding, &service, &serde_json::json!([]), &node)
        .unwrap();
    assert_eq!(started.state, ServiceRuntimeState::Ready);
    let run = crate::service_bundle::run_directory(&project, &binding);
    assert!(run.join("service.json").is_file());
    assert!(run.join("resource-owner.json").is_file());
    assert!(!project.join("bundles").exists());
    assert!(!shared.join("attempts").exists());

    fs::remove_dir_all(installed.installation_root()).unwrap();
    providers.stop(&binding).unwrap();
    assert_eq!(
        crate::resource_owner::inspect(&run).unwrap().unwrap().phase,
        crate::resource_owner::ResourcePhase::Stopped
    );
}

#[test]
fn worker_rejects_missing_material_location_and_frozen_reference_mismatch() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    let project = root.path().join("project/runtime");
    let (installed, _, _, service) = crate::service_bundle::tests::fixture(&shared);
    let config = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    assert!(provider_registry(&project, None, &config).is_err());
    assert!(provider_registry(&project, Some(Path::new("relative/bundles")), &config).is_err());

    let wrong = provider_registry(&project, Some(&project.join("bundles")), &config).unwrap();
    assert!(wrong.bundles().service_entry(&service.bundle).is_err());
    let correct =
        provider_registry(&project, Some(installed.installation_root()), &config).unwrap();
    let mut mismatched = service.bundle.clone();
    mismatched.digest = "b".repeat(64);
    assert!(correct.bundles().service_entry(&mismatched).is_err());
    assert!(correct.bundles().service_entry(&service.bundle).is_ok());
}
