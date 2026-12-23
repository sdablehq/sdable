#![cfg(test)]
use super::*;
use std::{sync::mpsc, time::Duration};
mod publication;
mod saturation;
fn database() -> (tempfile::TempDir, PathBuf, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE facts(value INTEGER);")
        .unwrap();
    (dir, path, db)
}
pub(crate) fn wait_for_queued_writes(path: &Path, count: usize) {
    queued(&service(path).unwrap(), count);
}

fn queued(service: &Service, count: usize) {
    let until = Instant::now() + Duration::from_secs(3);
    while service.state.lock().unwrap().queue.len() != count {
        assert!(Instant::now() < until, "request did not reach queue");
        std::thread::yield_now();
    }
}
#[test]
fn fifo_independent_reads_and_projects_and_rollback() {
    let (_dir, path, mut db) = database();
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    tx.execute("INSERT INTO facts VALUES(0)", []).unwrap();
    let service = service(&path).unwrap();
    let (sent, received) = mpsc::channel();
    let mut workers = Vec::new();
    for value in 1..=3 {
        let path = path.clone();
        let sent = sent.clone();
        workers.push(std::thread::spawn(move || {
            let mut db = Connection::open(path).unwrap();
            let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
            tx.execute("INSERT INTO facts VALUES(?1)", [value]).unwrap();
            tx.commit().unwrap();
            sent.send(value).unwrap();
        }));
        queued(&service, value as usize);
    }
    let read =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(
        read.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    let (_other_dir, _other_path, mut other) = database();
    begin_write(&mut other, BeginWritePolicy::ORDINARY)
        .unwrap()
        .commit()
        .unwrap();
    tx.commit().unwrap();
    for _ in 1..=3 {
        received.recv_timeout(Duration::from_secs(3)).unwrap();
    }
    let values: Vec<i64> = read
        .prepare("SELECT value FROM facts ORDER BY rowid")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(values, vec![0, 1, 2, 3]);
    for worker in workers {
        worker.join().unwrap();
    }
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    tx.execute("INSERT INTO facts VALUES(99)", []).unwrap();
    drop(tx);
    assert_eq!(
        read.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        4
    );
    close_project_storage(&path).unwrap();
}
#[test]
fn deadline_and_close_do_not_interrupt_active_transaction() {
    let (_dir, path, mut db) = database();
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    let service = service(&path).unwrap();
    let short_path = path.clone();
    let short = std::thread::spawn(move || {
        let mut db = Connection::open(short_path).unwrap();
        let result = begin_write(
            &mut db,
            BeginWritePolicy {
                total: Duration::from_millis(30),
                ..BeginWritePolicy::ORDINARY
            },
        );
        let error = result.err().unwrap();
        assert!(error.find_source::<BeginBusyExhausted>().is_some());
        assert!(error.find_source::<rusqlite::Error>().is_none());
    });
    short.join().unwrap();
    let closing_path = path.clone();
    let (sent, received) = mpsc::channel();
    let closing = std::thread::spawn(move || {
        close_project_storage(&closing_path).unwrap();
        sent.send(()).unwrap();
    });
    drop(service.changed.wait_while(service.state.lock().unwrap(), |state| !state.closed).unwrap());
    assert!(received.try_recv().is_err());
    tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
    tx.commit().unwrap();
    closing.join().unwrap();
    received.recv().unwrap();
    assert!(
        begin_write(&mut db, BeginWritePolicy::ORDINARY)
            .err()
            .unwrap()
            .find_source::<WriteAdmissionError>()
            .is_some()
    );
    activate_project_storage(&path).unwrap();
    begin_write(&mut db, BeginWritePolicy::ORDINARY)
        .unwrap()
        .commit()
        .unwrap();
    close_project_storage(&path).unwrap();
}
#[test]
fn reentrant_admission_fails_without_deadlock() {
    let (_dir, path, mut db) = database();
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    let mut other = Connection::open(&path).unwrap();
    assert!(
        begin_write(&mut other, BeginWritePolicy::ORDINARY)
            .err()
            .unwrap()
            .find_source::<WriteAdmissionError>()
            .is_some()
    );
    drop(tx);
    close_project_storage(&path).unwrap();
}

#[test]
fn all_five_project_domains_share_admission() {
    use crate::configuration_storage::SqliteConfiguration;
    use crate::{
        ProjectId,
        authority::{CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
        session::{SessionSpace, SessionStore},
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:write-admission".to_owned());
    super::super::ProjectDatabase::create(&path, &project).unwrap();
    let mut authority = AuthorityRepository::open_project(&path, &project).unwrap();
    let draft = authority
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Before".into(),
                description: "Before".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let command = CommandId::from("authority-edit".to_owned());
    let mut tx = authority
        .begin_change(&project, &draft.id, &[command.clone()], &[])
        .unwrap();
    tx.update_change_draft(
        &project,
        &draft.id,
        command,
        draft.revision,
        "After".into(),
        "After".into(),
        vec![],
        vec![],
        vec![],
        draft.destination_ref.clone(),
    )
    .unwrap();
    let service = service(&path).unwrap();
    let config = SqliteConfiguration::<crate::runtime::RuntimeStore>::open(
        &path,
        crate::runtime::RuntimeStore::storage_identity(&project),
        |_| Ok(()),
    )
    .unwrap();
    let snapshot = config.snapshot().unwrap();
    let runtime_project = project.clone();
    let config_write = std::thread::spawn(move || {
        config
            .update(&snapshot.revision, |store| {
                store
                    .create_service(
                        runtime_project,
                        crate::runtime::ProjectServiceConfiguration {
                            format_version: 1,
                            name: "Backend".into(),
                            bundle: crate::runtime::ServiceBundleReference {
                                id: "backend".into(),
                                version: "1.0.0".into(),
                                digest: "a".repeat(64),
                            },
                            configuration: serde_json::json!({"start":"pnpm dev"}),
                            depends_on_service_ids: vec![],
                            presentation: None,
                            timeout_seconds: 120,
                        },
                    )
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        config
    });
    queued(&service, 1);
    let session_path = path.clone();
    let session_project = project.clone();
    let session_write = std::thread::spawn(move || {
        let mut sessions = SessionStore::default();
        let session = sessions
            .open_global_session(
                &session_project,
                SessionSpace::Changes,
                "codex".into(),
                "session-create".into(),
            )
            .unwrap();
        sessions
            .persist_project_delta(&session_path, &session_project, &SessionStore::default())
            .unwrap();
        session.id
    });
    queued(&service, 2);
    let guides = SqliteConfiguration::<crate::guide::GuideStore>::open(
        &path,
        crate::guide::GuideStore::storage_identity(&project),
        |_| Ok(()),
    )
    .unwrap();
    let guide_project = project.clone();
    let guide_write = std::thread::spawn(move || {
        let revision = guides.snapshot().unwrap().revision;
        guides
            .update(&revision, |store| {
                store
                    .create_draft(
                        guide_project,
                        None,
                        None,
                        crate::guide::GuideSource::HumanGuided,
                        "Guide".into(),
                        "Confirmed path".into(),
                    )
                    .map_err(|error| format!("{error:?}"))?;
                Ok(())
            })
            .unwrap();
        guides
    });
    queued(&service, 3);
    let behavior = SqliteConfiguration::<crate::principle::PrincipleStore>::open(
        &path,
        crate::principle::PrincipleStore::storage_identity(&project),
        |_| Ok(()),
    )
    .unwrap();
    let behavior_project = project.clone();
    let behavior_write = std::thread::spawn(move || {
        let revision = behavior.snapshot().unwrap().revision;
        behavior
            .update(&revision, |store| {
                store
                    .create(
                        crate::principle::PrincipleScope::Project {
                            project_id: behavior_project,
                        },
                        crate::principle::PrincipleApplication::Base,
                        "Principle".into(),
                        "Saved content".into(),
                    )
                    .map_err(|error| format!("{error:?}"))?;
                Ok(())
            })
            .unwrap();
        behavior
    });
    queued(&service, 4);
    let before = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert!(before.session_for_open_command("session-create").is_none());
    tx.commit().unwrap();
    let config = config_write.join().unwrap();
    let session_id = session_write.join().unwrap();
    let guides = guide_write.join().unwrap();
    let behavior = behavior_write.join().unwrap();
    assert_eq!(config.snapshot().unwrap().value.services(&project).len(), 1);
    assert_eq!(
        guides.snapshot().unwrap().value.for_project(&project).len(),
        1
    );
    assert_eq!(behavior.snapshot().unwrap().value.records().len(), 1);
    let sessions = SessionStore::read_project_snapshot(&path, &project).unwrap();
    assert_eq!(
        sessions
            .session_for_open_command("session-create")
            .unwrap()
            .id,
        session_id
    );
    assert_eq!(
        authority.change(&project, &draft.id).unwrap().title,
        "After"
    );
    let read =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    for (table, command) in [
        ("authority_command_receipts", "authority-edit"),
        ("session_command_receipts", "session-create"),
    ] {
        assert_eq!(
            read.query_row(
                &format!(
                    "SELECT count(*) FROM {table} WHERE {}=?1",
                    if table == "session_command_receipts" {
                        "id"
                    } else {
                        "command_id"
                    }
                ),
                [command],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
    }
    close_project_storage(&path).unwrap();
}

#[test]
fn absent_service_fence_is_a_tombstone_and_identity_survives_activation() {
    let (_dir, path, mut db) = database();
    fence_existing(&path).unwrap();
    let old = service(&path).unwrap();
    assert!(begin_write(&mut db, BeginWritePolicy::ORDINARY).is_err());
    activate_project_storage(&path).unwrap();
    assert!(Arc::ptr_eq(&old, &service(&path).unwrap()));
    begin_write(&mut db, BeginWritePolicy::ORDINARY)
        .unwrap()
        .commit()
        .unwrap();
    close_project_storage(&path).unwrap();
}

#[test]
fn slow_project_initialization_does_not_hold_the_registry_lock() {
    let (_dir, path, db) = database();
    db.execute_batch("PRAGMA journal_mode=DELETE; BEGIN EXCLUSIVE;")
        .unwrap();
    let shared = service(&path).unwrap();
    let writer_path = path.clone();
    let worker = std::thread::spawn(move || {
        let mut reader = Connection::open(&writer_path).unwrap();
        begin_write(&mut reader, BeginWritePolicy::ORDINARY)
            .unwrap()
            .commit()
            .unwrap();
    });
    assert!(services().try_lock().is_ok());
    let (_other_dir, other_path, mut other) = database();
    let other_tx = begin_write(&mut other, BeginWritePolicy::ORDINARY).unwrap();
    assert!(!Arc::ptr_eq(&shared, &service(&other_path).unwrap()));
    other_tx.commit().unwrap();
    db.execute_batch("ROLLBACK").unwrap();
    worker.join().unwrap();
    close_project_storage(&path).unwrap();
    close_project_storage(&other_path).unwrap();
}

#[test]
fn panic_rolls_back_and_read_failure_does_not_release_a_writer() {
    let (_dir, path, mut db) = database();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
        tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
        panic!("injected domain panic");
    }));
    assert!(result.is_err());
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    tx.execute("INSERT INTO facts VALUES(2)", []).unwrap();
    let read =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert!(
        read.query_row("SELECT value FROM missing_read_table", [], |r| r
            .get::<_, i64>(0))
            .is_err()
    );
    assert_eq!(
        read.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(
        service(&path)
            .unwrap()
            .state
            .lock()
            .unwrap()
            .owner
            .is_some()
    );
    tx.commit().unwrap();
    assert_eq!(
        read.query_row("SELECT value FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    close_project_storage(&path).unwrap();
}

#[test]
fn commit_failure_is_returned_once_without_replaying_the_body() {
    let (_dir, path, mut db) = database();
    db.execute_batch("PRAGMA journal_mode=DELETE").unwrap();
    let reader = Connection::open(&path).unwrap();
    reader.execute_batch("BEGIN; SELECT * FROM facts;").unwrap();
    let tx = begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap();
    tx.busy_timeout(Duration::from_millis(20)).unwrap();
    tx.execute("INSERT INTO facts VALUES(7)", []).unwrap();
    let error = tx.commit().unwrap_err();
    let error = crate::error::ErrorInput::from(error);
    assert!(
        error
            .find_source::<crate::project_storage::ProjectStorageError>()
            .is_some()
    );
    assert!(!crate::project_storage::is_transient_write_contention(
        &error
    ));
    reader.execute_batch("COMMIT").unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(begin_write(&mut db, BeginWritePolicy::ORDINARY).is_err());
    close_project_storage(&path).unwrap();
}

#[test]
fn explicit_close_failure_retains_the_connection_and_fence() {
    let (_dir, path, mut db) = database();
    begin_write(&mut db, BeginWritePolicy::ORDINARY)
        .unwrap()
        .commit()
        .unwrap();
    let shared = service(&path).unwrap();
    {
        let state = shared.state.lock().unwrap();
        let statement = state
            .connection
            .as_ref()
            .unwrap()
            .prepare("SELECT * FROM facts")
            .unwrap();
        std::mem::forget(statement);
    }
    assert!(close_project_storage(&path).is_err());
    assert!(shared.state.lock().unwrap().connection.is_some());
    assert!(activate_project_storage(&path).is_err());
    assert!(begin_write(&mut db, BeginWritePolicy::ORDINARY).is_err());
}

fn combined_fixture() -> (
    tempfile::TempDir,
    PathBuf,
    crate::ProjectId,
    crate::authority_storage::AuthorityRepository,
    crate::authority::ChangeRecord,
) {
    use crate::{
        ProjectId,
        authority::{CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:atomic-receipts".to_owned());
    super::super::ProjectDatabase::create(&path, &project).unwrap();
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    let draft = repo
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Before".into(),
                description: "Before".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    (dir, path, project, repo, draft)
}

#[test]
fn combined_authority_and_session_receipts_are_atomic_after_a_fault() {
    use crate::{
        authority::CommandId,
        session::SessionSpace,
    };
    let (_dir, path, project, mut repo, draft) = combined_fixture();
    let (sessions, _scope) = crate::session::SessionStore::registered_fixture_snapshot(&path, &project);
    repo.configure_test_writer("CREATE TEMP TRIGGER fail_session BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT, 'session fact rejected'); END;").unwrap();
    let command = CommandId::from("atomic-edit".to_owned());
    for fail in [true, false] {
        let result = repo.update_change_with_sessions(
            &project,
            &draft.id,
            &[command.clone()],
            &sessions,
            |authority, sessions| {
                authority
                    .update_change_draft(
                        &project,
                        &draft.id,
                        command.clone(),
                        draft.revision,
                        "After".into(),
                        "After".into(),
                        vec![],
                        vec![],
                        vec![],
                        draft.destination_ref.clone(),
                    )
                    .map_err(ErrorInput::source)?;
                sessions
                    .open_global_session(
                        &project,
                        SessionSpace::Changes,
                        "codex".into(),
                        "atomic-session".into(),
                    )
                    .map_err(ErrorInput::source)?;
                Ok(())
            },
        );
        let read =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        if fail {
            assert!(format!("{:?}", result.unwrap_err()).contains("session fact rejected"));
            assert_eq!(repo.change(&project, &draft.id).unwrap().title, "Before");
            assert!(
                crate::session::SessionStore::read_project_snapshot(&path, &project)
                    .unwrap()
                    .session_for_open_command("atomic-session")
                    .is_none()
            );
        } else {
            result.unwrap();
            assert_eq!(repo.change(&project, &draft.id).unwrap().title, "After");
            assert!(
                crate::session::SessionStore::read_project_snapshot(&path, &project)
                    .unwrap()
                    .session_for_open_command("atomic-session")
                    .is_some()
            );
        }
        for (table, cmd) in [
            ("authority_command_receipts", "atomic-edit"),
            ("session_command_receipts", "atomic-session"),
        ] {
            assert_eq!(
                read.query_row(
                    &format!(
                        "SELECT count(*) FROM {table} WHERE {}=?1",
                        if table == "session_command_receipts" {
                            "id"
                        } else {
                            "command_id"
                        }
                    ),
                    [cmd],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
                if fail { 0 } else { 1 }
            );
        }
        if fail {
            repo.configure_test_writer("DROP TRIGGER fail_session")
                .unwrap();
        }
    }
    close_project_storage(&path).unwrap();
}

const SHORT_BACKOFF: &[Duration] = &[Duration::from_millis(5)];
static DIAGNOSTIC_SERVICE: OnceLock<Arc<Service>> = OnceLock::new();
static DIAGNOSTICS: Mutex<Vec<super::super::observation::WriteObservation>> =
    Mutex::new(Vec::new());
fn observe_write(observation: &super::super::observation::WriteObservation) {
    if observation.project_id != "project:diagnostics" {
        return;
    }
    let state = DIAGNOSTIC_SERVICE
        .get()
        .unwrap()
        .state
        .try_lock()
        .expect("diagnostic called while state locked");
    assert!(
        state.owner.is_none(),
        "diagnostic called while write lease held"
    );
    drop(state);
    DIAGNOSTICS.lock().unwrap().push(observation.clone());
}
#[test]
fn diagnostic_observations_record_real_attempts_after_release() {
    use super::super::observation::{WriteOutcome, install_write_observer};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = crate::ProjectId::from("project:diagnostics".to_owned());
    super::super::ProjectDatabase::create(&path, &project).unwrap();
    let mut db = super::super::ProjectDatabase::open_read(&path, &project).unwrap();
    DIAGNOSTIC_SERVICE
        .set(service(&path).unwrap())
        .ok()
        .unwrap();
    install_write_observer(observe_write);
    begin_write(&mut db, BeginWritePolicy::ORDINARY)
        .unwrap()
        .commit()
        .unwrap();
    drop(begin_write(&mut db, BeginWritePolicy::ORDINARY).unwrap());
    let blocker = Connection::open(&path).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let policy = BeginWritePolicy {
        attempts: 2,
        wait: Duration::from_millis(10),
        total: Duration::from_millis(100),
        backoff: SHORT_BACKOFF,
        ..BeginWritePolicy::ORDINARY
    };
    assert!(begin_write(&mut db, policy).is_err());
    blocker.execute_batch("ROLLBACK").unwrap();
    let observations = DIAGNOSTICS.lock().unwrap().clone();
    assert_eq!(observations.len(), 3);
    assert_eq!(observations[0].outcome, WriteOutcome::Committed);
    assert_eq!(observations[0].attempts, 1);
    assert_eq!(observations[1].outcome, WriteOutcome::RolledBack);
    assert_eq!(observations[1].attempts, 1);
    assert_eq!(observations[2].outcome, WriteOutcome::BeginBusyExhausted);
    assert_eq!(observations[2].attempts, 2);
    close_project_storage(&path).unwrap();
}

#[test]
fn read_snapshot_keeps_joint_facts_old_while_wal_writer_commits_and_next_snapshot_is_new() {
    use crate::{
        authority::CommandId,
        session::{SessionReadScope, SessionSpace},
    };
    let (_dir, path, project, reader, draft) = combined_fixture();
    let (start, started) = mpsc::channel();
    let (committed, completed) = mpsc::channel();
    let writer_path = path.clone();
    let writer_project = project.clone();
    let writer_draft = draft.clone();
    let writer = std::thread::spawn(move || {
        started.recv().unwrap();
        let mut repo = crate::authority_storage::AuthorityRepository::open_project(
            &writer_path,
            &writer_project,
        )
        .unwrap();
        let (sessions, _scope) = crate::session::SessionStore::registered_fixture_snapshot(&writer_path, &writer_project);
        let command = CommandId::from("joint-snapshot".to_owned());
        repo.update_change_with_sessions(
            &writer_project,
            &writer_draft.id,
            &[command.clone()],
            &sessions,
            |authority, sessions| {
                authority
                    .update_change_draft(
                        &writer_project,
                        &writer_draft.id,
                        command.clone(),
                        writer_draft.revision,
                        "After".into(),
                        "After".into(),
                        vec![],
                        vec![],
                        vec![],
                        writer_draft.destination_ref.clone(),
                    )
                    .map_err(ErrorInput::source)?;
                sessions
                    .open_global_session(
                        &writer_project,
                        SessionSpace::Changes,
                        "codex".into(),
                        "joint-session".into(),
                    )
                    .map_err(ErrorInput::source)?;
                Ok(())
            },
        )
        .unwrap();
        committed.send(()).unwrap();
    });
    reader
        .with_read_snapshot(|snapshot| {
            let old = snapshot.read_session_scope(&project, &SessionReadScope::Project)?;
            assert!(old.session_for_open_command("joint-session").is_none());
            start.send(()).unwrap();
            completed.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(
                snapshot
                    .query_change_page(&project, &Default::default(), "snapshot", &old)?
                    .items
                    .len(),
                1
            );
            assert!(
                snapshot
                    .accept_observation_snapshot(&project, &draft.id, "no-accept")?
                    .0
                    .is_none()
            );
            assert_eq!(
                snapshot.change(&project, &draft.id).unwrap().title,
                "Before"
            );
            assert!(
                snapshot
                    .read_session_scope(&project, &SessionReadScope::Project)?
                    .session_for_open_command("joint-session")
                    .is_none()
            );
            snapshot.with_read_snapshot(|nested| {
                assert_eq!(nested.change(&project, &draft.id).unwrap().title, "Before");
                Ok(())
            })?;
            assert!(!snapshot.db.is_autocommit());
            Ok(())
        })
        .unwrap();
    writer.join().unwrap();
    assert!(reader.db.is_autocommit());
    reader
        .with_read_snapshot(|snapshot| {
            assert_eq!(snapshot.change(&project, &draft.id).unwrap().title, "After");
            assert!(
                snapshot
                    .read_session_scope(&project, &SessionReadScope::Project)?
                    .session_for_open_command("joint-session")
                    .is_some()
            );
            Ok(())
        })
        .unwrap();
    let failure = reader.with_read_snapshot::<()>(|_| Err(ErrorInput::message("read rejected")));
    assert!(format!("{:?}", failure.unwrap_err()).contains("read rejected"));
    assert!(reader.db.is_autocommit());
    close_project_storage(&path).unwrap();
}
