#![cfg(test)]
use super::*;
use sdable_core::{Project, principle::PrincipleApplication};

#[test]
fn transfer_ignores_unreadable_unrelated_project() {
    for applied in [true, false] {
        let (directory, root, project, mut receipt) = setup(true, false);
        let other_source = directory.path().join("other");
        fs::create_dir_all(&other_source).unwrap();
        let git = crate::git::Git::new(crate::control_plane::process::command_executor());
        let other = crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
            &git.session(), &other_source, &root.join("projects"), true, true,
        ).unwrap();
        crate::project_data::prepare_new(&other).unwrap();
        let registry = SqliteConfiguration::open(
            database_path(&root),
            ProjectRegistry::storage_identity(),
            ProjectRegistry::validate_storage,
        )
        .unwrap();
        registry
            .update(&registry.snapshot().unwrap().revision, |value| {
                value
                    .register(other.clone())
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            })
            .unwrap();
        fs::rename(
            &other.management_path,
            other.management_path.with_extension("offline"),
        )
        .unwrap();
        let receipt_path = ProjectDataPaths::for_project(&project)
            .unwrap()
            .principles
            .with_extension("transfer.json");
        receipt.applied = applied;
        transfer::write_json(&receipt_path, &receipt, false).unwrap();
        let result = recover(&root, &git);
        result.unwrap();
        assert!(!receipt_path.exists());
        assert!(!root.join("global-principles.transfer.json").exists());
        if !applied {
            let global: PrincipleStore = crate::config_store::fixture_value(
                &database_path(&root),
                &PrincipleStore::global_storage_identity(),
            );
            let local: PrincipleStore = crate::config_store::fixture_value(
                &ProjectDataPaths::for_project(&project).unwrap().database,
                &PrincipleStore::storage_identity(&project.id),
            );
            assert!(
                !global
                    .records()
                    .iter()
                    .any(|value| value == &receipt.before)
            );
            assert!(local.records().iter().any(|value| value == &receipt.after));
        }
    }
}

fn setup(
    global_source: bool,
    destination_written: bool,
) -> (tempfile::TempDir, PathBuf, Project, PrincipleTransfer) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("application");
    let source = directory.path().join("project");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&root).unwrap();
    prepare_application(&root, &mut |_| Ok(())).unwrap();
    let git = crate::git::Git::new(crate::control_plane::process::command_executor());
    let project = crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
        &git.session(), &source, &root.join("projects"), true, true,
    ).unwrap();
    crate::project_data::prepare_new(&project).unwrap();
    let registry = SqliteConfiguration::open(
        database_path(&root),
        ProjectRegistry::storage_identity(),
        ProjectRegistry::validate_storage,
    )
    .unwrap();
    registry
        .update(&registry.snapshot().unwrap().revision, |value| {
            value
                .register(project.clone())
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
        .unwrap();
    let mut origin = PrincipleStore::default();
    let before = origin
        .create(
            if global_source {
                PrincipleScope::Global
            } else {
                PrincipleScope::Project {
                    project_id: project.id.clone(),
                }
            },
            PrincipleApplication::Base,
            "Before".into(),
            "Retained content".into(),
        )
        .unwrap();
    let mut after = before.clone();
    after.revision += 1;
    after.scope = if global_source {
        PrincipleScope::Project {
            project_id: project.id.clone(),
        }
    } else {
        PrincipleScope::Global
    };
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    let global = SqliteConfiguration::open(
        database_path(&root),
        PrincipleStore::global_storage_identity(),
        PrincipleStore::validate_application_storage,
    )
    .unwrap();
    let local = SqliteConfiguration::open(
        &paths.database,
        PrincipleStore::storage_identity(&project.id),
        PrincipleStore::validate_current,
    )
    .unwrap();
    let (source_store, target_store) = if global_source {
        (&global, &local)
    } else {
        (&local, &global)
    };
    source_store
        .update(&source_store.snapshot().unwrap().revision, |store| {
            *store = origin;
            Ok(())
        })
        .unwrap();
    if destination_written {
        target_store
            .update(&target_store.snapshot().unwrap().revision, |store| {
                store
                    .compare_exchange_record(None, Some(&after))
                    .map(|_| ())
            })
            .unwrap();
    }
    let receipt = PrincipleTransfer {
        schema_version: 1,
        project_id: project.id.clone(),
        before,
        after,
        applied: false,
    };
    fs::create_dir_all(&paths.config).unwrap();
    transfer::write_json(
        &paths.principles.with_extension("transfer.json"),
        &receipt,
        true,
    )
    .unwrap();
    transfer::write_json(
        &root.join("global-principles.transfer.json"),
        &TransferPointer {
            schema_version: 1,
            project_id: project.id.clone(),
        },
        true,
    )
    .unwrap();
    (directory, root, project, receipt)
}

#[test]
fn activated_app_recovers_original_transfer_after_partial_destination() {
    for global_source in [false, true] {
        for destination_written in [false, true] {
            let (_directory, root, project, receipt) = setup(global_source, destination_written);
            prepare_application(&root, &mut |_| Ok(())).unwrap();
            let global: PrincipleStore = crate::config_store::fixture_value(
                &database_path(&root),
                &PrincipleStore::global_storage_identity(),
            );
            let paths = ProjectDataPaths::for_project(&project).unwrap();
            let local: PrincipleStore = crate::config_store::fixture_value(
                &paths.database,
                &PrincipleStore::storage_identity(&project.id),
            );
            let (source, target) = if global_source {
                (&global, &local)
            } else {
                (&local, &global)
            };
            assert!(
                !source
                    .records()
                    .iter()
                    .any(|value| value.key == receipt.before.key)
            );
            assert_eq!(
                target
                    .records()
                    .iter()
                    .find(|value| value.key == receipt.after.key),
                Some(&receipt.after)
            );
            assert!(!paths.principles.with_extension("transfer.json").exists());
            assert!(!root.join("global-principles.transfer.json").exists());
            assert!(
                fs::read_dir(root.join("state/migrations"))
                    .unwrap()
                    .any(|entry| entry
                        .unwrap()
                        .file_name()
                        .to_string_lossy()
                        .starts_with("transfer-"))
            );
            prepare_application(&root, &mut |_| Ok(())).unwrap();
        }
    }
}

#[test]
fn unavailable_actual_transfer_dependency_keeps_original_request_and_global_data() {
    let (_directory, root, project, _receipt) = setup(true, false);
    let global_path = database_path(&root);
    let before = fs::read(&global_path).unwrap();
    let moved = project.management_path.with_extension("offline");
    fs::rename(&project.management_path, &moved).unwrap();
    assert!(prepare_application(&root, &mut |_| Ok(())).is_err());
    assert!(root.join("global-principles.transfer.json").exists());
    assert_eq!(fs::read(global_path).unwrap(), before);
    assert!(!project.management_path.exists());
}

#[test]
fn original_transfer_settles_before_removal_while_data_exists() {
    use sdable_core::project_storage::RemovalPhase;
    for quiesced in [false, true] {
        let (_directory, root, project, transfer) = setup(true, false);
        let mut removals =
            sdable_core::project_storage::ProjectRemovalStore::open(&database_path(&root)).unwrap();
        removals.begin(&project, "original-removal").unwrap();
        if quiesced {
            removals
                .confirm_quiesced(&project.id, "original-removal")
                .unwrap();
        }
        drop(removals);
        prepare_application(&root, &mut |_| Ok(())).unwrap();
        let local: PrincipleStore = crate::config_store::fixture_value(
            &ProjectDataPaths::for_project(&project).unwrap().database,
            &PrincipleStore::storage_identity(&project.id),
        );
        assert!(local.records().iter().any(|value| value == &transfer.after));
        assert!(!root.join("global-principles.transfer.json").exists());
        let mut removals =
            sdable_core::project_storage::ProjectRemovalStore::open(&database_path(&root)).unwrap();
        let pending = removals.pending(&project.id).unwrap().unwrap();
        assert_eq!(pending.request_id, "original-removal");
        assert_eq!(
            pending.phase,
            if quiesced {
                RemovalPhase::Quiesced
            } else {
                RemovalPhase::Requested
            }
        );
        if !quiesced {
            removals
                .confirm_quiesced(&project.id, "original-removal")
                .unwrap();
        }
        assert_eq!(
            removals
                .remove_data(&project.id, "original-removal")
                .unwrap()
                .phase,
            RemovalPhase::DataRemoved
        );
    }
}

#[test]
fn removal_after_data_deletion_begins_does_not_reopen_project_for_transfer() {
    for removed in [false, true] {
        let (_directory, root, project, _transfer) = setup(true, false);
        let mut removals =
            sdable_core::project_storage::ProjectRemovalStore::open(&database_path(&root)).unwrap();
        removals.begin(&project, "original-removal").unwrap();
        let receipt = removals
            .confirm_quiesced(&project.id, "original-removal")
            .unwrap();
        if removed {
            removals
                .remove_data(&project.id, "original-removal")
                .unwrap();
        }
        drop(removals);
        if !removed {
            let mut value = serde_json::to_value(receipt).unwrap();
            value["phase"] = serde_json::json!("removingData");
            let db = Connection::open(database_path(&root)).unwrap();
            db.execute("UPDATE project_removal_requests SET phase='removingData', receipt=?1 WHERE request_id='original-removal'", [value.to_string()]).unwrap();
        }
        let pointer = fs::read(root.join("global-principles.transfer.json")).unwrap();
        assert!(prepare_application(&root, &mut |_| Ok(())).is_err());
        assert_eq!(
            fs::read(root.join("global-principles.transfer.json")).unwrap(),
            pointer
        );
        if removed {
            assert!(
                !ProjectDataPaths::for_project(&project)
                    .unwrap()
                    .root
                    .exists()
            );
        }
    }
}

#[test]
fn pending_sequential_transfer_survives_independent_key_migrations() {
    for written in [false, true] {
        let (_dir, root, project, mut receipt) = setup(false, written);
        let paths = ProjectDataPaths::for_project(&project).unwrap();
        let legacy = format!("principle:project:{}:7", project.id.as_str());
        receipt.before.key = legacy.clone();
        receipt.after.key = legacy.clone();
        transfer::write_json(
            &paths.principles.with_extension("transfer.json"),
            &receipt,
            false,
        )
        .unwrap();
        for (path, identity, layout) in [
            (
                database_path(&root),
                PrincipleStore::global_storage_identity(),
                1,
            ),
            (
                paths.database.clone(),
                PrincipleStore::storage_identity(&project.id),
                10,
            ),
        ] {
            let db = Connection::open(path).unwrap();
            let mut current = configuration::read_value(&db, &identity).unwrap();
            current.value["nextId"] = serde_json::json!(7);
            for record in current.value["principles"].as_array_mut().unwrap() {
                record["key"] = if record["title"] == "ELI5" {
                    "principle:global:1"
                } else {
                    &legacy
                }
                .into();
            }
            configuration::write_snapshot(&db, &identity, &current).unwrap();
            if layout == 10 {
                crate::application_storage::principle_key_tests::strip_later_project_layouts(&db);
            }
            db.pragma_update(None, "user_version", layout).unwrap();
        }
        prepare_application(&root, &mut |_| Ok(())).unwrap();
        let global: PrincipleStore = crate::config_store::fixture_value(
            &database_path(&root),
            &PrincipleStore::global_storage_identity(),
        );
        let local: PrincipleStore = crate::config_store::fixture_value(
            &paths.database,
            &PrincipleStore::storage_identity(&project.id),
        );
        assert!(local.records().is_empty());
        let item = global
            .records()
            .iter()
            .find(|r| r.matches_key(&legacy))
            .unwrap();
        assert_ne!(item.key, legacy);
        assert_eq!(item.revision, receipt.after.revision);
        assert!(!paths.principles.with_extension("transfer.json").exists());
    }
}
