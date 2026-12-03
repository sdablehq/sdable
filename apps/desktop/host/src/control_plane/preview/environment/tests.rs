#![cfg(test)]
use super::*;
use sdable_core::{
    authority::ChangeId,
    error::ErrorScope,
    runtime::{
        AttemptRuntimeBasis, ChangeRuntimeSelection, ProjectServiceConfiguration,
        ProjectServiceDefinition, ServiceBundleReference,
    },
    runtime_instance::RuntimePresentationKind,
};
use serde_json::json;

fn configured_runtime(
    presentation: Option<RuntimePresentationKind>,
) -> (
    RuntimeStore,
    ProjectId,
    ChangeId,
    AttemptId,
    ProjectServiceDefinition,
) {
    let project = ProjectId::from("preview-project".to_string());
    let change = ChangeId::from("preview-change".to_string());
    let attempt = AttemptId::from("preview-attempt".to_string());
    let mut runtime = RuntimeStore::default();
    let service = runtime
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: "Configured Service".into(),
                bundle: ServiceBundleReference {
                    id: "web".into(),
                    version: "1".into(),
                    digest: "a".repeat(64),
                },
                configuration: json!({}),
                depends_on_service_ids: Vec::new(),
                presentation,
                timeout_seconds: 30,
            },
        )
        .unwrap();
    runtime
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![service.id.clone()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    (runtime, project, change, attempt, service)
}

fn freeze(
    runtime: &mut RuntimeStore,
    project: &ProjectId,
    change: &ChangeId,
    attempt: &AttemptId,
) -> AttemptRuntimeBasis {
    runtime
        .create_runtime_basis(project, change, attempt.clone(), Some("node".into()), 1)
        .unwrap()
}

fn no_browser_read(_: &AttemptServiceBinding) -> Result<Option<serde_json::Value>, ErrorInput> {
    panic!("A non-Web or not-ready Service must not read browser observations")
}

fn browser_frame() -> serde_json::Value {
    json!({
        "pageId": "current-page", "viewRevision": 1,
        "frame": {"data": "recorded frame", "mimeType": "image/jpeg", "sequence": 1, "timestamp": 1}
    })
}

#[test]
fn project_catalog_does_not_fill_explicit_empty_change_or_frozen_attempt() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let mut selection = runtime.selection(&change).unwrap();
    selection.selected_service_ids.clear();
    runtime.set_selection(selection.clone()).unwrap();

    let resolved = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(resolved.project_services.as_ref().unwrap().len(), 1);
    assert_eq!(
        resolved.project_services.as_ref().unwrap()[0].service_id,
        service.id
    );
    assert_eq!(
        resolved.availability,
        ReviewPreviewAvailability::Unavailable
    );
    assert!(resolved.services.is_empty());
    let selected = resolved.selection.as_ref().unwrap();
    assert_eq!(selected.source, ReviewPreviewSelectionSource::Resolved);
    assert!(selected.selected_service_ids.is_empty());
    assert!(selected.effective_services.is_empty());
    assert_eq!(selected.basis_digest, None);

    let basis = runtime
        .create_runtime_basis(&project, &change, attempt.clone(), None, 1)
        .unwrap();
    assert!(basis.effective_services.is_empty());
    runtime
        .set_default_service_ids(&project, vec![service.id.clone()])
        .unwrap();
    for inherit_project_defaults in [false, true] {
        selection.inherit_project_defaults = inherit_project_defaults;
        selection.selected_service_ids = if inherit_project_defaults {
            Vec::new()
        } else {
            vec![service.id.clone()]
        };
        selection.revision += 1;
        runtime.set_selection(selection.clone()).unwrap();
        let frozen = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
        assert_eq!(frozen.project_services.as_ref().unwrap().len(), 1);
        assert_eq!(frozen.availability, ReviewPreviewAvailability::Unavailable);
        assert!(frozen.services.is_empty());
        let selected = frozen.selection.as_ref().unwrap();
        assert_eq!(selected.source, ReviewPreviewSelectionSource::Frozen);
        assert!(selected.selected_service_ids.is_empty());
        assert!(selected.effective_services.is_empty());
        assert_eq!(
            selected.basis_digest.as_deref(),
            Some(basis.digest.as_str())
        );
    }
}

#[test]
fn inherited_defaults_without_current_qualification_remain_unknown() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    runtime
        .set_default_service_ids(&project, vec![service.id.clone()])
        .unwrap();
    let mut selection = runtime.selection(&change).unwrap();
    selection.inherit_project_defaults = true;
    selection.selected_service_ids.clear();
    runtime.set_selection(selection).unwrap();

    let before = serde_json::to_value(&runtime).unwrap();
    for attempt in [None, Some(&attempt)] {
        let unknown = from_runtime(&runtime, &project, &change, attempt, no_browser_read);
        assert_eq!(unknown.availability, ReviewPreviewAvailability::Unknown);
        assert!(unknown.selection.is_none());
        assert!(unknown.services.is_empty());
        let configured = unknown.project_services.as_ref().unwrap();
        assert_eq!(configured.len(), 1);
        assert_eq!(configured[0].service_id, service.id);
    }
    assert_eq!(serde_json::to_value(&runtime).unwrap(), before);

    runtime
        .set_default_service_ids(&project, Vec::new())
        .unwrap();
    let empty = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(empty.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(
        empty.selection.as_ref().unwrap().source,
        ReviewPreviewSelectionSource::Resolved
    );
    assert!(empty.selection.unwrap().effective_services.is_empty());
}

#[test]
fn explicit_selection_projects_only_selected_service_and_its_dependency() {
    let (mut runtime, project, change, attempt, dependency) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let dependent = runtime
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                name: "Dependent".into(),
                depends_on_service_ids: vec![dependency.id.clone()],
                ..dependency.configuration.clone()
            },
        )
        .unwrap();
    let unrelated = runtime
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                name: "Unrelated".into(),
                ..dependency.configuration.clone()
            },
        )
        .unwrap();
    runtime
        .set_default_service_ids(&project, vec![unrelated.id.clone()])
        .unwrap();
    let mut selection = runtime.selection(&change).unwrap();
    selection.selected_service_ids = vec![dependent.id.clone()];
    runtime.set_selection(selection).unwrap();

    let context = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(context.project_services.as_ref().unwrap().len(), 3);
    let selected = context.selection.as_ref().unwrap();
    assert_eq!(selected.selected_service_ids, vec![dependent.id.clone()]);
    let ids = selected
        .effective_services
        .iter()
        .map(|service| service.service_id.clone())
        .collect::<Vec<_>>();
    assert_eq!(ids, vec![dependency.id.clone(), dependent.id.clone()]);
    assert_eq!(context.services.len(), 2);
    assert!(!ids.contains(&unrelated.id));
}

#[test]
fn mismatched_change_or_project_scope_never_reads_binding() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = ServiceRuntimeState::Ready;
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding);

    let other_change = ChangeId::from("other-change".to_string());
    let mismatched = from_runtime(
        &runtime,
        &project,
        &other_change,
        Some(&attempt),
        no_browser_read,
    );
    assert_eq!(mismatched.availability, ReviewPreviewAvailability::Unknown);
    assert!(
        mismatched
            .reason
            .as_deref()
            .is_some_and(|reason| !reason.trim().is_empty())
    );
    assert!(mismatched.selection.is_none());
    assert!(mismatched.services.is_empty());
    assert_eq!(mismatched.project_services.as_ref().unwrap().len(), 1);

    let other_project = ProjectId::from("other-project".to_string());
    let mismatched = from_runtime(
        &runtime,
        &other_project,
        &change,
        Some(&attempt),
        no_browser_read,
    );
    assert_eq!(mismatched.availability, ReviewPreviewAvailability::Unknown);
    assert!(
        mismatched
            .reason
            .as_deref()
            .is_some_and(|reason| !reason.trim().is_empty())
    );
    assert!(mismatched.selection.is_none());
    assert!(mismatched.services.is_empty());
}

#[test]
fn binding_change_scope_mismatch_cannot_supply_preview_observation() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.change_id = ChangeId::from("other-change".to_string());
    binding.state = ServiceRuntimeState::Ready;
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding);

    let context = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(context.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(context.services[0].state, None);
    assert_eq!(
        context.selection.unwrap().source,
        ReviewPreviewSelectionSource::Frozen
    );
}

#[test]
fn unfrozen_change_selection_from_another_project_remains_unknown() {
    let (mut runtime, project, change, attempt, _) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let mut selection = runtime.selection(&change).unwrap();
    selection.project_id = ProjectId::from("other-project".to_string());
    selection.selected_service_ids.clear();
    runtime.set_selection(selection).unwrap();

    for attempt in [None, Some(&attempt)] {
        let context = from_runtime(&runtime, &project, &change, attempt, no_browser_read);
        assert_eq!(context.availability, ReviewPreviewAvailability::Unknown);
        assert!(context.selection.is_none());
        assert!(context.services.is_empty());
        assert_eq!(context.project_services.as_ref().unwrap().len(), 1);
        assert!(
            context
                .reason
                .as_deref()
                .is_some_and(|reason| !reason.trim().is_empty())
        );
    }
}

#[test]
fn missing_instance_does_not_erase_configured_preview_capability() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let before = serde_json::to_value(&runtime).unwrap();
    let unbound = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(unbound.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(unbound.services[0].service_id, service.id);
    assert_eq!(unbound.services[0].presentation, service.presentation);
    assert_eq!(unbound.services[0].state, None);
    assert_eq!(serde_json::to_value(&runtime).unwrap(), before);

    freeze(&mut runtime, &project, &change, &attempt);
    let not_running = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(not_running.availability, ReviewPreviewAvailability::Unknown);
    assert!(
        not_running
            .reason
            .unwrap()
            .contains("not recorded as running")
    );
    assert_eq!(not_running.services[0].state, None);
}

#[test]
fn no_preview_configuration_is_known_unavailable_and_frozen_attempt_wins() {
    let (mut runtime, project, change, attempt, service) = configured_runtime(None);
    let context = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(context.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(context.services[0].presentation, None);

    freeze(&mut runtime, &project, &change, &attempt);
    let mut current = service.configuration.clone();
    current.presentation = Some(RuntimePresentationKind::EmbeddedWeb);
    runtime
        .update_service_configuration(project.clone(), service.id, current, service.revision)
        .unwrap();
    let frozen = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(frozen.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(frozen.services[0].presentation, None);
    assert_eq!(
        from_runtime(&runtime, &project, &change, None, no_browser_read).availability,
        ReviewPreviewAvailability::Unknown
    );
}

#[test]
fn ready_failed_stopped_and_recovered_facts_keep_their_distinct_meaning() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::NativeWindow));
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = ServiceRuntimeState::Ready;
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding.clone());
    let ready = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(ready.availability, ReviewPreviewAvailability::Available);

    let diagnostic = json!({"code":50500,"data":{"errorId":"preview-owner-error"}});
    let preview = binding.preview.as_mut().unwrap();
    preview.state = AttemptPreviewStatus::Failed;
    preview.error = Some("Native Preview permission is unavailable".into());
    preview.diagnostic = Some(diagnostic.clone());
    let error = preview.error.clone();
    runtime.put_binding(binding.clone());
    let failed = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(failed.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(failed.reason, error);
    assert_eq!(failed.diagnostic, Some(diagnostic.clone()));
    assert_eq!(failed.services[0].diagnostic, Some(diagnostic));

    binding.state = ServiceRuntimeState::Stopped;
    runtime.put_binding(binding.clone());
    let stopped = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(stopped.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(
        stopped.services[0].state,
        Some(ServiceRuntimeState::Stopped)
    );
    assert!(stopped.reason.unwrap().contains("not recorded as running"));

    binding.state = ServiceRuntimeState::Ready;
    let preview = binding.preview.as_mut().unwrap();
    preview.state = AttemptPreviewStatus::Ready;
    preview.error = None;
    preview.diagnostic = None;
    runtime.put_binding(binding);
    let recovered = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(recovered.availability, ReviewPreviewAvailability::Available);
    assert_eq!(recovered.services[0].diagnostic, None);
    assert_eq!(failed.availability, ReviewPreviewAvailability::Unavailable);
}

#[test]
fn one_ready_preview_does_not_make_other_preparing_previews_available() {
    let (mut runtime, project, change, attempt, ready_service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let preparing_service = runtime
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                name: "Preparing Preview Service".into(),
                ..ready_service.configuration.clone()
            },
        )
        .unwrap();
    runtime
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![ready_service.id.clone(), preparing_service.id.clone()],
            revision: 2,
            updated_at_ms: 2,
        })
        .unwrap();
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    for (service, preview_state) in [
        (&ready_service, AttemptPreviewStatus::Ready),
        (&preparing_service, AttemptPreviewStatus::Preparing),
    ] {
        let mut binding = AttemptServiceBinding::new(&basis, service, "workspace".into());
        binding.state = ServiceRuntimeState::Ready;
        binding.preview.as_mut().unwrap().state = preview_state;
        runtime.put_binding(binding);
    }

    let context = from_runtime(&runtime, &project, &change, Some(&attempt), |binding| {
        assert_eq!(binding.service_id, ready_service.id);
        Ok(Some(browser_frame()))
    });
    assert_eq!(context.availability, ReviewPreviewAvailability::Available);
    assert_eq!(context.services.len(), 2);
    for (service_id, expected_availability) in [
        (&ready_service.id, ReviewPreviewAvailability::Available),
        (&preparing_service.id, ReviewPreviewAvailability::Unknown),
    ] {
        let service = context
            .services
            .iter()
            .find(|service| &service.service_id == service_id)
            .unwrap();
        assert_eq!(service.state, Some(ServiceRuntimeState::Ready));
        assert_eq!(service.availability, expected_availability);
    }

    let mut binding = runtime.binding(&attempt, &preparing_service.id).unwrap();
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding);
    let browser_failure =
        ErrorScope::named("previewIntegrationProtocol").message("Preview current Page closed");
    let mixed = from_runtime(&runtime, &project, &change, Some(&attempt), |binding| {
        if binding.service_id == ready_service.id {
            Ok(Some(browser_frame()))
        } else {
            Err(browser_failure.clone().into())
        }
    });
    assert_eq!(mixed.availability, ReviewPreviewAvailability::Available);
    let failed = mixed
        .services
        .iter()
        .find(|service| service.service_id == preparing_service.id)
        .unwrap();
    assert_eq!(failed.state, Some(ServiceRuntimeState::Ready));
    assert_eq!(failed.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(
        failed.diagnostic.as_ref().unwrap()["data"],
        browser_failure.diagnostic_data()
    );
}

#[test]
fn ready_web_preserves_unknown_failure_and_recovery_without_changing_runtime() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = ServiceRuntimeState::Ready;
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding.clone());
    let original_runtime = serde_json::to_value(&runtime).unwrap();
    let reads = std::cell::Cell::new(0);
    for observation in [
        Ok(None),
        Ok(Some(json!({"pageId": "current-page", "viewRevision": 2}))),
        Err(ErrorInput::from("Preview browser is not connected")),
        Err(ErrorInput::from("Preview browser runtime changed")),
    ] {
        let context = from_runtime(&runtime, &project, &change, Some(&attempt), |current| {
            assert_eq!(current, &binding);
            reads.set(reads.get() + 1);
            observation.clone()
        });
        assert_eq!(context.availability, ReviewPreviewAvailability::Unknown);
        assert_eq!(context.services[0].state, Some(ServiceRuntimeState::Ready));
        assert_eq!(
            context.services[0].availability,
            ReviewPreviewAvailability::Unknown
        );
        assert_eq!(context.diagnostic, None);
        assert_eq!(context.services[0].diagnostic, None);
    }
    assert_eq!(reads.get(), 4);

    let mut browser_failure =
        ErrorScope::named("previewIntegrationProtocol").message("Preview browser disconnected");
    browser_failure.handling_failed(
        ErrorScope::named("errorHandlingFailed").message("Browser resource release failed"),
    );
    let failed = from_runtime(&runtime, &project, &change, Some(&attempt), |_| {
        Err(browser_failure.clone().into())
    });
    assert_eq!(failed.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(
        failed.reason.as_deref(),
        Some("Preview browser disconnected")
    );
    assert_eq!(failed.services[0].state, Some(ServiceRuntimeState::Ready));
    assert_eq!(
        failed.diagnostic.as_ref().unwrap()["code"],
        browser_failure.code.get()
    );
    assert_eq!(
        failed.diagnostic.as_ref().unwrap()["data"],
        browser_failure.diagnostic_data()
    );
    assert_eq!(failed.services[0].diagnostic, failed.diagnostic);
    let recorded = serde_json::to_value(&failed).unwrap();

    let recovered = from_runtime(&runtime, &project, &change, Some(&attempt), |_| {
        Ok(Some(browser_frame()))
    });
    assert_eq!(recovered.availability, ReviewPreviewAvailability::Available);
    assert_eq!(
        recovered.services[0].availability,
        ReviewPreviewAvailability::Available
    );
    assert_eq!(recovered.services[0].error, None);
    assert_eq!(recovered.services[0].diagnostic, None);
    assert_eq!(failed.availability, ReviewPreviewAvailability::Unavailable);
    assert_eq!(serde_json::to_value(&failed).unwrap(), recorded);
    assert_eq!(serde_json::to_value(&runtime).unwrap(), original_runtime);
}

#[test]
fn another_attempt_or_old_runtime_basis_cannot_supply_availability() {
    let (mut runtime, project, change, attempt, service) =
        configured_runtime(Some(RuntimePresentationKind::EmbeddedWeb));
    let basis = freeze(&mut runtime, &project, &change, &attempt);
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = ServiceRuntimeState::Ready;
    binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Ready;
    runtime.put_binding(binding.clone());
    let another = AttemptId::from("another-attempt".to_string());
    assert_eq!(
        from_runtime(&runtime, &project, &change, Some(&another), no_browser_read).availability,
        ReviewPreviewAvailability::Unknown
    );
    binding.runtime_basis_digest = "older-runtime-basis".into();
    runtime.put_binding(binding);
    let unknown = from_runtime(&runtime, &project, &change, Some(&attempt), no_browser_read);
    assert_eq!(unknown.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(unknown.services[0].state, None);
}

#[test]
fn snapshot_failure_preserves_existing_error_identity_without_inventing_one() {
    let source = ErrorScope::named("get_preview_runtime_status")
        .message("Project runtime snapshot is unavailable");
    let expected = source.diagnostic_data();
    let context = unknown_from_error(
        ErrorInput::source(source).context("Cannot read the recorded Preview facts"),
    );
    assert_eq!(context.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(context.diagnostic.unwrap()["data"], expected);
    assert!(context.project_services.is_none());
    assert!(context.selection.is_none());
    let legacy = unknown_from_error("Project configuration is not activated".into());
    assert_eq!(legacy.availability, ReviewPreviewAvailability::Unknown);
    assert_eq!(
        legacy.reason.as_deref(),
        Some("Project configuration is not activated")
    );
    assert_eq!(legacy.diagnostic, None);
}
