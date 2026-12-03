#![cfg(test)]
use super::*;
use crate::{
    authority::{ChangeRecord, CommandId, CreateChangeInput},
    session::{SessionSpace, SessionStore},
};
use std::sync::atomic::{AtomicUsize, Ordering};

fn fixture() -> (
    tempfile::TempDir,
    AuthorityRepository,
    ProjectId,
    ChangeRecord,
    PreparedMarker,
) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("prepared:outside-sql".to_owned());
    let mut repository =
        AuthorityRepository::create_project(&directory.path().join("project.sqlite3"), &project)
            .unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("draft".to_owned()),
            CreateChangeInput {
                title: "Draft".into(),
                description: "Saved".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let change = super::super::tests::qualify(&mut repository, &project, &change);
    let marker = repository
        .set_change_prepared(&project, &change.id, 0, true, "mark")
        .unwrap();
    play(&mut repository, &project, "human");
    (directory, repository, project, change, marker)
}
fn play(repository: &mut AuthorityRepository, project: &ProjectId, id: &str) {
    let revision = repository
        .orchestration_read()
        .orchestration_snapshot(project)
        .unwrap()
        .configuration
        .revision;
    repository
        .orchestration()
        .play_orchestration(
            project,
            revision,
            Delegation {
                id: id.into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        )
        .unwrap();
}

#[test]
fn external_basis_can_commit_session_facts_before_reservation() {
    let (directory, mut repository, project, _, _) = fixture();
    let path = directory.path().join("project.sqlite3");
    let calls = AtomicUsize::new(0);
    let operation = repository
        .orchestration()
        .admit_next_prepared(&project, "start", |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            let mut sessions = SessionStore::default();
            sessions
                .open_global_session(
                    &project,
                    SessionSpace::Changes,
                    "agent".into(),
                    "external-observation".into(),
                )
                .unwrap();
            sessions
                .persist_project_delta(&path, &project, &SessionStore::default())
                .map_err(ErrorInput::source)?;
            Ok(serde_json::json!({"observed":true}))
        })
        .unwrap()
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(operation.link().basis, serde_json::json!({"observed":true}));
    assert!(
        SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .session_for_open_command("external-observation")
            .is_some()
    );
}

#[test]
fn changed_change_marker_delegation_or_capacity_never_uses_the_old_observation() {
    for scenario in ["change", "marker", "delegation", "pause", "capacity"] {
        let (directory, mut repository, project, change, marker) = fixture();
        let path = directory.path().join("project.sqlite3");
        let calls = AtomicUsize::new(0);
        let selected = repository
            .orchestration()
            .admit_next_prepared(&project, "stale", |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                let mut other = AuthorityRepository::open_project(&path, &project).unwrap();
                match scenario {
                    "change" => {
                        other
                            .update_change(&project, &change.id, &[], &[], |authority| {
                                authority
                                    .update_change_draft(
                                        &project,
                                        &change.id,
                                        CommandId::from("edit".to_owned()),
                                        change.revision,
                                        "Changed".into(),
                                        "New saved content".into(),
                                        vec![],
                                        vec![],
                                        vec![],
                                        None,
                                    )
                                    .map_err(ErrorInput::source)
                            })
                            .unwrap();
                    }
                    "marker" => {
                        let unmarked = other
                            .set_change_prepared(
                                &project,
                                &change.id,
                                marker.revision,
                                false,
                                "unmark",
                            )
                            .unwrap();
                        other
                            .set_change_prepared(
                                &project,
                                &change.id,
                                unmarked.revision,
                                true,
                                "remark",
                            )
                            .unwrap();
                    }
                    "delegation" => play(&mut other, &project, "new-human"),
                    "pause" => other
                        .orchestration()
                        .pause_orchestration(&project, "human pause")
                        .unwrap(),
                    "capacity" => {
                        let revision = other
                            .orchestration_read()
                            .orchestration_snapshot(&project)
                            .unwrap()
                            .configuration
                            .revision;
                        other
                            .orchestration()
                            .configure_orchestration(&project, revision, 1, 2)
                            .unwrap();
                        other
                            .orchestration()
                            .admit_next_prepared(&project, "other", |_| Ok(serde_json::json!({})))
                            .unwrap()
                            .unwrap();
                    }
                    _ => unreachable!(),
                }
                Ok(serde_json::json!({"stale":scenario}))
            })
            .unwrap();
        assert!(selected.is_none(), "{scenario}");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "no automatic observation replay"
        );
        assert!(
            repository
                .orchestration_read()
                .orchestration_operation("stale")
                .unwrap()
                .is_none()
        );
        let snapshot = repository
            .orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap();
        assert!(snapshot.work_count() <= snapshot.configuration.work_limit as usize);
    }
}

#[test]
fn observation_and_reservation_failures_leave_no_partial_task_and_explicit_retry_is_single() {
    let (directory, mut repository, project, _, _) = fixture();
    let path = directory.path().join("project.sqlite3");
    let calls = AtomicUsize::new(0);
    assert!(
        repository
            .orchestration()
            .admit_next_prepared(&project, "start", |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                Err("external observation failed".into())
            })
            .is_err()
    );
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER reject_request BEFORE INSERT ON orchestration_operations BEGIN SELECT RAISE(ABORT,'request write rejected'); END;").unwrap();
    assert!(
        repository
            .orchestration()
            .admit_next_prepared(&project, "start", |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(serde_json::json!({}))
            })
            .is_err()
    );
    assert!(
        repository
            .orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .subscriptions
            .is_empty()
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    db.execute_batch("DROP TRIGGER reject_request").unwrap();
    drop(repository);
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    repository
        .orchestration()
        .admit_next_prepared(&project, "start", |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!({"recovered":true}))
        })
        .unwrap()
        .unwrap();
    assert!(
        repository
            .orchestration()
            .admit_next_prepared(&project, "later", |_| panic!(
                "consumed marker must not replay observation"
            ))
            .unwrap()
            .is_none()
    );
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let snapshot = repository
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(
        (snapshot.subscriptions.len(), snapshot.operations.len()),
        (1, 1)
    );
}

#[test]
fn scoped_commands_select_target_rows_and_do_not_rewrite_the_queue() {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    use std::cell::RefCell;

    thread_local! {
        static STATEMENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    let (_directory, mut repo, project) = super::super::tests::repository();
    let first = super::super::tests::draft(&mut repo, &project, "one");
    let second = super::super::tests::draft(&mut repo, &project, "two");
    play(&mut repo, &project, "delegation");
    for (change, command) in [(&first, "start-first"), (&second, "start-second")] {
        repo.set_change_prepared(&project, &change.id, 0, true, command)
            .unwrap();
        repo.orchestration()
            .admit_next_prepared(&project, command, |_| Ok(serde_json::json!({})))
            .unwrap()
            .unwrap();
        repo.orchestration()
            .settle_orchestration_operation(&project, command, OperationState::Succeeded, None)
            .unwrap();
    }
    let mut connection = Connection::open_in_memory().unwrap();
    rusqlite::backup::Backup::new(&repo.db, &mut connection)
        .unwrap()
        .run_to_completion(64, std::time::Duration::from_millis(1), None)
        .unwrap();
    repo.db = connection;
    repo.database_identity = None;
    let before = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();

    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                let sql = statement.sql();
                if sql.contains("orchestration_") {
                    STATEMENTS.with(|slot| slot.borrow_mut().push(sql.into_owned()));
                }
            }
        }),
    );
    let take = || STATEMENTS.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    let count_before = repo.db.total_changes();
    repo.orchestration()
        .handover_orchestration(&project, &first.id)
        .unwrap();
    let handover = take();
    assert_eq!(repo.db.total_changes() - count_before, 2);
    assert_eq!(handover.len(), 4);
    assert!(handover[1].contains("s.change_id=?2"));
    assert!(
        !handover
            .iter()
            .any(|sql| sql.contains("orchestration_operations"))
    );

    let count_before = repo.db.total_changes();
    let operation = repo
        .orchestration()
        .admit_orchestration_operation(
            &project,
            "start-second",
            "accept",
            OperationKind::Accept,
            serde_json::json!({}),
        )
        .unwrap()
        .unwrap();
    let admission = take();
    assert_eq!(repo.db.total_changes() - count_before, 3);
    assert_eq!(admission.len(), 5);
    assert!(admission[1].contains("s.id=?2"));
    assert!(
        !admission
            .iter()
            .any(|sql| sql.contains("SELECT o.record_json"))
    );

    let count_before = repo.db.total_changes();
    repo.orchestration()
        .settle_orchestration_operation(&project, "start-first", OperationState::Succeeded, None)
        .unwrap();
    let replay = take();
    assert_eq!(repo.db.total_changes() - count_before, 0);
    assert_eq!(replay.len(), 1);
    assert!(replay[0].contains("WHERE o.id=?1"));

    let count_before = repo.db.total_changes();
    repo.orchestration()
        .pause_orchestration(&project, "Human pause")
        .unwrap();
    let pause = take();
    assert_eq!(repo.db.total_changes() - count_before, 1);
    assert_eq!(pause.len(), 2);
    assert!(
        pause
            .iter()
            .all(|sql| sql.contains("orchestration_projects"))
    );
    repo.db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);

    let after = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(
        after.configuration.revision,
        before.configuration.revision + 3
    );
    assert_eq!(
        after.operations.iter().find(|entry| entry.id == "accept"),
        Some(&operation.operation)
    );
    assert!(
        after
            .subscriptions
            .iter()
            .find(|task| task.id == "start-first")
            .unwrap()
            .handed_over
    );
    eprintln!(
        "Orchestration statement counts (read/write): handover 2/2, acceptance admission 2/3, repeated settlement 1/0, pause 1/1"
    );
}
