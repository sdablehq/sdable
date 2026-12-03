#![cfg(test)]
use super::*;
const TEST_BACKOFF: &[Duration] = &[Duration::from_millis(5)];

#[test]
fn project_write_queue_saturation_is_a_pre_begin_deferral() {
    let error = SessionError::Persistence("write admission saturated".into()).with_cause(
        crate::error::ErrorInput::source(crate::project_storage::WriteAdmissionError::Saturated),
    );
    assert!(error.is_project_begin_busy());
}

#[test]
fn read_budget_exhaustion_preserves_facts_and_same_command_can_later_commit() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let session = before.session(&fixture.a).unwrap();
    let through = before.latest_anchor_sequence(&fixture.a).unwrap();
    let mut next = before.clone();
    next.mark_read(
        &fixture.a,
        "busy-read".into(),
        session.revision,
        Some(through),
    )
    .unwrap();
    let blocker = open_project(&fixture.path, &fixture.project, true).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let started = Instant::now();
    let error = next
        .persist_project_read_delta(&fixture.path, &fixture.project, &before)
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(error.is_project_begin_busy());
    assert!(
        crate::error::ErrorInput::from(error)
            .find_source::<rusqlite::Error>()
            .is_some()
    );
    let unchanged = fixture.all();
    assert_eq!(unchanged.session(&fixture.a).unwrap(), session);
    assert_eq!(unchanged.session(&fixture.b), before.session(&fixture.b));
    assert!(!unchanged.command_payloads.contains_key("busy-read"));
    blocker.execute_batch("ROLLBACK").unwrap();
    next.persist_project_read_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let committed = fixture.all();
    assert_eq!(
        committed.session(&fixture.a).unwrap().last_read_sequence,
        Some(through)
    );
    assert!(committed.command_payloads.contains_key("busy-read"));
    assert_eq!(committed.session(&fixture.b), before.session(&fixture.b));
}

#[test]
fn ordinary_budget_retries_after_initial_wait_without_duplicate_receipts() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let mut next = before.clone();
    let created = open_session(&mut next, &fixture.project, "busy-new-session");
    let blocker = open_project(&fixture.path, &fixture.project, true).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2200));
        blocker.execute_batch("ROLLBACK").unwrap();
    });
    next.persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    release.join().unwrap();
    let committed = fixture.all();
    assert_eq!(committed.sessions.len(), before.sessions.len() + 1);
    assert_eq!(committed.session(&created), next.session(&created));
    assert_eq!(
        committed.command_payloads.len(),
        before.command_payloads.len() + 1
    );
    assert_eq!(committed.session(&fixture.b), before.session(&fixture.b));
}

#[test]
fn schema_failure_is_not_read_deferral() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let session = before.session(&fixture.a).unwrap();
    let mut next = before.clone();
    next.mark_read(
        &fixture.a,
        "failed-read".into(),
        session.revision,
        before.latest_anchor_sequence(&fixture.a),
    )
    .unwrap();
    let db = open_project(&fixture.path, &fixture.project, true).unwrap();
    db.execute_batch("CREATE TRIGGER fail_read BEFORE UPDATE ON sessions BEGIN SELECT RAISE(ABORT, 'read-write-failure'); END;").unwrap();
    let error = next
        .persist_project_read_delta(&fixture.path, &fixture.project, &before)
        .unwrap_err();
    assert!(!error.is_project_begin_busy());
    assert!(
        error
            .to_string()
            .contains("unexpected or changed trigger fail_read")
    );
    db.execute_batch("DROP TRIGGER fail_read").unwrap();
    let unchanged = fixture.all();
    assert_eq!(unchanged.session(&fixture.a).unwrap(), session);
    assert!(!unchanged.command_payloads.contains_key("failed-read"));
}

#[test]
fn ordinary_exhaustion_returns_persistence_failure_and_preserves_other_sessions() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let mut next = before.clone();
    open_session(&mut next, &fixture.project, "exhausted-session");
    let blocker = open_project(&fixture.path, &fixture.project, true).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let error = next
        .persist_project_delta_with_policy(
            &fixture.path,
            &fixture.project,
            &before,
            crate::project_storage::BeginWritePolicy {
                operation: "session",
                attempts: 2,
                wait: Duration::from_millis(20),
                total: Duration::from_millis(100),
                backoff: TEST_BACKOFF,
            },
        )
        .unwrap_err();
    assert!(matches!(error.root_failure(), SessionError::Persistence(_)));
    assert!(error.is_project_begin_busy());
    let unchanged = fixture.all();
    assert_eq!(unchanged.sessions, before.sessions);
    assert_eq!(unchanged.command_payloads, before.command_payloads);
}

#[test]
fn read_competition_release_commits_requested_prefix_and_keeps_newer_unread() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let through = before.latest_anchor_sequence(&fixture.a).unwrap() - 1;
    let mut next = before.clone();
    next.mark_read(
        &fixture.a,
        "released-read".into(),
        before.session(&fixture.a).unwrap().revision,
        Some(through),
    )
    .unwrap();
    let blocker = open_project(&fixture.path, &fixture.project, true).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        blocker.execute_batch("ROLLBACK").unwrap();
    });
    next.persist_project_read_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    release.join().unwrap();
    let committed = fixture.all();
    assert_eq!(
        committed.session(&fixture.a).unwrap().last_read_sequence,
        Some(through)
    );
    assert!(committed.latest_anchor_sequence(&fixture.a).unwrap() > through);
    assert!(committed.command_payloads.contains_key("released-read"));
}

#[test]
fn statement_failure_rolls_back_and_is_not_begin_exhaustion() {
    let fixture = Fixture::new(2);
    let before = fixture.all();
    let mut next = before.clone();
    next.mark_read(
        &fixture.a,
        "statement-failed-read".into(),
        before.session(&fixture.a).unwrap().revision,
        before.latest_anchor_sequence(&fixture.a),
    )
    .unwrap();
    let mut db = open_project(&fixture.path, &fixture.project, true).unwrap();
    let tx = crate::project_storage::begin_write(
        &mut db,
        crate::project_storage::BeginWritePolicy::READ_POSITION,
    )
    .unwrap();
    tx.execute_batch("CREATE TEMP TRIGGER fail_read BEFORE UPDATE ON sessions BEGIN SELECT RAISE(ABORT, 'read-write-failure'); END;").unwrap();
    let error = next
        .persist_project_delta_in(&tx, &fixture.project, &before)
        .unwrap_err();
    assert!(!error.is_project_begin_busy());
    assert!(error.to_string().contains("read-write-failure"));
    drop(tx);
    let unchanged = fixture.all();
    assert_eq!(unchanged.sessions, before.sessions);
    assert_eq!(unchanged.command_payloads, before.command_payloads);
}
