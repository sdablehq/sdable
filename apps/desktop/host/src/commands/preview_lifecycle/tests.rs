#![cfg(test)]
use super::*;
use sdable_core::runtime::*;

#[test]
fn standalone_preview_rejects_empty_services() {
    let error = require_preview_services(&[]).unwrap_err();
    assert!(error.as_error().to_string().contains("Select a service"));
}

#[test]
fn stop_order_is_reverse_dependency_order_even_when_bindings_are_unordered() {
    let service = |id: &str, dependencies: Vec<ServiceId>| {
        ProjectServiceDefinition::new(
            ServiceId::parse(id).unwrap(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: id.into(),
                bundle: ServiceBundleReference {
                    id: "web".into(),
                    version: "2".into(),
                    digest: "a".repeat(64),
                },
                configuration: serde_json::json!({}),
                depends_on_service_ids: dependencies,
                presentation: None,
                timeout_seconds: 5,
            },
        )
    };
    let db = service("db", vec![]);
    assert!(require_preview_services(std::slice::from_ref(&db)).is_ok());
    let web = service("web", vec![db.id.clone()]);
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("p".to_string()),
        change_id: ChangeId::from("c".to_string()),
        attempt_id: AttemptId::from("a".to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![web.id.clone()],
        effective_services: vec![db.clone(), web.clone()],
        node_runtime_basis: Some("node".into()),
        digest: "basis".into(),
        created_at_ms: 1,
    };
    let bindings = basis
        .effective_services
        .iter()
        .map(|service| AttemptServiceBinding::new(&basis, service, PathBuf::from("workspace")))
        .collect::<Vec<_>>();
    let ordered = stop_order(
        &basis.effective_services,
        &bindings
            .iter()
            .map(|binding| {
                sdable_core::runtime_instance::ServiceRuntimeRef::new(
                    binding.attempt_id.clone(),
                    binding.service_id.clone(),
                )
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(
        ordered
            .iter()
            .map(|binding| binding.service_id.as_str())
            .collect::<Vec<_>>(),
        vec!["web", "db"]
    );
    let mut cycle = basis.effective_services.clone();
    cycle[0].depends_on_service_ids.push(web.id);
    assert!(
        stop_order(
            &cycle,
            &bindings
                .iter()
                .map(
                    |binding| sdable_core::runtime_instance::ServiceRuntimeRef::new(
                        binding.attempt_id.clone(),
                        binding.service_id.clone()
                    )
                )
                .collect::<Vec<_>>()
        )
        .is_err()
    );
}

#[test]
fn release_plan_stops_services_without_agent_steps() {
    let service = |id: &str| {
        ProjectServiceDefinition::new(
            ServiceId::parse(id).unwrap(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: id.into(),
                bundle: ServiceBundleReference {
                    id: "web".into(),
                    version: "2".into(),
                    digest: "a".repeat(64),
                },
                configuration: serde_json::json!({}),
                depends_on_service_ids: vec![],
                presentation: None,
                timeout_seconds: 5,
            },
        )
    };
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("p".to_string()),
        change_id: ChangeId::from("c".to_string()),
        attempt_id: AttemptId::from("a".to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![],
        effective_services: vec![service("web")],
        node_runtime_basis: Some("node".into()),
        digest: "basis".into(),
        created_at_ms: 1,
    };
    let bindings = basis
        .effective_services
        .iter()
        .map(|service| AttemptServiceBinding::new(&basis, service, PathBuf::from("workspace")))
        .collect::<Vec<_>>();
    let plan = stop_plan(
        &bindings
            .iter()
            .map(|binding| {
                sdable_core::runtime_instance::ServiceRuntimeRef::new(
                    binding.attempt_id.clone(),
                    binding.service_id.clone(),
                )
            })
            .collect::<Vec<_>>(),
        &basis.effective_services,
    );
    assert_eq!(
        plan.iter()
            .map(|step| (step.key.as_str(), step.depends_on.clone()))
            .collect::<Vec<_>>(),
        vec![("stop:web", None), ("stop:tilt", None)]
    );
    assert_eq!(plan[0].label.as_deref(), Some("web"));
    sdable_core::action::startup::validate(&plan).unwrap();
}

fn stop_binding() -> AttemptServiceBinding {
    let service = ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle: ServiceBundleReference {
                id: "web".into(),
                version: "2".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({}),
            depends_on_service_ids: vec![],
            presentation: None,
            timeout_seconds: 5,
        },
    );
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("project".to_string()),
        change_id: ChangeId::from("change".to_string()),
        attempt_id: AttemptId::from("attempt".to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![service.id.clone()],
        effective_services: vec![service.clone()],
        node_runtime_basis: Some("node".into()),
        digest: "basis".into(),
        created_at_ms: 1,
    };
    let mut binding = AttemptServiceBinding::new(&basis, &service, "workspace".into());
    binding.state = ServiceRuntimeState::Ready;
    binding.endpoint = Some("http://localhost:1".into());
    binding
}

#[test]
fn stop_failure_state_and_command_share_identity_and_successful_retry_clears_failure() {
    let root = tempfile::tempdir().unwrap();
    let source = std::fs::read(root.path().join("missing-provider-record")).unwrap_err();
    let mut store = RuntimeStore::default();
    let binding = stop_binding();
    let returned = record_stop_outcome(
        binding.clone(),
        Err(ErrorInput::source(source)),
        |settled| {
            store.put_binding(settled.clone());
            Ok(())
        },
    )
    .unwrap_err();
    let failed = store
        .binding(&binding.attempt_id, &binding.service_id)
        .unwrap()
        .clone();
    let response = crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        crate::response::transport_error(
            sdable_core::error::ErrorScope::named("stop_project_execution"),
            returned,
        ),
    );
    let diagnostic = failed.diagnostic.as_ref().unwrap();
    assert_eq!(failed.state, ServiceRuntimeState::Failed);
    assert_eq!(failed.failure_kind, Some(ServiceFailureKind::CleanupFailed));
    assert!(diagnostic["data"]["errorId"].is_string());
    assert_eq!(
        diagnostic["data"]["errorId"],
        response.completed().data["errorId"]
    );
    assert_eq!(diagnostic["code"], response.completed().code);
    let restored = record_stop_outcome(failed, Ok(true), |settled| {
        store.put_binding(settled.clone());
        Ok(())
    })
    .unwrap();
    assert_eq!(restored.state, ServiceRuntimeState::Stopped);
    assert!(restored.diagnostic.is_none());
    assert!(restored.last_error.is_none());
    assert!(restored.failure_kind.is_none());
    assert!(restored.endpoint.is_none());
}

#[test]
fn stop_result_recording_failure_preserves_cleanup_primary_and_has_separate_identity() {
    let root = tempfile::tempdir().unwrap();
    let primary = sdable_core::error::ErrorScope::named("stop_change_execution")
        .message("provider stop failed");
    let original_id = primary.error_id().unwrap().to_owned();
    let error = record_stop_outcome(stop_binding(), Err(primary.into()), |_| {
        std::fs::write(root.path().join("absent/result.json"), b"result")
            .map_err(ErrorInput::source)
    })
    .unwrap_err();
    let data = sdable_core::error::ErrorScope::named("resolve_app_exit")
        .capture(error)
        .diagnostic_data();
    assert_eq!(data["errorId"], original_id);
    assert_eq!(data["technicalDetail"], "provider stop failed");
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 1);
    assert!(data["handlingErrors"][0]["data"]["errorId"].is_string());
    assert_ne!(
        data["handlingErrors"][0]["data"]["errorId"],
        data["errorId"]
    );
    let recording_only = record_stop_outcome(stop_binding(), Ok(true), |_| {
        Err("recording unavailable".into())
    })
    .unwrap_err();
    let error = sdable_core::error::ErrorScope::named("resolve_app_exit").capture(recording_only);
    assert_eq!(
        error.code,
        sdable_core::error::ErrorScope::named("errorHandlingFailed")
            .descriptor()
            .code
    );
}

#[test]
fn normal_preview_refusal_retains_the_resource_without_a_failure_and_can_retry() {
    let binding = stop_binding();
    let pending = record_stop_outcome(binding.clone(), Ok(false), |_| Ok(())).unwrap();
    assert_eq!(pending.state, RuntimeState::Stopping);
    assert_eq!(pending.endpoint, binding.endpoint);
    assert!(pending.last_error.is_none());
    assert!(pending.diagnostic.is_none());
    assert!(pending.failure_kind.is_none());
    let stopped = record_stop_outcome(pending, Ok(true), |_| Ok(())).unwrap();
    assert_eq!(stopped.state, RuntimeState::Stopped);
    assert!(stopped.endpoint.is_none());
}
