#![cfg(test)]
use super::*;
fn config(name: &str) -> ProjectServiceConfiguration {
    ProjectServiceConfiguration {
        format_version: 1,
        name: name.into(),
        bundle: ServiceBundleReference {
            id: "web".into(),
            version: "1.0.0".into(),
            digest: "a".repeat(64),
        },
        configuration: serde_json::json!({"dependency":"opaque"}),
        depends_on_service_ids: Vec::new(),
        presentation: None,
        timeout_seconds: 120,
    }
}
#[test]
fn edges_and_configuration_have_separate_revision_checked_atomic_commands() {
    let project = ProjectId::from("project:graph".to_owned());
    let mut store = RuntimeStore::default();
    let a = store.create_service(project.clone(), config("a")).unwrap();
    let b = store.create_service(project.clone(), config("b")).unwrap();
    let connected = store
        .connect_service_dependency(&project, &a.id, b.id.clone(), a.revision)
        .unwrap();
    assert_eq!(connected.depends_on_service_ids, vec![b.id.clone()]);
    let snapshot = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .connect_service_dependency(&project, &b.id, a.id.clone(), b.revision)
            .is_err()
    );
    assert!(
        store
            .disconnect_service_dependency(&project, &a.id, b.id.clone(), a.revision)
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), snapshot);
    let updated = store
        .update_service_configuration(
            project.clone(),
            a.id.clone(),
            config("edited"),
            connected.revision,
        )
        .unwrap();
    assert_eq!(updated.depends_on_service_ids, vec![b.id.clone()]);
    let disconnected = store
        .disconnect_service_dependency(&project, &a.id, b.id, updated.revision)
        .unwrap();
    assert!(disconnected.depends_on_service_ids.is_empty());
    assert_eq!(
        disconnected.configuration.configuration,
        serde_json::json!({"dependency":"opaque"})
    );
}
#[test]
fn edge_change_invalidates_consumer_and_transitive_qualifications_only() {
    let project = ProjectId::from("project:graph".to_owned());
    let mut store = RuntimeStore::default();
    let a = store.create_service(project.clone(), config("a")).unwrap();
    let b = store.create_service(project.clone(), config("b")).unwrap();
    let c = store.create_service(project.clone(), config("c")).unwrap();
    let c = store
        .connect_service_dependency(&project, &c.id, a.id.clone(), c.revision)
        .unwrap();
    for service in [&a, &b, &c] {
        store.put_setup_qualification(ProjectSetupQualification {
            project_id: project.clone(),
            service_id: service.id.clone(),
            target_ref: "main".into(),
            service_digest: "digest".into(),
            setup_basis: "basis".into(),
            node_runtime_basis: "node".into(),
            test_run_id: "run".into(),
            passed_at_ms: 1,
        });
    }
    store
        .connect_service_dependency(&project, &a.id, b.id.clone(), a.revision)
        .unwrap();
    assert!(store.setup_qualification(&project, &a.id).is_none());
    assert!(store.setup_qualification(&project, &c.id).is_none());
    assert!(store.setup_qualification(&project, &b.id).is_some());
}
