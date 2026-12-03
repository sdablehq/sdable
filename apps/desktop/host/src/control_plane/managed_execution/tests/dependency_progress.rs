#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{AttemptId, ChangeId},
    runtime::{
        AttemptRuntimeBasis, AttemptServiceBinding, ProjectServiceConfiguration,
        ProjectServiceDefinition, ServiceBundleReference, ServiceFailureKind, ServiceId,
        ServiceRuntimeState, WorkspacePreparation, WorkspacePreparationStatus,
    },
};

#[expect(
    clippy::disallowed_methods,
    reason = "The test awaits the actual startup producer and its managed receipt consumer, then closes its finite fixture supervisor."
)]
#[tokio::test]
async fn actual_startup_dependency_failure_keeps_diagnostic_through_receipt_and_reopen() {
    let fixture = Fixture::new(vec![]);
    let mut owner = ManagedExecution {
        receipt: fixture.begin_key(ActionKey::StartPreview).unwrap(),
    };
    let id = owner.id().clone();
    let initial = fixture.current(&id);
    let root = tempfile::tempdir().unwrap();
    let mut spec = startup_fixture(root.path(), initial.project_id);
    let source = ErrorScope::named("previewServiceStartupFailed").message("original start failure");
    let original = serde_json::json!({"code": source.code, "data": source.diagnostic_data(), "message": source.technical_detail});
    spec.bindings[0].state = ServiceRuntimeState::Failed;
    spec.bindings[0].failure_kind = Some(ServiceFailureKind::StartFailed);
    spec.bindings[0].diagnostic = Some(original.clone());
    spec.bindings[2].state = ServiceRuntimeState::Ready;
    let mut plan = sdable_core::action::startup::plan(&spec.services).unwrap();
    plan.retain(|step| step.key != "agentStartup");
    owner.plan(plan).unwrap();
    for key in ["preflight", "managedTools", "workspacePreparation"] {
        owner.step(key, || Ok(())).unwrap();
    }
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut receiver = super::super::super::domain_progress::DomainProgressReceiver::new(receiver);
    let task = tauri::async_runtime::spawn_blocking(move || {
        let started =
            crate::workspace_tilt::start_with_progress(spec.clone(), root.path(), |event| {
                sender.send(event).unwrap();
            });
        let cleanup = crate::workspace_tilt::close_attempt(
            &spec.runtime_root,
            &spec.bindings[0].project_id,
            &spec.bindings[0].attempt_id,
            crate::workspace_tilt::CloseMode::Force,
        );
        (started, cleanup)
    });
    let errors = owner.drain_domain_progress(&mut receiver, |_| Ok(())).await;
    let (started, cleanup) = task.await.unwrap();
    assert!(cleanup.unwrap());
    let bindings = started.unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    let current = fixture.current(&id);
    let step = |key: &str| current.steps.iter().find(|step| step.key == key).unwrap();
    assert_eq!(step("service:source").diagnostic.as_ref(), Some(&original));
    let blocked = step("service:dependent");
    assert_eq!(blocked.status, ActionStepStatus::Failed);
    assert!(blocked.started_at_ms.is_none());
    let diagnostic = blocked.diagnostic.as_ref().unwrap();
    assert_eq!(diagnostic["code"], 50511);
    assert_eq!(
        diagnostic["data"]["context"]["service"]["failureKind"],
        "dependencyFailed"
    );
    assert_eq!(diagnostic["data"]["context"]["serviceId"], "dependent");
    assert_eq!(
        diagnostic["data"]["context"]["service"]["runtimeBasisDigest"],
        "dependency-progress"
    );
    assert!(diagnostic["data"]["errorId"].as_str().is_some());
    assert_eq!(bindings[1].diagnostic.as_ref(), Some(diagnostic));
    assert_eq!(
        step("service:independent").status,
        ActionStepStatus::Completed
    );
    assert!(step("service:independent").diagnostic.is_none());
}

fn startup_fixture(root: &std::path::Path, project: ProjectId) -> crate::workspace_tilt::RunSpec {
    let services = ["source", "dependent", "independent"]
        .map(|id| {
            ProjectServiceDefinition::new(
                ServiceId::parse(id).unwrap(),
                ProjectServiceConfiguration {
                    format_version: 1,
                    name: id.into(),
                    bundle: ServiceBundleReference {
                        id: "web".into(),
                        version: "2.0.0".into(),
                        digest: "a".repeat(64),
                    },
                    configuration: serde_json::json!({}),
                    depends_on_service_ids: if id == "dependent" {
                        vec![ServiceId::parse("source").unwrap()]
                    } else {
                        vec![]
                    },
                    presentation: None,
                    timeout_seconds: 5,
                },
            )
        })
        .to_vec();
    let basis = AttemptRuntimeBasis {
        project_id: project.clone(),
        change_id: ChangeId::from("dependency-progress".to_owned()),
        attempt_id: AttemptId::from("dependency-progress".to_owned()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: services.iter().map(|service| service.id.clone()).collect(),
        effective_services: services.clone(),
        node_runtime_basis: None,
        digest: "dependency-progress".into(),
        created_at_ms: 1,
    };
    crate::workspace_tilt::RunSpec {
        tilt_binary: "/usr/bin/false".into(),
        runtime_root: root.join("runtime"),
        node: "node".into(),
        directory: std::path::PathBuf::new(),
        bindings: services
            .iter()
            .map(|service| AttemptServiceBinding::new(&basis, service, root.to_owned()))
            .collect(),
        services,
        preparation: WorkspacePreparation {
            workspace_basis: None,
            project_id: project,
            attempt_id: basis.attempt_id,
            workspace: root.to_owned(),
            command: String::new(),
            node_basis: "fixture".into(),
            status: WorkspacePreparationStatus::Skipped,
            started_at_ms: 1,
            finished_at_ms: Some(1),
            exit_code: Some(0),
            output: String::new(),
            output_truncated: false,
            error: None,
            diagnostic: None,
            run_count: 1,
        },
    }
}
