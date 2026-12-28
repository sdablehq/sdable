#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    managed_storage::WriterLease,
    project_storage::{
        ProjectDataPaths, activate_project_storage, close_project_storage, project_lease_path,
    },
};
use std::{sync::mpsc, time::Duration};

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Controlled fixture drives the production async phase router on its own worker."
)]
fn phase_router_drains_actual_writer_before_removal_and_reopens_original_tail() {
    for host_close in [true, false] {
        let fixture = IntakeFixture::new();
        let project = fixture.register(true).unwrap();
        let paths = ProjectDataPaths::for_project(&project).unwrap();
        activate_project_storage(&paths.database).unwrap();
        let receipt = fixture
            .removals
            .lock()
            .unwrap()
            .begin(&project, "draining-removal")
            .unwrap();
        if !host_close {
            fixture
                .removals
                .lock()
                .unwrap()
                .confirm_quiesced(&project.id, &receipt.request_id)
                .unwrap();
        }
        let mut repo = AuthorityRepository::open_project(&paths.database, &project.id).unwrap();
        let draft = repo
            .create_change(
                &project.id,
                CommandId::from("before-removal".to_owned()),
                CreateChangeInput {
                    title: "Before".into(),
                    description: "Before".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let mut late_repo =
            AuthorityRepository::open_project(&paths.database, &project.id).unwrap();
        let writer_project = project.id.clone();
        let writer_draft = draft.clone();
        let (admitted, admission) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let writer = std::thread::spawn(move || {
            let command = CommandId::from("admitted-removal-write".to_owned());
            let mut tx = repo
                .begin_change(&writer_project, &writer_draft.id, &[command.clone()], &[])
                .unwrap();
            tx.update_change_draft(
                &writer_project,
                &writer_draft.id,
                command,
                writer_draft.revision,
                "After".into(),
                "After".into(),
                vec![],
                vec![],
                vec![],
                writer_draft.destination_ref.clone(),
            )
            .unwrap();
            admitted.send(()).unwrap();
            released.recv_timeout(Duration::from_secs(10)).unwrap();
            tx.commit().unwrap();
        });
        admission.recv_timeout(Duration::from_secs(5)).unwrap();
        let app = fixture.root.path().join("app.sqlite3");
        let app_db = rusqlite::Connection::open(&app).unwrap();
        app_db.execute_batch("CREATE TRIGGER fail_drained_tail BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(FAIL, 'registry tail interrupted'); END;").unwrap();
        let lease = host_close
            .then(|| WriterLease::try_acquire(&project_lease_path(&project).unwrap()).unwrap());
        let closing_database = paths.database.clone();
        let removal_project = project.clone();
        let removal_receipt = receipt.clone();
        let (closing, close_started) = mpsc::channel();
        let (completed, completion) = mpsc::channel();
        let router = std::thread::spawn(move || {
            let result = tauri::async_runtime::block_on(advance_existing(
                &fixture.git,
                &fixture.registry,
                &fixture.removals,
                &fixture.managed(),
                Some(&removal_project),
                &removal_receipt,
                || async { Ok(()) },
                || async { Ok(stopped()) },
                |phase| {
                    assert_eq!(
                        phase,
                        if host_close {
                            RemovalPhase::Requested
                        } else {
                            RemovalPhase::Quiesced
                        }
                    );
                    closing.send(()).unwrap();
                    if host_close {
                        close_project_storage(&closing_database)
                            .map_err(|error| REMOVAL_SCOPE.source(error))?;
                    }
                    Ok(lease)
                },
                || Ok(()),
            ));
            completed.send(()).unwrap();
            (fixture, result)
        });
        close_started.recv_timeout(Duration::from_secs(5)).unwrap();
        let (refused, refusal) = mpsc::channel();
        let late_project = project.id.clone();
        let late_change = draft.id.clone();
        let late = std::thread::spawn(move || {
            let error = late_repo
                .begin_change(&late_project, &late_change, &[], &[])
                .err()
                .unwrap();
            assert!(error.to_string().contains("Closed"), "{error}");
            refused.send(()).unwrap();
            late_repo
        });
        refusal.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            completion.try_recv().is_err(),
            "removal passed an active SQL transaction"
        );
        assert!(paths.root.exists());
        assert!(paths.database.exists());
        let phase: String = app_db
            .query_row(
                "SELECT phase FROM project_removal_requests WHERE project_id=?1 AND request_id=?2",
                (project.id.as_str(), &receipt.request_id),
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            phase,
            if host_close {
                "requested"
            } else {
                "removingData"
            }
        );
        release.send(()).unwrap();
        writer.join().unwrap();
        completion.recv_timeout(Duration::from_secs(5)).unwrap();
        let (fixture, result) = router.join().unwrap();
        assert!(
            result.is_err(),
            "injected registry tail failure was bypassed"
        );
        let mut late_repo = late.join().unwrap();
        assert!(
            late_repo
                .begin_change(&project.id, &draft.id, &[], &[])
                .is_err()
        );
        drop(late_repo);
        #[cfg(windows)]
        {
            // The rejected reader still pinned the SQLite file. Resume the same
            // receipt after releasing it, without repeating prepare or stop.
            let pending = read_original(&fixture.removals, &receipt).unwrap();
            assert_eq!(pending.phase, RemovalPhase::RemovingData);
            let calls = [const { Cell::new(0) }; 3];
            assert!(run(&fixture, Some(&project), &pending, stopped(), &calls).is_err());
            assert_eq!(calls.each_ref().map(Cell::get), [0, 0, 0]);
        }
        assert!(!paths.root.exists(), "late handle recreated removed data");
        assert_eq!(
            read_original(&fixture.removals, &receipt).unwrap().phase,
            RemovalPhase::DataRemoved
        );
        assert_eq!(
            fixture.registry.verified().unwrap().projects(),
            &[project.clone()]
        );
        app_db
            .execute_batch("DROP TRIGGER fail_drained_tail")
            .unwrap();
        drop(app_db);
        drop(fixture.registry);
        drop(fixture.removals);
        let fixture = IntakeFixture {
            registry: ConfigurationStore::open(
                &app,
                ProjectRegistry::storage_identity(),
                ProjectRegistry::validate_storage,
            )
            .unwrap(),
            removals: Mutex::new(ProjectRemovalStore::open(&app).unwrap()),
            root: fixture.root,
            source: fixture.source,
            git: fixture.git,
        };
        let recovered = read_original(&fixture.removals, &receipt).unwrap();
        assert_eq!(recovered.request_id, receipt.request_id);
        assert_eq!(recovered.phase, RemovalPhase::DataRemoved);
        tauri::async_runtime::block_on(advance_existing::<(), _, _>(
            &fixture.git,
            &fixture.registry,
            &fixture.removals,
            &fixture.managed(),
            Some(&project),
            &recovered,
            || async { panic!("tail must not prepare") },
            || async { panic!("tail must not stop") },
            |_| panic!("tail must not close"),
            || Ok(()),
        ))
        .unwrap();
        assert!(
            completed_and_unregistered(
                &fixture.registry,
                &fixture.removals,
                &project.id,
                &receipt.request_id
            )
            .unwrap()
        );
        assert_eq!(fixture.user_bytes(), b"keep source");
        assert!(fixture.source.join(".git/HEAD").exists());
        let calls = [const { Cell::new(0) }; 3];
        run(&fixture, None, &receipt, stopped(), &calls).unwrap();
        assert_eq!(calls.each_ref().map(Cell::get), [0, 0, 0]);
        assert!(!paths.root.exists());
    }
}
