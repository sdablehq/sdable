#![cfg(test)]
use super::*;
pub(crate) fn service() -> ProjectServiceDefinition {
    ProjectServiceDefinition::new(
        sdable_core::runtime::ServiceId::parse("web").unwrap(),
        sdable_core::runtime::ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle: sdable_core::runtime::ServiceBundleReference {
                id: "web".into(),
                version: "2.0.0".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({}),
            depends_on_service_ids: vec![],
            presentation: Some(sdable_core::runtime_instance::RuntimePresentationKind::EmbeddedWeb),
            timeout_seconds: 5,
        },
    )
}

pub(crate) fn binding(root: &Path, suffix: &str) -> AttemptServiceBinding {
    let worktree = root.join(format!("worktree-{suffix}"));
    std::fs::create_dir_all(&worktree).unwrap();
    let service = service();
    let basis = sdable_core::runtime::AttemptRuntimeBasis {
        project_id: sdable_core::ProjectId::from("project:preview".to_string()),
        change_id: sdable_core::authority::ChangeId::from("change:preview".to_string()),
        attempt_id: sdable_core::authority::AttemptId::from(format!("attempt:{suffix}")),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![service.id.clone()],
        effective_services: vec![service.clone()],
        node_runtime_basis: Some("node:test".into()),
        digest: format!("basis:{suffix}"),
        created_at_ms: 1,
    };
    AttemptServiceBinding::new(&basis, &service, worktree)
}
#[test]
fn provider_instance_key_is_filesystem_local() {
    assert_eq!(
        Path::new("root").join("attempts").join("a::web"),
        Path::new("root/attempts/a::web")
    );
}
#[test]
fn host_web_rejects_native_window_and_legacy_input_operations() {
    let root = tempfile::tempdir().unwrap();
    let registry = PreviewProviderRegistry::new(
        root.path().into(),
        crate::application_configuration::test_preview_configuration(),
    );
    let binding = binding(root.path(), "host-web");
    let service = service();

    let node = Path::new("node");
    assert!(
        registry
            .present_blocking(&binding, &service, node)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Web Preview")
    );
    assert!(
        registry
            .computer_blocking(
                &binding,
                &service,
                node,
                serde_json::json!({"action":"click"})
            )
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("browser_*")
    );
}

#[test]
fn app_exit_closes_registered_resource_without_bundle_node_or_delivery_lock() {
    let root = tempfile::tempdir().unwrap();
    let registry = PreviewProviderRegistry::new(
        root.path().into(),
        crate::application_configuration::test_preview_configuration(),
    );
    let mut binding = binding(root.path(), "busy-bundle");
    let orchestration_directory = root.path().join("tilt/generation-busy-bundle");
    std::fs::create_dir_all(&orchestration_directory).unwrap();
    binding.orchestration_directory = Some(orchestration_directory);
    let run_directory = registry.runtime_root.join("attempts").join(format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id.as_str()
    ));
    let ticket = crate::resource_owner::prepare(crate::resource_owner::ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory: run_directory.clone(),
        workspace: binding.worktree_path.clone(),
        project_id: binding.project_id.as_str().into(),
        attempt_id: binding.attempt_id.as_str().into(),
        service_id: binding.service_id.as_str().into(),
        runtime_revision: binding.runtime_revision,
        orchestration_directory: binding.orchestration_directory.clone(),
        run_generation: None,
    })
    .unwrap();
    assert_eq!(
        crate::resource_owner::observe(&ticket).unwrap().phase,
        crate::resource_owner::ResourcePhase::Prepared
    );
    assert!(registry.bundles.service_entry(&service().bundle).is_err());
    let exclusive = registry.bundles.service_guard(true).unwrap();
    assert!(registry.stop_for_exit(&binding, false).unwrap());
    drop(exclusive);
    assert_eq!(
        crate::resource_owner::observe(&ticket).unwrap().phase,
        crate::resource_owner::ResourcePhase::Stopped
    );
}

#[test]
fn unstarted_service_logs_are_empty_and_later_output_is_readable() {
    let root = tempfile::tempdir().unwrap();
    let providers = PreviewProviderRegistry::new(
        root.path().join("shared"),
        crate::application_configuration::test_preview_configuration(),
    )
    .with_runtime_root(root.path().join("project/runtime"));
    let mut binding = binding(root.path(), "unproduced-logs");
    binding.state = sdable_core::runtime::ServiceRuntimeState::Failed;
    binding.last_error = Some("failed before process start".into());
    for _ in 0..2 {
        let batches = providers.logs(&binding, &Default::default());
        assert_eq!(batches.len(), 1);
        assert!(batches[0].error.is_none());
        assert!(batches[0].content.is_empty());
        assert!(batches[0].cursor.is_none());
    }
    let log = attempt_directory(&providers.runtime_root, &binding).join("runtime.log");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(log, "first output\n").unwrap();
    let batches = providers.logs(&binding, &Default::default());
    assert_eq!(batches[0].content, "first output\n");
    assert!(batches[0].error.is_none());
    assert_eq!(
        binding.last_error.as_deref(),
        Some("failed before process start")
    );
}
