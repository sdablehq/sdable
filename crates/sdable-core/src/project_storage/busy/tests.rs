#![cfg(test)]
use super::begin_write_raw as begin_write;
use super::sqlite::busy;
use super::*;
use std::{thread, time::Instant};
const SHORT: BeginWritePolicy = BeginWritePolicy {
    operation: "test",
    attempts: 3,
    wait: Duration::from_millis(20),
    total: Duration::from_millis(150),
    backoff: &[Duration::from_millis(10), Duration::from_millis(10)],
};

fn database() -> (tempfile::TempDir, Connection, Connection) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("busy.sqlite3");
    let a = Connection::open(&path).unwrap();
    a.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE facts(id INTEGER PRIMARY KEY);")
        .unwrap();
    let b = Connection::open(path).unwrap();
    (root, a, b)
}

#[test]
fn transient_busy_commits_once_and_restores_connection_timeout() {
    let (_root, blocker, mut db) = database();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    db.busy_timeout(Duration::from_millis(1234)).unwrap();
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(35));
        blocker.execute_batch("COMMIT").unwrap();
    });
    let tx = begin_write(&mut db, SHORT).unwrap();
    tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
    tx.commit().unwrap();
    release.join().unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        1234
    );
}

#[test]
fn exhaustion_is_typed_retains_sqlite_source_and_writes_nothing() {
    let (_root, blocker, mut db) = database();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = Instant::now();
    let error = begin_write(&mut db, SHORT).unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(error.find_source::<BeginBusyExhausted>().is_some());
    assert!(busy(error.find_source::<rusqlite::Error>().unwrap()));
    assert!(db.is_autocommit());
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        5000
    );
}

#[test]
fn total_deadline_limits_attempt_waits() {
    let (_root, blocker, mut db) = database();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = Instant::now();
    let error = begin_write(
        &mut db,
        BeginWritePolicy {
            total: Duration::from_millis(35),
            wait: Duration::from_secs(2),
            ..SHORT
        },
    )
    .unwrap_err();
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(error.find_source::<BeginBusyExhausted>().is_some());
}

#[test]
fn non_busy_begin_and_body_errors_are_not_exhaustion_or_replayed() {
    let (_root, _blocker, mut db) = database();
    db.execute_batch("BEGIN").unwrap();
    let error = begin_write(&mut db, SHORT).unwrap_err();
    assert!(error.find_source::<BeginBusyExhausted>().is_none());
    db.execute_batch("ROLLBACK").unwrap();
    let tx = begin_write(&mut db, SHORT).unwrap();
    tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
    assert!(tx.execute("INSERT INTO facts VALUES(1)", []).is_err());
    drop(tx);
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn commit_busy_is_returned_without_begin_exhaustion_or_replay() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("commit.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE facts(id INTEGER PRIMARY KEY)")
        .unwrap();
    db.busy_timeout(Duration::from_millis(20)).unwrap();
    let reader = Connection::open(&path).unwrap();
    reader.execute_batch("BEGIN; SELECT * FROM facts;").unwrap();
    let tx = begin_write(&mut db, SHORT).unwrap();
    tx.execute("INSERT INTO facts VALUES(1)", []).unwrap();
    let error = tx.commit().unwrap_err();
    assert!(busy(&error));
    let session_error =
        crate::session::SessionError::Persistence(error.to_string()).with_cause(error);
    assert!(!session_error.is_project_begin_busy());
    reader.execute_batch("COMMIT").unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM facts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn separate_process_sqlite_lock_exhausts_budget_then_original_writer_commits_once() {
    use std::io::{BufRead, Read, Write};
    use std::process::{Command, Stdio};
    const CHILD_PATH: &str = "SDABLE_PROJECT_SQLITE_LOCK_PROBE";
    if let Some(path) = std::env::var_os(CHILD_PATH) {
        let db = Connection::open(path).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        println!("SQLITE_LOCK_HELD");
        std::io::stdout().flush().unwrap();
        std::io::stdin().read_exact(&mut [0_u8]).unwrap();
        db.execute_batch("ROLLBACK").unwrap();
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = crate::ProjectId::from("project:real-process-write-lock".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let mut db = crate::project_storage::ProjectDatabase::open(&path, &project).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "project_storage::busy::tests::separate_process_sqlite_lock_exhausts_budget_then_original_writer_commits_once", "--nocapture"])
        .env(CHILD_PATH, &path).stdin(Stdio::piped()).stdout(Stdio::piped())
        .spawn().unwrap();
    let mut output = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert_ne!(
            output.read_line(&mut line).unwrap(),
            0,
            "child exited before acquiring SQLite lock"
        );
        if line.contains("SQLITE_LOCK_HELD") {
            break;
        }
    }
    let failure = crate::project_storage::begin_write(&mut db, SHORT).unwrap_err();
    assert!(
        failure.find_source::<BeginBusyExhausted>().is_some(),
        "{failure:?}"
    );
    assert!(busy(failure.find_source::<rusqlite::Error>().unwrap()));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM accept_preparation_requests",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    child.stdin.take().unwrap().write_all(&[1]).unwrap();
    assert!(child.wait().unwrap().success());
    let tx = crate::project_storage::begin_write(&mut db, SHORT).unwrap();
    tx.execute("INSERT INTO accept_preparation_requests VALUES(?1,?2,?3,?4)", ("original", project.as_str(), serde_json::json!({"commandId":"original","projectId":project.as_str(),"changeId":"change:original","revision":0,"acceptanceBasis":"basis"}).to_string(), "{\"state\":\"running\"}")).unwrap();
    tx.commit().unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM accept_preparation_requests",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    crate::project_storage::close_project_storage(&path).unwrap();
}

#[test]
fn invalid_retry_counts_never_begin_a_transaction() {
    let mut db = Connection::open_in_memory().unwrap();
    for attempts in [0, SHORT.backoff.len() + 2] {
        let error = begin_write(&mut db, BeginWritePolicy { attempts, ..SHORT }).unwrap_err();
        assert!(!is_transient_write_contention(&error));
        assert!(db.is_autocommit());
    }
}
