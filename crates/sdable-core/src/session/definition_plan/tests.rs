#![cfg(test)]
use super::*;
use crate::{
    project_storage::ProjectDatabase,
    session::{SessionStore, tests::open_project_session_with_turn},
};

#[test]
fn material_generation_settlement_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("plan-project".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_path_buf(),
        common: dir.path().join("git"),
        commit: "abc".into(),
    };
    repo.register_material_generation("owner", "generation", "request", &basis)
        .unwrap();
    assert_eq!(repo.outstanding_material_generations().unwrap().len(), 1);
    assert_eq!(
        repo.material_generation("owner").unwrap().unwrap().phase,
        DefinitionMaterialPhase::Registered
    );
    assert!(
        repo.with_active_material_generation(
            "owner",
            "generation",
            |_| Ok::<_, ProjectStorageError>(())
        )
        .is_err()
    );
    assert!(
        repo.publish_material_generation("owner", "generation", |_| Err::<(), _>(fail(
            "publication failed"
        )))
        .is_err()
    );
    assert!(
        !repo
            .material_generation("owner")
            .unwrap()
            .unwrap()
            .record_published
    );
    repo.publish_material_generation("owner", "generation", |_| Ok::<_, ProjectStorageError>(()))
        .unwrap();
    assert!(
        repo.material_generation("owner")
            .unwrap()
            .unwrap()
            .record_published
    );
    assert!(
        repo.register_material_generation("owner", "next", "request2", &basis)
            .is_err()
    );
    assert!(
        repo.settle_material_generation_with("owner", "generation", "cleanup", |_| Ok::<
            _,
            ProjectStorageError,
        >(()))
        .is_err()
    );
    repo.close_material_generation("owner", "generation", "cleanup")
        .unwrap();
    assert!(
        repo.close_material_generation("owner", "generation", "different")
            .is_err()
    );
    assert!(
        repo.with_active_material_generation(
            "owner",
            "generation",
            |_| Ok::<_, ProjectStorageError>(())
        )
        .is_err()
    );
    assert!(
        repo.mark_material_cleanup_proven("owner", "generation", "cleanup", |_| Err::<(), _>(
            fail("injected cleanup failure")
        ))
        .is_err()
    );
    drop(repo);
    let mut repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    assert_eq!(
        repo.material_generation("owner").unwrap().unwrap().phase,
        DefinitionMaterialPhase::Closing
    );
    let persisted = repo.material_generation("owner").unwrap().unwrap();
    assert_eq!(persisted.basis, basis);
    assert_eq!(persisted.cleanup_request.as_deref(), Some("cleanup"));
    assert!(persisted.record_published);
    repo.mark_material_cleanup_proven("owner", "generation", "cleanup", |_| {
        Ok::<_, ProjectStorageError>(())
    })
    .unwrap();
    drop(repo);
    let mut repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    assert_eq!(
        repo.material_generation("owner").unwrap().unwrap().phase,
        DefinitionMaterialPhase::CleanupProven
    );
    let primary =
        crate::error::ErrorScope::named("projectPreparation").message("original cleanup error");
    let original_id = primary.error_id().unwrap().to_owned();
    let returned: crate::error::ErrorInput = repo
        .settle_material_generation_with("owner", "generation", "cleanup", |_| {
            Err(primary.clone().into())
        })
        .unwrap_err();
    assert_eq!(
        crate::error::ErrorScope::named("projectPreparation")
            .capture(returned)
            .error_id(),
        Some(original_id.as_str())
    );
    assert_eq!(
        repo.material_generation("owner").unwrap().unwrap().phase,
        DefinitionMaterialPhase::CleanupProven
    );
    repo.mark_material_cleanup_proven("owner", "generation", "cleanup", |_| {
        Ok::<_, ProjectStorageError>(())
    })
    .unwrap();
    repo.settle_material_generation_with("owner", "generation", "cleanup", |_| {
        Ok::<_, ProjectStorageError>(())
    })
    .unwrap();
    assert!(repo.material_generation("owner").unwrap().is_none());
    assert!(repo.outstanding_material_generations().unwrap().is_empty());
}

#[test]
fn cleanup_fence_excludes_a_stale_waiter_until_the_old_generation_is_settled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("generation-fence-project".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut cleanup = DefinitionPlanRepository::open(&path, &project).unwrap();
    let mut waiter = DefinitionPlanRepository::open(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_path_buf(),
        common: dir.path().join("git"),
        commit: "abc".into(),
    };
    cleanup
        .register_material_generation("owner", "g1", "request", &basis)
        .unwrap();
    cleanup
        .close_material_generation("owner", "g1", "cleanup")
        .unwrap();
    assert!(
        !cleanup
            .material_generation("owner")
            .unwrap()
            .unwrap()
            .record_published
    );
    cleanup
        .mark_material_cleanup_proven("owner", "g1", "cleanup", |_| {
            Ok::<_, ProjectStorageError>(())
        })
        .unwrap();
    let (start_tx, start_rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let (go_tx, go_rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        go_rx.recv().unwrap();
        start_tx.send(()).unwrap();
        let entered = waiter
            .with_active_material_generation("owner", "g1", |_| Ok::<_, ProjectStorageError>(()));
        done_tx.send(entered.is_err()).unwrap();
    });
    cleanup
        .settle_material_generation_with("owner", "g1", "cleanup", |_| {
            go_tx.send(()).unwrap();
            start_rx.recv().unwrap();
            assert!(
                done_rx
                    .recv_timeout(std::time::Duration::from_millis(100))
                    .is_err()
            );
            Ok::<_, ProjectStorageError>(())
        })
        .unwrap();
    assert!(
        done_rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap()
    );
    thread.join().unwrap();
    cleanup
        .register_material_generation("owner", "g2", "next", &basis)
        .unwrap();
    assert!(
        cleanup
            .with_active_material_generation("owner", "g1", |_| Ok::<_, ProjectStorageError>(()))
            .is_err()
    );
}

#[test]
fn repository_reads_follow_project_close_and_database_incarnation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("definition-plan-owner.sqlite");
    let project = ProjectId::from("definition-plan-owner".to_owned());
    let mut initial = SessionStore::default();
    let session = open_project_session_with_turn(&mut initial, &project, "t");
    SessionStore::create_project_database(&path, &project, &initial).unwrap();
    let session = session.id.as_str();
    let repository = DefinitionPlanRepository::open(&path, &project).unwrap();
    assert!(repository.linked_project_plans(session).unwrap().is_empty());

    crate::project_storage::close_project_storage(&path).unwrap();
    assert!(repository.linked_project_plans(session).is_err());
    crate::project_storage::activate_project_storage(&path).unwrap();

    let reopened = DefinitionPlanRepository::open(&path, &project).unwrap();
    crate::project_storage::replacement_fixture::displace_cached(&path, &path.with_extension("backup"));
    std::fs::write(&path, b"replacement").unwrap();
    assert!(reopened.linked_project_plans(session).is_err());
}

#[test]
fn repository_never_writes_to_a_replacement_database_incarnation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("definition-plan-replaced.sqlite");
    let project = ProjectId::from("definition-plan-replaced".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut repository = DefinitionPlanRepository::open(&path, &project).unwrap();

    crate::project_storage::replacement_fixture::displace_cached(&path, &path.with_extension("backup"));
    ProjectDatabase::create(&path, &project).unwrap();
    let basis = DefinitionMaterialBasis {
        source: dir.path().to_owned(), common: dir.path().to_owned(), commit: "head".to_owned(),
    };
    assert!(repository.register_material_generation("owner", "generation", "request", &basis).is_err());

    let db = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM definition_material_generations", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}
