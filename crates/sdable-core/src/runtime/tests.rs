#![cfg(test)]
use super::*;
use tempfile::tempdir;

pub(super) fn backend() -> ProjectServiceDefinition {
    ProjectServiceDefinition::new(
        ServiceId::parse("backend").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Backend".into(),
            bundle: ServiceBundleReference {
                id: "backend".into(),
                version: "2.0.0".into(),
                digest: "a".repeat(64),
            },
            configuration: serde_json::json!({"start":"pnpm dev"}),
            depends_on_service_ids: vec![],
            presentation: None,
            timeout_seconds: 120,
        },
    )
}
pub(super) fn web() -> ProjectServiceDefinition {
    let mut service = backend();
    service.id = ServiceId::parse("web").unwrap();
    service.name = "Web".into();
    service.bundle.id = "web".into();
    service.depends_on_service_ids = vec![ServiceId::parse("backend").unwrap()];
    service.presentation = Some(RuntimePresentationKind::EmbeddedWeb);
    service
}

#[test]
fn core_assigns_service_ids_and_updates_only_existing_services() {
    let project_id = ProjectId::from("project-identities".to_string());
    let mut store = RuntimeStore::default();
    let first = store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    let second = store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    assert_eq!(first.id.as_str(), "backend");
    assert_eq!(second.id.as_str(), "backend-2");
    assert!(
        store
            .update_service(
                project_id,
                ServiceId::parse("missing").unwrap(),
                backend().configuration,
            )
            .unwrap_err()
            .to_string()
            .contains("not configured")
    );
}

#[test]
fn service_deletion_rejects_dependencies_and_change_selection_before_removal() {
    let project_id = ProjectId::from("project-delete-service".to_string());
    let change_id = ChangeId::from("change-delete-service".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    store
        .create_service(project_id.clone(), web().configuration)
        .unwrap();

    let backend_id = ServiceId::parse("backend").unwrap();
    let web_id = ServiceId::parse("web").unwrap();
    assert!(
        store
            .remove_service(&project_id, &backend_id)
            .unwrap_err()
            .to_string()
            .contains("required by web")
    );
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            selected_service_ids: vec![web_id.clone()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    assert!(
        store
            .remove_service(&project_id, &web_id)
            .unwrap_err()
            .to_string()
            .contains("selected by a Change")
    );
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project_id.clone(),
            change_id,
            selected_service_ids: Vec::new(),
            revision: 2,
            updated_at_ms: 2,
        })
        .unwrap();
    assert!(
        store
            .remove_service(&project_id, &web_id)
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .remove_service(&project_id, &backend_id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn service_envelope_preserves_opaque_configuration_and_rejects_legacy() {
    let mut service = web();
    service.configuration.configuration = serde_json::json!({"plugin_field":{"arbitrary_key":42}});
    let value = serde_json::to_value(&service).unwrap();
    let restored: ProjectServiceDefinition = serde_json::from_value(value).unwrap();
    assert_eq!(restored, service);
    assert!(
        serde_json::from_value::<ProjectServiceConfiguration>(
            serde_json::json!({"serviceType":"web","startCommand":"node app"})
        )
        .is_err()
    );
}

#[test]
fn frozen_bundle_identity_and_envelope_version_are_required() {
    let mut service = web();
    service.bundle.digest = "".into();
    assert!(service.validate().is_err());
    service = web();
    service.format_version = 0;
    assert!(service.validate().is_err());
}

#[test]
fn change_selection_expands_dependencies_in_ready_order() {
    let project_id = ProjectId::from("project-services".to_string());
    let change_id = ChangeId::from("change-services".to_string());
    let attempt_id = AttemptId::from("attempt-services".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    store
        .create_service(project_id.clone(), web().configuration)
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            selected_service_ids: vec![ServiceId::parse("web").unwrap()],
            revision: 3,
            updated_at_ms: 10,
        })
        .unwrap();
    let basis = store
        .create_runtime_basis(
            &project_id,
            &change_id,
            attempt_id,
            Some("node-a".into()),
            11,
        )
        .unwrap();
    assert_eq!(
        basis.selected_service_ids,
        vec![ServiceId::parse("web").unwrap()]
    );
    assert_eq!(
        basis
            .effective_services
            .iter()
            .map(|service| service.id.as_str())
            .collect::<Vec<_>>(),
        vec!["backend", "web"]
    );
    assert_eq!(basis.selection_revision, 3);
}

#[test]
fn attempt_runtime_basis_allows_no_service_selection() {
    let project_id = ProjectId::from("project-no-services".to_string());
    let change_id = ChangeId::from("change-no-services".to_string());
    let attempt_id = AttemptId::from("attempt-no-services".to_string());
    let mut store = RuntimeStore::default();

    let basis = store
        .create_runtime_basis(&project_id, &change_id, attempt_id.clone(), None, 12)
        .expect("an Attempt does not require a Service");

    assert_eq!(basis.project_id, project_id);
    assert_eq!(basis.change_id, change_id);
    assert_eq!(basis.attempt_id, attempt_id);
    assert!(basis.selected_service_ids.is_empty());
    assert!(basis.effective_services.is_empty());
    assert_eq!(basis.node_runtime_basis, None);
    assert_eq!(basis.selection_revision, 0);

    store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    store
        .set_default_service_ids(&project_id, vec![ServiceId::parse("backend").unwrap()])
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            selected_service_ids: vec![ServiceId::parse("backend").unwrap()],
            revision: 1,
            updated_at_ms: 13,
        })
        .unwrap();
    for historical_node in [None, Some("legacy-node".into()), Some(String::new())] {
        let mut variant = store.clone();
        let mut expected = basis.clone();
        expected.node_runtime_basis = historical_node;
        expected.refresh_digest().unwrap();
        variant
            .runtime_basis_by_attempt
            .insert(attempt_id.clone(), expected.clone());
        let mut reopened: RuntimeStore =
            serde_json::from_value(serde_json::to_value(variant).unwrap()).unwrap();
        let resumed = reopened
            .create_runtime_basis_with::<RuntimeStoreError>(
                &project_id,
                &change_id,
                attempt_id.clone(),
                Some("changed-node".into()),
                14,
                |_| panic!("frozen empty graph cannot resolve current services"),
            )
            .unwrap();
        assert_eq!(resumed, expected);
        assert_eq!(reopened.runtime_basis(&attempt_id), Some(expected));
        assert!(
            reopened
                .services_for_runtime_start(&project_id, &change_id, &attempt_id, None)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn new_nonempty_graph_requires_real_node_basis() {
    let project = ProjectId::from("project-node-required".to_string());
    let change = ChangeId::from("change-node-required".to_string());
    let attempt = AttemptId::from("attempt-node-required".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project.clone(), backend().configuration)
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project.clone(),
            change_id: change.clone(),
            selected_service_ids: vec![ServiceId::parse("backend").unwrap()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    for invalid in [None, Some(String::new())] {
        assert!(
            store
                .create_runtime_basis(&project, &change, attempt.clone(), invalid, 2,)
                .is_err()
        );
        assert!(store.runtime_basis(&attempt).is_none());
    }
    let basis = store
        .create_runtime_basis(&project, &change, attempt, Some("node-digest".into()), 3)
        .unwrap();
    assert_eq!(basis.node_runtime_basis.as_deref(), Some("node-digest"));
}

#[test]
fn missing_dependencies_are_rejected_before_catalog_change() {
    let project_id = ProjectId::from("project-invalid".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project_id.clone(), backend().configuration)
        .unwrap();
    let mut invalid = web();
    invalid.depends_on_service_ids = vec![ServiceId::parse("missing").unwrap()];
    assert!(
        store
            .create_service(project_id.clone(), invalid.configuration)
            .unwrap_err()
            .to_string()
            .contains("missing service")
    );

    let mut backend_cycle = backend();
    backend_cycle.depends_on_service_ids = vec![ServiceId::parse("web").unwrap()];
    assert!(
        store
            .update_service(
                project_id,
                backend_cycle.id.clone(),
                backend_cycle.configuration
            )
            .unwrap_err()
            .to_string()
            .contains("missing service")
    );
}

#[test]
fn store_round_trips_services_selection_basis_and_bindings() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("runtime.json");
    let project_id = ProjectId::from("project-roundtrip".to_string());
    let change_id = ChangeId::from("change-roundtrip".to_string());
    let attempt_id = AttemptId::from("attempt-roundtrip".to_string());
    let mut store = RuntimeStore::default();
    let service = backend();
    store
        .create_service(project_id.clone(), service.configuration.clone())
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            selected_service_ids: vec![service.id.clone()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let basis = store
        .create_runtime_basis(
            &project_id,
            &change_id,
            attempt_id.clone(),
            Some("node-b".into()),
            2,
        )
        .unwrap();
    let binding = AttemptServiceBinding::new(&basis, &service, PathBuf::from("/repo/worktree"));
    store.put_binding(binding.clone());
    let identity =
        crate::managed_storage::Identity::project("project.runtime", project_id.as_str(), 12);
    let owner = crate::managed_storage::ManagedJson::create(&path, identity.clone(), store, {
        let project_id = project_id.clone();
        move |value: &RuntimeStore| value.validate_storage(&project_id)
    })
    .unwrap();
    drop(owner);
    let loaded: RuntimeStore =
        crate::managed_storage::read_current(&path, &identity, |value: &RuntimeStore| {
            value.validate_storage(&project_id)
        })
        .unwrap()
        .value;
    assert_eq!(loaded.services(&project_id), vec![service]);
    assert_eq!(loaded.runtime_basis(&attempt_id), Some(basis));
    assert_eq!(loaded.bindings_for_attempt(&attempt_id), vec![binding]);
}

#[test]
fn diagnostics_keep_optional_error_id_inside_opaque_data_on_owner_reopen() {
    use std::collections::BTreeSet;

    let directory = tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project_id = ProjectId::from("diagnostic-roundtrip".to_string());
    crate::project_storage::ProjectDatabase::create(&path, &project_id).unwrap();
    let new_error = crate::error::ErrorScope::named("previewServiceStartupFailed")
        .message("startup diagnostic");
    let error_id = new_error
        .error_id()
        .expect("source errors have identity")
        .to_owned();
    let new_diagnostic = serde_json::json!({
        "code": new_error.code,
        "data": new_error.diagnostic_data(),
        "message": new_error.technical_detail,
    });
    let old_diagnostic = serde_json::json!({
        "code": new_error.code,
        "data": {"sources": [], "technicalDetail": "historical diagnostic"},
        "message": "historical diagnostic",
    });
    let identity = RuntimeStore::storage_identity(&project_id);
    let owner = crate::configuration_storage::SqliteConfiguration::open(&path, identity.clone(), {
        let project_id = project_id.clone();
        move |value: &RuntimeStore| value.validate_storage(&project_id)
    })
    .unwrap();
    let initial = owner.verified_snapshot().unwrap();
    owner
        .update(&initial.revision, |store| {
            store.set_workspace_command(project_id.clone(), "pnpm setup".into())?;
            for (attempt, diagnostic, detail) in [
                ("attempt:new", new_diagnostic.clone(), "startup diagnostic"),
                (
                    "attempt:old",
                    old_diagnostic.clone(),
                    "historical diagnostic",
                ),
            ] {
                let attempt_id = AttemptId::from(attempt.to_string());
                let mut run = store
                    .begin_workspace_preparation(
                        &project_id,
                        &attempt_id,
                        std::path::Path::new("/workspace"),
                        &crate::runtime::WorkspacePreparationBasis {
                            workspace_id: "w".to_owned().into(),
                            revision: 1,
                        },
                        "node-1".into(),
                        10,
                    )?
                    .ok_or("Workspace preparation was not started")?;
                run.status = WorkspacePreparationStatus::Failed;
                run.finished_at_ms = Some(11);
                run.error = Some(detail.into());
                run.diagnostic = Some(diagnostic);
                store.finish_workspace_preparation(run)?;
            }
            Ok(())
        })
        .unwrap();
    drop(owner);

    let configuration_row = |path: &std::path::Path| {
        let db = rusqlite::Connection::open(path).unwrap();
        let row = db
            .query_row(
                "SELECT envelope,checksum FROM configuration_values WHERE kind=?1",
                [&identity.kind],
                |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, String>(1)?)),
            )
            .unwrap();
        let version = db
            .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
            .unwrap();
        (row, version)
    };
    let (before_read, layout_version) = configuration_row(&path);
    assert_eq!(
        layout_version,
        crate::project_storage::PROJECT_LAYOUT_VERSION
    );
    let envelope: serde_json::Value = serde_json::from_slice(&before_read.0).unwrap();
    assert_eq!(envelope["kind"], identity.kind);
    assert!(envelope.get("schemaVersion").is_none());

    let reopened =
        crate::configuration_storage::SqliteConfiguration::open(&path, identity.clone(), {
            let project_id = project_id.clone();
            move |value: &RuntimeStore| value.validate_storage(&project_id)
        })
        .unwrap();
    let restored = reopened.verified_snapshot().unwrap().value;
    drop(reopened);
    let (after_read, reopened_layout_version) = configuration_row(&path);
    assert_eq!(
        after_read, before_read,
        "readback must not rewrite the Runtime row"
    );
    assert_eq!(reopened_layout_version, layout_version);
    let verify = rusqlite::Connection::open(&path).unwrap();
    crate::project_storage::ProjectDatabase::verify(&verify, &project_id).unwrap();
    assert_eq!(restored.workspace_command(&project_id), "pnpm setup");

    let current = restored
        .workspace_preparation(&AttemptId::from("attempt:new".to_string()))
        .unwrap();
    let current = current.diagnostic.unwrap();
    let root = current.as_object().unwrap();
    assert_eq!(
        root.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        ["code", "data", "message"].into_iter().collect()
    );
    assert_eq!(current["data"]["errorId"], error_id);
    assert_eq!(current["data"]["technicalDetail"], "startup diagnostic");
    assert_eq!(current["message"], "startup diagnostic");

    let historical = restored
        .workspace_preparation(&AttemptId::from("attempt:old".to_string()))
        .unwrap();
    let historical = historical.diagnostic.unwrap();
    let root = historical.as_object().unwrap();
    assert_eq!(
        root.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        ["code", "data", "message"].into_iter().collect()
    );
    assert!(historical["data"].get("errorId").is_none());
    assert_eq!(
        historical["data"]["technicalDetail"],
        "historical diagnostic"
    );
    assert_eq!(historical["message"], "historical diagnostic");
}

#[test]
fn historical_nonempty_empty_node_is_readable_but_cannot_enter_execution() {
    let project = ProjectId::from("project-historical-node".to_string());
    let change = ChangeId::from("change-historical-node".to_string());
    let attempt = AttemptId::from("attempt-historical-node".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project.clone(), backend().configuration)
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project.clone(),
            change_id: change.clone(),
            selected_service_ids: vec![ServiceId::parse("backend").unwrap()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    store
        .create_runtime_basis(
            &project,
            &change,
            attempt.clone(),
            Some("real-node".into()),
            2,
        )
        .unwrap();
    let mut historical_basis = store.runtime_basis(&attempt).unwrap();
    historical_basis.node_runtime_basis = Some(String::new());
    historical_basis.refresh_digest().unwrap();
    store
        .runtime_basis_by_attempt
        .insert(attempt.clone(), historical_basis.clone());
    let historical = serde_json::to_value(store).unwrap();
    let mut reopened: RuntimeStore = serde_json::from_value(historical).unwrap();
    assert_eq!(
        reopened
            .runtime_basis(&attempt)
            .unwrap()
            .node_runtime_basis
            .as_deref(),
        Some("")
    );
    for input in [None, Some(String::new())] {
        assert!(
            reopened
                .create_runtime_basis(&project, &change, attempt.clone(), input, 3,)
                .is_err()
        );
    }
    assert_eq!(reopened.runtime_basis(&attempt), Some(historical_basis));
}

#[test]
fn service_change_invalidates_only_its_setup_qualification() {
    let project_id = ProjectId::from("project-setup".to_string());
    let service = backend();
    let service_id = service.id.clone();
    let mut store = RuntimeStore::default();
    store
        .create_service(project_id.clone(), service.configuration.clone())
        .unwrap();
    store.put_setup_qualification(ProjectSetupQualification {
        project_id: project_id.clone(),
        service_id: service_id.clone(),
        target_ref: "main".into(),
        service_digest: service.qualification_digest().unwrap(),
        setup_basis: "basis".into(),
        node_runtime_basis: "node-basis".into(),
        test_run_id: "run".into(),
        passed_at_ms: 1,
    });
    let mut changed = service;
    changed.configuration.configuration["start"] = serde_json::json!("pnpm start");
    store
        .update_service(
            project_id.clone(),
            service_id.clone(),
            changed.configuration,
        )
        .unwrap();
    assert!(
        store
            .setup_qualification(&project_id, &service_id)
            .is_none()
    );
}

#[test]
fn service_qualification_is_configuration_scoped_not_branch_or_material_scoped() {
    let service = backend();
    let mut qualification = ProjectSetupQualification {
        project_id: ProjectId::from("project".to_string()),
        service_id: service.id.clone(),
        target_ref: "main".into(),
        service_digest: service.qualification_digest().unwrap(),
        setup_basis: "old-lockfile".into(),
        node_runtime_basis: "node".into(),
        test_run_id: "passed-run".into(),
        passed_at_ms: 1,
    };
    assert!(service.has_valid_qualification(Some(&qualification), Some("node")));
    qualification.target_ref = "feature/new-branch".into();
    qualification.setup_basis = "new-lockfile".into();
    assert!(service.has_valid_qualification(Some(&qualification), Some("node")));
    assert!(!service.has_valid_qualification(Some(&qualification), Some("other-node")));
    assert!(!service.has_valid_qualification(Some(&qualification), None));
    assert!(!service.has_valid_qualification(None, Some("node")));
    let mut changed = service.clone();
    changed.configuration.configuration["start"] = serde_json::json!("different-command");
    assert!(!changed.has_valid_qualification(Some(&qualification), Some("node")));
    qualification.service_id = ServiceId::parse("other").unwrap();
    assert!(!service.has_valid_qualification(Some(&qualification), Some("node")));
}

#[test]
fn preparation_basis_binds_opaque_configuration_and_workspace() {
    let root = tempdir().unwrap();
    let service = web();
    let basis = setup_material_basis(root.path(), &service).unwrap();
    let mut changed = service.clone();
    changed.configuration.configuration["start"] = serde_json::json!("other");
    assert_ne!(basis, setup_material_basis(root.path(), &changed).unwrap());
}

#[test]
fn legacy_service_store_is_rejected_without_modifying_original() {
    let root = tempdir().unwrap();
    let path = root.path().join("runtime.json");
    let bytes = r#"{"schemaVersion":7}"#;
    std::fs::write(&path, bytes).unwrap();
    let identity = crate::managed_storage::Identity::project("project.runtime", "legacy", 12);
    assert!(
        crate::managed_storage::read_current::<RuntimeStore>(&path, &identity, |_| Ok(())).is_err()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), bytes);
}

#[test]
fn runtime_identity_is_per_attempt_and_service() {
    let project = ProjectId::from("project-runtime".to_string());
    let attempt = AttemptId::from("attempt-runtime".to_string());
    let backend = runtime_instance_name(&project, &attempt, &ServiceId::parse("backend").unwrap());
    let web = runtime_instance_name(&project, &attempt, &ServiceId::parse("web").unwrap());
    assert_ne!(backend, web);
    assert_eq!(
        backend,
        runtime_instance_name(&project, &attempt, &ServiceId::parse("backend").unwrap())
    );
}

#[test]
fn verification_basis_invalidates_evidence_when_material_or_runtime_changes() {
    let original = verification_basis("material:a", "runtime:a");
    assert_eq!(original, verification_basis("material:a", "runtime:a"));
    assert_ne!(original, verification_basis("material:b", "runtime:a"));
    assert_ne!(original, verification_basis("material:a", "runtime:b"));
}

#[test]
fn runtime_digest_preserves_serialization_failure_and_can_retry() {
    use crate::error::{ErrorInput, ErrorScope};
    let invalid = std::collections::BTreeMap::from([(vec![1_u8], "value")]);
    let error = ErrorInput::from(digest_serializable("runtime-test", &invalid).unwrap_err());
    assert!(error.find_source::<serde_json::Error>().is_some());
    let projected = ErrorScope::named("previewServiceStartupFailed").capture(error);
    assert!(
        projected.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|source| source["message"] == "key must be a string")
    );
    let valid = std::collections::BTreeMap::from([("key", "value")]);
    assert_eq!(
        digest_serializable("runtime-test", &valid).unwrap(),
        digest_serializable("runtime-test", &valid).unwrap()
    );
}

#[test]
fn invalid_default_target_input_is_rejected_without_reclassifying_stored_validation() {
    let project = ProjectId::from("project:rejection".to_owned());
    let mut store = RuntimeStore::default();
    let missing = ServiceId::parse("missing").unwrap();
    let error = store
        .set_default_service_ids(&project, vec![missing.clone()])
        .unwrap_err();
    assert!(crate::error::ErrorInput::source(error).is_rejection());
    assert!(store.default_service_ids(&project).is_empty());
    store
        .default_service_ids_by_project
        .insert(project, vec![missing]);
    let error = store.validate_workspace_defaults().unwrap_err();
    assert!(!crate::error::ErrorInput::source(error).is_rejection());
}

const HISTORICAL_BASIS_DIGEST: &str =
    "sha256:bc64ccdb3e188d8723ea99f4ed6583d7564fcdeac083bb98dba318ab537e28b0";

#[test]
fn formal_v1_digests_resume_existing_attempts_and_identify_new_inputs() {
    let project = ProjectId::from("project-digest-switch".to_string());
    let change = ChangeId::from("change-digest-switch".to_string());
    let empty_change = ChangeId::from("change-digest-switch-empty".to_string());
    let existing = AttemptId::from("attempt-existing".to_string());
    let empty = AttemptId::from("attempt-empty".to_string());
    let formal_basis_digest = |basis: &AttemptRuntimeBasis| {
        digest_serializable(
            "sdable-attempt-runtime-basis-v1",
            &(
                &basis.project_id,
                &basis.change_id,
                &basis.attempt_id,
                basis.runtime_revision,
                basis.selection_revision,
                &basis.selected_service_ids,
                &basis.effective_services,
                &basis.node_runtime_basis,
            ),
        )
        .unwrap()
    };
    let mut store = RuntimeStore::default();
    store
        .create_service(project.clone(), backend().configuration)
        .unwrap();
    store
        .create_service(project.clone(), web().configuration)
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project.clone(),
            change_id: change.clone(),
            selected_service_ids: vec![ServiceId::parse("web").unwrap()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            inherit_project_defaults: false,
            project_id: project.clone(),
            change_id: empty_change.clone(),
            selected_service_ids: Vec::new(),
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let frozen = store
        .create_runtime_basis(
            &project,
            &change,
            existing.clone(),
            Some("node-a".into()),
            2,
        )
        .unwrap();
    assert_eq!(frozen.digest, formal_basis_digest(&frozen));
    for service in &frozen.effective_services {
        assert_eq!(
            service.digest().unwrap(),
            digest_serializable("sdable-service-v1", service).unwrap()
        );
    }
    let frozen_empty = store
        .create_runtime_basis(&project, &empty_change, empty.clone(), None, 3)
        .unwrap();
    assert!(frozen_empty.effective_services.is_empty());
    assert!(frozen_empty.node_runtime_basis.is_none());

    let historical_digest = HISTORICAL_BASIS_DIGEST.to_string();
    assert_ne!(historical_digest, formal_basis_digest(&frozen));
    store
        .runtime_basis_by_attempt
        .get_mut(&existing)
        .unwrap()
        .digest = historical_digest.clone();
    let directory = tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let identity = RuntimeStore::storage_identity(&project);
    let owner = crate::configuration_storage::SqliteConfiguration::open(&path, identity.clone(), {
        let project = project.clone();
        move |value: &RuntimeStore| value.validate_storage(&project)
    })
    .unwrap();
    let initial = owner.verified_snapshot().unwrap();
    owner
        .update(&initial.revision, |value| {
            *value = store;
            Ok(())
        })
        .unwrap();
    drop(owner);
    crate::project_storage::close_project_storage(&path).unwrap();
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .unwrap();
    }
    let copy_path = directory.path().join("project-copy.sqlite3");
    std::fs::copy(&path, &copy_path).unwrap();
    let verify = rusqlite::Connection::open(&copy_path).unwrap();
    crate::project_storage::ProjectDatabase::verify(&verify, &project).unwrap();
    drop(verify);
    let mut reopened: RuntimeStore = {
        let copied =
            crate::configuration_storage::SqliteConfiguration::open(&copy_path, identity, {
                let project = project.clone();
                move |value: &RuntimeStore| value.validate_storage(&project)
            })
            .unwrap();
        copied.verified_snapshot().unwrap().value
    };

    let resumed = reopened
        .create_runtime_basis(
            &project,
            &change,
            existing.clone(),
            Some("node-a".into()),
            4,
        )
        .unwrap();
    assert_eq!(resumed.digest, historical_digest);
    assert_eq!(reopened.runtime_basis(&existing), Some(resumed));
    assert_eq!(
        reopened
            .services_for_runtime_start(&project, &change, &existing, None)
            .unwrap(),
        frozen.effective_services
    );
    let resumed_empty = reopened
        .create_runtime_basis(&project, &empty_change, empty.clone(), None, 5)
        .unwrap();
    assert_eq!(resumed_empty, frozen_empty);
    assert!(reopened.bindings_for_attempt(&empty).is_empty());

    let fresh = AttemptId::from("attempt-fresh".to_string());
    let current = reopened
        .create_runtime_basis(&project, &change, fresh.clone(), Some("node-a".into()), 6)
        .unwrap();
    assert_eq!(
        current.effective_services,
        vec![backend(), web()],
        "the new Attempt freezes the actual selected dependency closure"
    );
    assert_eq!(current.digest, formal_basis_digest(&current));
    assert_ne!(current.digest, historical_digest);

    for service in &current.effective_services {
        let mut binding =
            AttemptServiceBinding::new(&current, service, PathBuf::from("/workspace"));
        binding.state = ServiceRuntimeState::Stopped;
        reopened.put_binding(binding);
    }
    let changed = reopened
        .create_runtime_basis(&project, &change, fresh, Some("node-b".into()), 7)
        .unwrap();
    assert_eq!(changed.runtime_revision, current.runtime_revision + 1);
    assert_eq!(changed.digest, formal_basis_digest(&changed));
    assert_ne!(changed.digest, current.digest);
}
