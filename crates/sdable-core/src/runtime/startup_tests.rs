#![cfg(test)]
use super::tests::{backend, web};
use super::*;

fn fixture() -> (RuntimeStore, ProjectStartupTestRun) {
    let project = ProjectId::from("startup".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project.clone(), backend().configuration)
        .unwrap();
    let ui = store
        .create_service(project.clone(), web().configuration)
        .unwrap();
    store
        .set_default_service_ids(&project, vec![ui.id])
        .unwrap();
    let nodes = store
        .startup_services(&project)
        .unwrap()
        .into_iter()
        .map(|service| StartupTestNode {
            service,
            status: Some(SetupTestStatus::Passed),
            phase: SetupTestPhase::Readiness,
            endpoint: None,
            error: None,
            diagnostic: None,
            logs: "retained output".into(),
        })
        .collect();
    let run = ProjectStartupTestRun {
        id: "run-one".into(),
        project_id: project.clone(),
        selected_service_ids: store.default_service_ids(&project),
        target_ref: "main".into(),
        workspace_command: String::new(),
        node_runtime_basis: "node".into(),
        nodes,
        status: SetupTestStatus::Passed,
        phase: SetupTestPhase::Cleanup,
        setup_stdout: String::new(),
        setup_stderr: String::new(),
        error: None,
        diagnostic: None,
        workspace_path: None,
        workspace_cleanup: None,
        cleanup_complete: true,
        started_at_ms: 1,
        finished_at_ms: Some(2),
        revision: 1,
    };
    for node in &run.nodes {
        store.put_setup_qualification(ProjectSetupQualification {
            project_id: project.clone(),
            service_id: node.service.id.clone(),
            target_ref: "main".into(),
            service_digest: node.service.qualification_digest().unwrap(),
            setup_basis: "material".into(),
            node_runtime_basis: "node".into(),
            test_run_id: run.id.clone(),
            passed_at_ms: 2,
        });
    }
    store.put_startup_test_run(run.clone());
    (store, run)
}

#[test]
fn upgrade_preserves_qualification_and_old_execution_identity() {
    let (mut store, run) = fixture();
    let original = &run.nodes[0].service;
    let frozen_digest = original.digest().unwrap();
    let mut updated = original.configuration.clone();
    updated.bundle.version = "2.2.2".into();
    updated.bundle.digest = "b".repeat(64);
    let current = store
        .update_service(run.project_id.clone(), original.id.clone(), updated)
        .unwrap();
    assert_ne!(current.digest().unwrap(), frozen_digest);
    assert_eq!(
        current.qualification_digest().unwrap(),
        original.qualification_digest().unwrap()
    );
    assert!(store.startup_test_configuration_matches(&run, "node"));
    assert_eq!(
        store
            .ready_default_service_ids(&run.project_id, Some("node"))
            .unwrap(),
        run.selected_service_ids
    );
    assert_eq!(store.startup_test_run(&run.project_id).unwrap(), run);
}

#[test]
fn changed_configuration_invalidates_qualification_without_erasing_history() {
    let (mut store, run) = fixture();
    let mut configuration = run.nodes[0].service.configuration.clone();
    configuration.configuration["start"] = "different start".into();
    store
        .update_service(
            run.project_id.clone(),
            run.nodes[0].service.id.clone(),
            configuration,
        )
        .unwrap();
    assert!(!store.startup_test_configuration_matches(&run, "node"));
    assert!(
        store
            .ready_default_service_ids(&run.project_id, Some("node"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store.startup_test_run(&run.project_id).unwrap().nodes[0].logs,
        "retained output"
    );
}

#[test]
fn explicit_failed_retest_replaces_previous_success_and_roundtrips() {
    let (mut store, mut run) = fixture();
    run.id = "failed-retest".into();
    run.status = SetupTestStatus::Failed;
    store.clear_startup_qualifications(&run.project_id);
    store.put_startup_test_run(run.clone());
    let restored: RuntimeStore =
        serde_json::from_value(serde_json::to_value(store).unwrap()).unwrap();
    assert_eq!(restored.startup_test_run(&run.project_id).unwrap(), run);
    assert!(
        restored
            .ready_default_service_ids(&run.project_id, Some("node"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn selected_graph_deduplicates_shared_dependencies_and_excludes_disabled() {
    let (mut store, run) = fixture();
    let mut api = web().configuration;
    api.name = "API".into();
    let api = store.create_service(run.project_id.clone(), api).unwrap();
    let mut unused = backend().configuration;
    unused.name = "Unused".into();
    store
        .create_service(run.project_id.clone(), unused)
        .unwrap();
    let mut targets = run.selected_service_ids.clone();
    targets.push(api.id);
    store
        .set_default_service_ids(&run.project_id, targets)
        .unwrap();
    let services = store.startup_services(&run.project_id).unwrap();
    assert_eq!(services.len(), 3);
    assert_eq!(services[0].id.as_str(), "backend");
    assert_eq!(
        services
            .iter()
            .filter(|s| s.id.as_str() == "backend")
            .count(),
        1
    );
    assert!(!services.iter().any(|s| s.name == "Unused"));
    assert!(!store.startup_test_configuration_matches(&run, "node"));
    assert!(
        store
            .setup_qualification(&run.project_id, &run.nodes[0].service.id)
            .is_none()
    );
}

#[test]
fn new_attempt_resolves_current_bundle_but_frozen_attempt_is_immutable() {
    let (mut store, run) = fixture();
    let change = ChangeId::from("change".to_string());
    let old_id = AttemptId::from("old".to_string());
    let old = store
        .create_runtime_basis(
            &run.project_id,
            &change,
            old_id.clone(),
            Some("node".into()),
            3,
        )
        .unwrap();
    let frozen = store
        .create_runtime_basis_with::<RuntimeStoreError>(
            &run.project_id,
            &change,
            old_id,
            Some("node".into()),
            4,
            |_| panic!("frozen Attempt must not resolve current materials"),
        )
        .unwrap();
    assert_eq!(frozen, old);
    let new = store
        .create_runtime_basis_with::<RuntimeStoreError>(
            &run.project_id,
            &change,
            AttemptId::from("new".to_string()),
            Some("node".into()),
            4,
            |mut services| {
                for service in &mut services {
                    service.bundle.version = "2.2.3".into();
                    service.bundle.digest = "c".repeat(64);
                }
                Ok(services)
            },
        )
        .unwrap();
    assert!(
        new.effective_services
            .iter()
            .all(|s| s.bundle.version == "2.2.3")
    );
    assert_eq!(store.startup_test_run(&run.project_id).unwrap(), run);
    assert_ne!(new.digest, old.digest);
}

#[test]
fn failed_startup_retest_replaces_result_and_revokes_qualification() {
    let (mut store, mut run) = fixture();
    run.id = "retest".into();
    run.status = SetupTestStatus::Failed;
    store.clear_startup_qualifications(&run.project_id);
    store.put_startup_test_run(run.clone());
    assert_eq!(store.startup_test_run(&run.project_id).unwrap(), run);
    assert!(
        store
            .setup_qualification(&run.project_id, &run.nodes[0].service.id)
            .is_none()
    );
}

#[test]
fn node_and_preparation_changes_invalidate_without_erasing_history() {
    let (mut store, run) = fixture();
    assert!(!store.startup_test_configuration_matches(&run, "new-node"));
    store
        .set_workspace_command(run.project_id.clone(), "prepare-new".into())
        .unwrap();
    assert!(!store.startup_test_configuration_matches(&run, "node"));
    assert!(
        store
            .setup_qualification(&run.project_id, &run.nodes[0].service.id)
            .is_none()
    );
    assert_eq!(store.startup_test_run(&run.project_id).unwrap(), run);
}
