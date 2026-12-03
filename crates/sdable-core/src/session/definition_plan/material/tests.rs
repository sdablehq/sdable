#![cfg(test)]
use super::*;
use crate::project_storage::ProjectDatabase;

#[test]
fn slow_owner_cleanup_does_not_block_another_owners_material_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:material-owner-isolation".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut a = DefinitionPlanRepository::open(&path, &project).unwrap();
    let mut b = DefinitionPlanRepository::open(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_owned(),
        common: dir.path().join("git"),
        commit: "original".into(),
    };
    a.register_material_generation("a", "generation-a", "request-a", &basis)
        .unwrap();
    a.close_material_generation("a", "generation-a", "cleanup-a")
        .unwrap();
    a.mark_material_cleanup_proven("a", "generation-a", "cleanup-a", |_| {
        Ok::<_, ProjectStorageError>(())
    })
    .unwrap();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let cleanup = std::thread::spawn(move || {
        a.settle_material_generation_with("a", "generation-a", "cleanup-a", |_| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Err::<(), _>(fail("External cleanup interrupted"))
        })
    });
    entered_rx.recv().unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let other = std::thread::spawn(move || {
        let result = (|| {
            b.register_material_generation("b", "generation-b", "request-b", &basis)?;
            b.publish_material_generation("b", "generation-b", |_| {
                Ok::<_, ProjectStorageError>(())
            })?;
            b.with_active_material_generation("b", "generation-b", |_| {
                Ok::<_, ProjectStorageError>(())
            })?;
            b.close_material_generation("b", "generation-b", "cleanup-b")?;
            b.mark_material_cleanup_proven("b", "generation-b", "cleanup-b", |_| {
                Ok::<_, ProjectStorageError>(())
            })?;
            b.settle_material_generation_with("b", "generation-b", "cleanup-b", |_| {
                Ok::<_, ProjectStorageError>(())
            })?;
            assert!(b.material_generation("b")?.is_none());
            Ok::<_, ProjectStorageError>(())
        })();
        done_tx.send(result).unwrap();
    });
    let progressed = done_rx.recv_timeout(std::time::Duration::from_secs(1));
    release_tx.send(()).unwrap();
    assert!(cleanup.join().unwrap().is_err());
    other.join().unwrap();
    assert!(
        progressed.is_ok(),
        "B must finish its material lifecycle while A's cleanup callback is held"
    );
    progressed.unwrap().unwrap();
    let mut recovered = DefinitionPlanRepository::open(&path, &project).unwrap();
    let retained = recovered.material_generation("a").unwrap().unwrap();
    assert_eq!(retained.phase, DefinitionMaterialPhase::CleanupProven);
    assert_eq!(retained.request_id, "request-a");
    assert_eq!(retained.cleanup_request.as_deref(), Some("cleanup-a"));
    recovered
        .settle_material_generation_with("a", "generation-a", "cleanup-a", |_| {
            Ok::<_, ProjectStorageError>(())
        })
        .unwrap();
    assert!(recovered.material_generation("a").unwrap().is_none());
}

#[test]
fn active_use_still_fences_same_owner_close_through_a_database_path_alias() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:material-owner-exclusion".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut active = DefinitionPlanRepository::open(&path, &project).unwrap();
    let alias = dir.path().join(".").join("project.sqlite3");
    let mut closer = DefinitionPlanRepository::open(&alias, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_owned(),
        common: dir.path().join("git"),
        commit: "original".into(),
    };
    active
        .register_material_generation("owner", "g1", "request", &basis)
        .unwrap();
    active
        .publish_material_generation("owner", "g1", |_| Ok::<_, ProjectStorageError>(()))
        .unwrap();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let user = std::thread::spawn(move || {
        active.with_active_material_generation("owner", "g1", |_| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok::<_, ProjectStorageError>(())
        })
    });
    entered_rx.recv().unwrap();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let close = std::thread::spawn(move || {
        started_tx.send(()).unwrap();
        let result = closer.close_material_generation("owner", "g1", "cleanup");
        done_tx.send(result).unwrap();
    });
    started_rx.recv().unwrap();
    let premature = done_rx.recv_timeout(std::time::Duration::from_millis(100));
    release_tx.send(()).unwrap();
    user.join().unwrap().unwrap();
    close.join().unwrap();
    assert!(premature.is_err(), "closing must wait for the same owner");
    done_rx.recv().unwrap().unwrap();
    let mut recovered = DefinitionPlanRepository::open(&path, &project).unwrap();
    assert_eq!(
        recovered
            .material_generation("owner")
            .unwrap()
            .unwrap()
            .phase,
        DefinitionMaterialPhase::Closing
    );
    assert!(
        recovered
            .with_active_material_generation("owner", "g1", |_| {
                Ok::<_, ProjectStorageError>(())
            })
            .is_err()
    );
}

#[test]
fn every_material_callback_can_commit_another_domain_without_losing_generation_recovery() {
    use crate::authority::{CommandId, CreateChangeInput};
    use crate::authority_storage::AuthorityRepository;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:material-short-transactions".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut material = DefinitionPlanRepository::open(&path, &project).unwrap();
    let mut authority = AuthorityRepository::open_project(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_owned(),
        common: dir.path().join("git"),
        commit: "registered-commit".into(),
    };
    material
        .register_material_generation("owner", "generation", "request", &basis)
        .unwrap();
    let mut write = |id: &str| {
        authority
            .create_change(
                &project,
                CommandId::from(id.to_owned()),
                CreateChangeInput {
                    title: id.into(),
                    description: "Committed during external material work".into(),
                    ..Default::default()
                },
            )
            .map_err(fail)
    };
    let first = material
        .publish_material_generation("owner", "generation", |_| write("publish"))
        .unwrap();
    let second = material
        .with_active_material_generation("owner", "generation", |_| write("use"))
        .unwrap();
    material
        .close_material_generation("owner", "generation", "cleanup")
        .unwrap();
    assert!(
        material
            .mark_material_cleanup_proven("owner", "generation", "cleanup", |_| {
                write("failed-proof")?;
                Err::<(), _>(fail("External cleanup failed"))
            })
            .is_err()
    );
    let retained = material.material_generation("owner").unwrap().unwrap();
    assert_eq!(retained.phase, DefinitionMaterialPhase::Closing);
    assert_eq!(retained.generation, "generation");
    assert_eq!(retained.cleanup_request.as_deref(), Some("cleanup"));
    let third = material
        .mark_material_cleanup_proven("owner", "generation", "cleanup", |_| write("proof"))
        .unwrap();
    material
        .settle_material_generation_with("owner", "generation", "cleanup", |_| {
            write("settle").map(|_| ())
        })
        .unwrap();
    assert!(material.material_generation("owner").unwrap().is_none());
    for record in [first, second, third] {
        assert!(authority.change(&project, &record.id).is_ok());
    }
}

#[test]
fn failed_state_commit_keeps_original_generation_for_published_file_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:material-publication-recovery".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_owned(),
        common: dir.path().join("git"),
        commit: "original".into(),
    };
    repo.register_material_generation("owner", "generation", "request", &basis)
        .unwrap();
    let control = ProjectDatabase::open(&path, &project).unwrap();
    crate::project_storage::service::configure_test_writer(&control,
        "CREATE TEMP TRIGGER refuse_publication BEFORE UPDATE ON definition_material_generations BEGIN SELECT RAISE(ABORT,'publication commit failed'); END;"
    ).unwrap();
    let record = dir.path().join("published-record");
    let failure: Result<(), ProjectStorageError> =
        repo.publish_material_generation("owner", "generation", |_| {
            std::fs::write(&record, "generation").map_err(fail)
        });
    assert!(failure.is_err());
    drop(repo);
    let mut repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let retained = repo.material_generation("owner").unwrap().unwrap();
    assert_eq!(retained.phase, DefinitionMaterialPhase::Registered);
    assert_eq!(retained.generation, "generation");
    assert_eq!(retained.request_id, "request");
    assert!(!retained.record_published);
    let control = ProjectDatabase::open(&path, &project).unwrap();
    crate::project_storage::service::configure_test_writer(
        &control,
        "DROP TRIGGER refuse_publication;",
    )
    .unwrap();
    repo.publish_material_generation("owner", "generation", |_| {
        assert_eq!(std::fs::read_to_string(&record).unwrap(), "generation");
        Ok::<_, ProjectStorageError>(())
    })
    .unwrap();
    let active = repo.material_generation("owner").unwrap().unwrap();
    assert_eq!(active.phase, DefinitionMaterialPhase::Active);
    assert_eq!(active.generation, retained.generation);
    assert!(active.record_published);
}
