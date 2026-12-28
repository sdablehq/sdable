#![cfg(test)]
use super::*;
use sdable_core::{
    GitStatus,
    authority::{AttemptId, ChangeId},
    runtime::{
        AttemptRuntimeBasis, AttemptServiceBinding, ProjectServiceConfiguration,
        ProjectServiceDefinition, ProjectStartupTestRun, ServiceBundleReference, ServiceId,
        ServiceRuntimeState, SetupTestPhase, SetupTestStatus, StartupTestNode,
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn service(bundle: &str) -> ProjectServiceDefinition {
    ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle: ServiceBundleReference {
                id: bundle.into(),
                version: "2.0.0".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({}),
            depends_on_service_ids: vec![],
            presentation: None,
            timeout_seconds: 5,
        },
    )
}

fn runtime_with_binding(state: ServiceRuntimeState) -> RuntimeStore {
    let frozen = service("web");
    let mut other = service("tauri");
    other.id = ServiceId::parse("native").unwrap();
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("project:test".to_string()),
        change_id: ChangeId::from("change:test".to_string()),
        attempt_id: AttemptId::from("attempt:test".to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![frozen.id.clone(), other.id.clone()],
        effective_services: vec![frozen.clone(), other],
        node_runtime_basis: Some("node:test".into()),
        digest: "basis:test".into(),
        created_at_ms: 1,
    };
    let mut binding = AttemptServiceBinding::new(&basis, &frozen, PathBuf::from("workspace"));
    binding.state = state;
    let mut value = serde_json::to_value(RuntimeStore::default()).unwrap();
    value["runtimeBasisByAttempt"][basis.attempt_id.as_str()] =
        serde_json::to_value(&basis).unwrap();
    let mut runtime: RuntimeStore = serde_json::from_value(value).unwrap();
    runtime.put_binding(binding);
    runtime
}

fn prepare_run(root: &Path, bundle: &str) -> (PathBuf, crate::resource_owner::ResourceTicket) {
    let run = root.join("attempts").join(native_filesystem::run_component("attempt::web"));
    // Production establishes durable ownership before publishing service.json.
    let ticket = crate::resource_owner::prepare(resource_scope(&run)).unwrap();
    write_service(&run, bundle);
    (run, ticket)
}

fn write_service(run: &Path, bundle: &str) {
    fs::create_dir_all(run).unwrap();
    fs::write(
        run.join("service.json"),
        serde_json::to_vec(&service(bundle)).unwrap(),
    )
    .unwrap();
}

fn resource_scope(run_directory: &Path) -> crate::resource_owner::ResourceScope {
    let workspace = run_directory
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("workspace");
    crate::resource_owner::ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory: run_directory.to_path_buf(),
        workspace,
        project_id: "project:registered".into(),
        attempt_id: "attempt".into(),
        service_id: "web".into(),
        runtime_revision: 1,
        orchestration_directory: None,
        run_generation: Some("generation:test".into()),
    }
}

#[test]
fn runtime_states_use_frozen_bundle_and_release_only_after_stop() {
    let dir = tempfile::tempdir().unwrap();
    for state in [
        ServiceRuntimeState::Pending,
        ServiceRuntimeState::Starting,
        ServiceRuntimeState::Ready,
        ServiceRuntimeState::Failed,
        ServiceRuntimeState::Stopping,
    ] {
        assert_eq!(
            occupied_runtime_bundles(&runtime_with_binding(state), dir.path()).unwrap(),
            BTreeSet::from(["web".to_string(), "tauri".to_string()])
        );
    }
    assert!(
        occupied_runtime_bundles(
            &runtime_with_binding(ServiceRuntimeState::Stopped),
            dir.path()
        )
        .unwrap()
        .is_empty()
    );
    let mut value = serde_json::to_value(runtime_with_binding(ServiceRuntimeState::Ready)).unwrap();
    value["runtimeBasisByAttempt"] = serde_json::json!({});
    let missing: RuntimeStore = serde_json::from_value(value).unwrap();
    assert!(occupied_runtime_bundles(&missing, dir.path()).is_err());
}

#[test]
fn project_receipts_protect_bundle_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let global_root = dir.path().join("preview-runtime");
    let legacy = global_root.join("attempts").join(native_filesystem::run_component("attempt::web"));
    write_service(&legacy, "tauri");
    fs::write(legacy.join("settled.json"), br#"{"stopped":true}"#).unwrap();
    fs::create_dir_all(dir.path().join("registered")).unwrap();
    let project = Project {
        id: ProjectId::from("project:registered".to_string()),
        name: "registered".into(),
        source_path: dir.path().join("source"),
        sdable_path: dir.path().join("registered"),
        management_path: dir.path().join("registered"),
        git_status: GitStatus::Existing,
    };
    let project_root = sdable_core::project_storage::ProjectDataPaths::for_project(&project)
        .unwrap()
        .resources
        .join("runtime");
    let (run, ticket) = prepare_run(&project_root, "web");
    let occupied = || {
        collect_occupied(&[project.clone()], &[], |_| {
            panic!("inactive Project must not open RuntimeStore")
        })
        .unwrap()
    };
    assert_eq!(occupied(), BTreeSet::from(["web".to_string()]));
    fs::write(run.join("settled.json"), br#"{"stopped":false}"#).unwrap();
    assert_eq!(occupied(), BTreeSet::from(["web".to_string()]));
    fs::write(run.join("settled.json"), br#"{"stopped":true}"#).unwrap();
    assert_eq!(occupied(), BTreeSet::from(["web".to_string()]));
    assert!(
        crate::resource_owner::stop(&ticket, crate::resource_owner::CloseMode::Explicit).unwrap()
    );
    assert!(occupied().is_empty());
    assert!(legacy.join("service.json").is_file());
    assert!(legacy.join("settled.json").is_file());
    let active_root = dir.path().join("removed-project-runtime");
    prepare_run(&active_root, "tauri");
    assert_eq!(
        collect_occupied(
            &[],
            &[(ProjectId::from("removed".to_string()), active_root, false)],
            |_| panic!("unadmitted Project must not open RuntimeStore")
        )
        .unwrap(),
        BTreeSet::from(["tauri".to_string()])
    );
}

#[test]
fn startup_test_retains_bundle_until_cleanup() {
    let project = ProjectId::from("project:test".to_string());
    let mut runtime = RuntimeStore::default();
    let mut run = ProjectStartupTestRun {
        id: "run:test".into(),
        project_id: project.clone(),
        selected_service_ids: vec![ServiceId::parse("web").unwrap()],
        target_ref: "target".into(),
        workspace_command: "test".into(),
        node_runtime_basis: "node:test".into(),
        nodes: vec![StartupTestNode {
            service: service("web"),
            status: None,
            phase: SetupTestPhase::Cleanup,
            endpoint: None,
            error: None,
            diagnostic: None,
            logs: String::new(),
        }],
        status: SetupTestStatus::Failed,
        phase: SetupTestPhase::Cleanup,
        setup_stdout: String::new(),
        setup_stderr: String::new(),
        error: Some("cleanup failed".into()),
        diagnostic: None,
        workspace_path: None,
        workspace_cleanup: None,
        cleanup_complete: false,
        started_at_ms: 1,
        finished_at_ms: Some(2),
        revision: 1,
    };
    runtime.put_startup_test_run(run.clone());
    assert_eq!(
        occupied_runtime_bundles(&runtime, Path::new("unused")).unwrap(),
        BTreeSet::from(["web".to_string()])
    );
    run.cleanup_complete = true;
    runtime.put_startup_test_run(run);
    assert!(
        occupied_runtime_bundles(&runtime, Path::new("unused"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn invalid_settlement_never_proves_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let (run, _) = prepare_run(dir.path(), "web");
    fs::write(run.join("resource-owner.json"), b"not-json").unwrap();
    assert!(crate::service_bundle::occupied_bundle_ids(dir.path()).is_err());
}

#[test]
fn published_service_without_an_owner_cannot_be_adopted_or_treated_as_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let run = dir.path().join("attempts").join(native_filesystem::run_component("attempt::web"));
    write_service(&run, "web");
    let original = fs::read(run.join("service.json")).unwrap();
    fs::write(run.join("settled.json"), br#"{"stopped":true}"#).unwrap();
    assert!(crate::service_bundle::occupied_bundle_ids(dir.path()).is_err());
    assert!(crate::resource_owner::prepare(resource_scope(&run)).is_err());
    assert!(!run.join("resource-owner.json").exists());
    assert_eq!(fs::read(run.join("service.json")).unwrap(), original);
}
