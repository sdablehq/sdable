#![cfg(test)]
use super::super::tests::IntakeFixture;
use super::*;
use crate::config_store::ConfigurationStore;
use std::cell::Cell;

fn stopped() -> StopProjectExecutionResult {
    StopProjectExecutionResult {
        stopped_change_count: 0,
        stopped_runtime_count: 0,
        cancelled_turn_count: 0,
        stopped_changes: vec![],
        stopped_runtimes: vec![],
        cancelled_turn_session_ids: vec![],
        released_transport_session_ids: vec![],
        preserved_session_ids: vec![],
        failures: vec![],
        pending: vec![],
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous fixture setup precedes driving the actual async removal phase router."
)]
fn run(
    fixture: &IntakeFixture,
    project: Option<&Project>,
    receipt: &RemovalReceipt,
    stop_result: StopProjectExecutionResult,
    calls: &[Cell<usize>; 3],
) -> Result<(), AppError> {
    tauri::async_runtime::block_on(advance_existing::<(), _, _>(
        &fixture.git,
        &fixture.registry,
        &fixture.removals,
        &fixture.managed(),
        project,
        receipt,
        || async {
            calls[0].set(calls[0].get() + 1);
            let git = fixture.git.clone();
            let source = fixture.source.clone();
            crate::control_plane::blocking::run("Removal fixture Git observation", move || {
                git.session().observe(&source).map_err(ErrorInput::source)?;
                Ok(())
            })
            .await
            .map_err(|error| REMOVAL_SCOPE.capture(error))
        },
        || async {
            calls[1].set(calls[1].get() + 1);
            Ok(stop_result)
        },
        |_phase| {
            calls[2].set(calls[2].get() + 1);
            Ok(None)
        },
        || Ok(()),
    ))
}

#[test]
fn original_phase_router_commits_registry_and_receipt_without_replaying_preparation() {
    for phase in [
        RemovalPhase::Requested,
        RemovalPhase::Quiesced,
        RemovalPhase::DataRemoved,
    ] {
        let fixture = IntakeFixture::new();
        let project = fixture.register(true).unwrap();
        let git = std::fs::read(fixture.source.join(".git/HEAD")).unwrap();
        let receipt = fixture
            .removals
            .lock()
            .unwrap()
            .begin(&project, "original-removal")
            .unwrap();
        if phase != RemovalPhase::Requested {
            fixture
                .removals
                .lock()
                .unwrap()
                .confirm_quiesced(&project.id, &receipt.request_id)
                .unwrap();
        }
        if phase == RemovalPhase::DataRemoved {
            fixture
                .removals
                .lock()
                .unwrap()
                .remove_data(&project.id, &receipt.request_id)
                .unwrap();
        }
        let calls = [const { Cell::new(0) }; 3];
        run(&fixture, Some(&project), &receipt, stopped(), &calls).unwrap();
        assert_eq!(
            calls.each_ref().map(Cell::get),
            match phase {
                RemovalPhase::Requested => [1, 1, 1],
                RemovalPhase::Quiesced => [0, 0, 1],
                _ => [0, 0, 0],
            }
        );
        assert!(
            completed_and_unregistered(
                &fixture.registry,
                &fixture.removals,
                &project.id,
                &receipt.request_id
            )
            .unwrap()
        );
        assert!(fixture.registry.verified().unwrap().projects().is_empty());
        let db = rusqlite::Connection::open_with_flags(
            fixture.root.path().join("app.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let (request, committed_phase): (String, String) = db
            .query_row(
                "SELECT request_id, phase FROM project_removal_requests WHERE project_id=?1",
                [project.id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            (request.as_str(), committed_phase.as_str()),
            (receipt.request_id.as_str(), "completed")
        );
        assert_eq!(fixture.user_bytes(), b"keep source");
        assert_eq!(
            std::fs::read(fixture.source.join(".git/HEAD")).unwrap(),
            git
        );
        assert!(!project.management_path.join("data").exists());
        run(&fixture, None, &receipt, stopped(), &calls).unwrap();
        assert_eq!(
            calls[0].get(),
            usize::from(phase == RemovalPhase::Requested)
        );
    }
}

#[test]
fn pending_or_typed_failure_keeps_requested_and_same_request_can_retry() {
    for (failed, pending) in [(true, false), (false, true), (true, true)] {
        let fixture = IntakeFixture::new();
        let project = fixture.register(true).unwrap();
        let receipt = fixture
            .removals
            .lock()
            .unwrap()
            .begin(&project, "original-removal")
            .unwrap();
        let calls = [const { Cell::new(0) }; 3];
        let mut outcome = stopped();
        let primary = REMOVAL_SCOPE.source(std::io::Error::other("original stop failure"));
        let original_id = primary.error_id().unwrap().to_owned();
        if pending {
            outcome.pending.push(StopProjectExecutionPending {
                target: "runtime".into(),
                resource_id: "still-stopping".into(),
                service_id: None,
                notice: "settling".into(),
            });
        }
        let expected_pending = serde_json::to_value(&outcome.pending).unwrap();
        let original_diagnostic = crate::response::diagnostic("unregister_project", primary);
        if failed {
            outcome.failures.push(StopProjectExecutionFailure {
                target: "runtime".into(),
                resource_id: "failed".into(),
                service_id: None,
                error: "original stop failure".into(),
                diagnostic: original_diagnostic.clone(),
            });
        }
        let error = run(&fixture, Some(&project), &receipt, outcome, &calls).unwrap_err();
        if failed {
            assert_eq!(error.error_id().unwrap(), original_id);
            let actual = crate::response::diagnostic("unregister_project", error.clone());
            assert_eq!(actual["code"], original_diagnostic["code"]);
            assert_eq!(
                actual["data"]["technicalDetail"],
                original_diagnostic["data"]["technicalDetail"]
            );
        }
        if pending {
            assert_eq!(error.context["pending"], expected_pending);
            let diagnostic = crate::response::diagnostic("unregister_project", error.clone());
            assert_eq!(diagnostic["data"]["context"]["pending"], expected_pending);
        }
        assert_eq!(
            read_original(&fixture.removals, &receipt).unwrap().phase,
            RemovalPhase::Requested
        );
        assert_eq!(calls[2].get(), 0);
        assert!(project.management_path.join("data").exists());
        assert_eq!(
            fixture.registry.verified().unwrap().projects(),
            &[project.clone()]
        );
        run(&fixture, Some(&project), &receipt, stopped(), &calls).unwrap();
        assert!(
            completed_and_unregistered(
                &fixture.registry,
                &fixture.removals,
                &project.id,
                &receipt.request_id
            )
            .unwrap()
        );
    }
}

#[test]
fn registry_commit_failure_reopens_data_removed_tail_and_preserves_new_incarnation() {
    for fail_receipt in [false, true] {
        let fixture = IntakeFixture::new();
        let project = fixture.register(true).unwrap();
        let receipt = fixture
            .removals
            .lock()
            .unwrap()
            .begin(&project, "original-removal")
            .unwrap();
        let app = fixture.root.path().join("app.sqlite3");
        let db = rusqlite::Connection::open(&app).unwrap();
        db.execute_batch(if fail_receipt {
        "CREATE TRIGGER fail_tail BEFORE UPDATE ON project_removal_requests WHEN NEW.phase='completed' BEGIN SELECT RAISE(FAIL, 'completion failed'); END;"
    } else {
        "CREATE TRIGGER fail_tail BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(FAIL, 'registry commit failed'); END;"
    }).unwrap();
        let calls = [const { Cell::new(0) }; 3];
        assert!(run(&fixture, Some(&project), &receipt, stopped(), &calls).is_err());
        assert_eq!(
            read_original(&fixture.removals, &receipt).unwrap().phase,
            RemovalPhase::DataRemoved
        );
        assert!(!project.management_path.join("data").exists());
        db.execute_batch("DROP TRIGGER fail_tail;").unwrap();
        let managed = fixture.managed();
        let source = fixture.source.clone();
        let root = fixture.root;
        drop(fixture.registry);
        drop(fixture.removals);
        let fixture = IntakeFixture {
            git: fixture.git,
            root,
            source,
            registry: ConfigurationStore::open(
                &app,
                ProjectRegistry::storage_identity(),
                ProjectRegistry::validate_storage,
            )
            .unwrap(),
            removals: Mutex::new(ProjectRemovalStore::open(&app).unwrap()),
        };
        let tail_calls = [const { Cell::new(0) }; 3];
        run(
            &fixture,
            if fail_receipt { None } else { Some(&project) },
            &receipt,
            stopped(),
            &tail_calls,
        )
        .unwrap();
        assert_eq!(tail_calls.each_ref().map(Cell::get), [0, 0, 0]);
        let new_project = fixture.register(true).unwrap();
        let activation =
            std::fs::read(new_project.management_path.join("data/activation.json")).unwrap();
        run(
            &fixture,
            Some(&new_project),
            &receipt,
            stopped(),
            &tail_calls,
        )
        .unwrap();
        assert!(
            !completed_and_unregistered(
                &fixture.registry,
                &fixture.removals,
                &project.id,
                &receipt.request_id
            )
            .unwrap()
        );
        assert_eq!(
            std::fs::read(new_project.management_path.join("data/activation.json")).unwrap(),
            activation
        );
        assert_eq!(tail_calls.each_ref().map(Cell::get), [0, 0, 0]);
        assert_eq!(fixture.managed(), managed);
    }
}

#[test]
fn data_removed_tail_preserves_git_responsibility_without_reopening_data() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let original = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "original-removal")
        .unwrap();
    fixture
        .removals
        .lock()
        .unwrap()
        .confirm_quiesced(&project.id, &original.request_id)
        .unwrap();
    fixture
        .removals
        .lock()
        .unwrap()
        .remove_data(&project.id, &original.request_id)
        .unwrap();
    let common = fixture.source.join(".git").canonicalize().unwrap();
    let owner = crate::git::ReceiptOwner {
        project_id: project.id.clone(),
        command_id: "unsettled-original-git-effect".into(),
    };
    fixture.git.reserve(&common, owner.clone()).unwrap();
    let calls = [const { Cell::new(0) }; 3];
    let error = run(&fixture, Some(&project), &original, stopped(), &calls).unwrap_err();
    assert_eq!(
        error.code,
        sdable_core::error::ErrorScope::named("gitOperationPending")
            .message("pending")
            .code
    );
    assert_eq!(
        read_original(&fixture.removals, &original).unwrap().phase,
        RemovalPhase::DataRemoved
    );
    assert_eq!(
        fixture.registry.verified().unwrap().projects(),
        &[project.clone()]
    );
    assert_eq!(calls.each_ref().map(Cell::get), [0, 0, 0]);
    assert!(!project.management_path.join("data").exists());
    fixture.git.release(&common, &owner).unwrap();
    run(&fixture, Some(&project), &original, stopped(), &calls).unwrap();
    assert!(
        completed_and_unregistered(
            &fixture.registry,
            &fixture.removals,
            &project.id,
            &original.request_id
        )
        .unwrap()
    );
    assert_eq!(calls.each_ref().map(Cell::get), [0, 0, 0]);
    assert!(!project.management_path.join("data").exists());
}

#[test]
fn completed_receipt_retry_only_runs_the_remaining_closeout() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "completed-retry")
        .unwrap();
    let error = tauri::async_runtime::block_on(advance_existing::<(), _, _>(
        &fixture.git,
        &fixture.registry,
        &fixture.removals,
        &fixture.managed(),
        Some(&project),
        &receipt,
        || async { Ok(()) },
        || async { Ok(stopped()) },
        |_| Ok(None),
        || Err(REMOVAL_SCOPE.message("release interrupted")),
    ))
    .unwrap_err();
    assert_eq!(error.technical_detail, "release interrupted");
    assert!(
        completed_and_unregistered(
            &fixture.registry,
            &fixture.removals,
            &project.id,
            &receipt.request_id
        )
        .unwrap()
    );
    assert!(!project.management_path.join("data").exists());

    let released = Cell::new(false);
    tauri::async_runtime::block_on(advance_existing::<(), _, _>(
        &fixture.git,
        &fixture.registry,
        &fixture.removals,
        &fixture.managed(),
        None,
        &receipt,
        || async { Err(REMOVAL_SCOPE.message("prepare must not rerun")) },
        || async { Err(REMOVAL_SCOPE.message("stop must not rerun")) },
        |_| Err(REMOVAL_SCOPE.message("close must not rerun")),
        || {
            released.set(true);
            Ok(())
        },
    ))
    .unwrap();
    assert!(released.get());
    assert!(
        completed_and_unregistered(
            &fixture.registry,
            &fixture.removals,
            &project.id,
            &receipt.request_id
        )
        .unwrap()
    );
    assert!(!project.management_path.join("data").exists());
}

mod writer_drain;

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Drive the async removal fixture with an intentionally different registry root."
)]
fn changed_management_root_stops_before_removal_or_receipt_progress() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let other = fixture.root.path().join("other");
    assert!(project.validate_management_root(&other).is_err());
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "wrong-root")
        .unwrap();
    let result = tauri::async_runtime::block_on(advance_existing::<(), _, _>(
        &fixture.git,
        &fixture.registry,
        &fixture.removals,
        &other,
        Some(&project),
        &receipt,
        || async { panic!("must not prepare") },
        || async { panic!("must not stop") },
        |_| panic!("must not close"),
        || panic!("must not finish"),
    ));
    assert!(result.is_err());
    assert_eq!(
        read_original(&fixture.removals, &receipt).unwrap().phase,
        RemovalPhase::Requested
    );
    assert!(project.management_path.join("data").exists());
    assert!(project.sdable_path.join("manifest.json").exists());
}
