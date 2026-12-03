#![cfg(test)]
use super::*;
use sdable_core::session::{SessionAnchorKind, SessionMessageSource, SessionSpace, TurnId};

struct Fixture {
    _root: tempfile::TempDir,
    path: PathBuf,
    project: ProjectId,
    session: AgentSession,
    controller: SessionController,
}
impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("project.sqlite");
        let project = ProjectId::from("read-busy".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        let turn = TurnId::from("input".to_owned());
        store
            .begin_turn(
                turn.clone(),
                &session.id,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "event".into(),
                1,
            )
            .unwrap();
        for event in ["first", "second"] {
            store
                .admit_human_anchor(
                    &session.id,
                    &turn,
                    event,
                    SessionAnchorKind::UserMessage,
                    SessionMessageSource::Composer,
                    "title",
                )
                .unwrap();
        }
        store
            .finish_turn(
                &turn,
                sdable_core::session::AgentTurnStatus::Completed,
                None,
                None,
                2,
            )
            .unwrap();
        let session = store.session(&session.id).unwrap();
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let controller = SessionController::new();
        controller.register(&project, path.clone()).unwrap();
        Self {
            _root: root,
            path,
            project,
            session,
            controller,
        }
    }
    fn read(&self, command: &str, through: u64) -> Result<AgentSession, ErrorInput> {
        self.controller
            .lock_read_marker(&self.session.id, command)
            .unwrap()
            .mark_read(
                &self.session.id,
                command.into(),
                self.session.revision,
                Some(through),
            )
    }
    fn saved(&self) -> SessionStore {
        SessionStore::read_project_scope(
            &self.path,
            &self.project,
            &SessionReadScope::Session(self.session.id.clone()),
        )
        .unwrap()
    }
}

#[test]
fn busy_read_keeps_revision_unread_and_receipt_then_retries_same_command() {
    let f = Fixture::new();
    let db = rusqlite::Connection::open(&f.path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let before = f.saved();
    let start = std::time::Instant::now();
    assert_eq!(f.read("read", 0).unwrap(), f.session);
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    let unchanged = f.saved();
    assert_eq!(unchanged.session(&f.session.id).unwrap(), f.session);
    assert_eq!(
        unchanged.unread_event_count(&f.session.id),
        before.unread_event_count(&f.session.id)
    );
    db.execute_batch("ROLLBACK").unwrap();
    let marked = f.read("read", 1).unwrap();
    assert_eq!(marked.last_read_sequence, Some(1));
    assert_eq!(marked.revision, f.session.revision + 1);
    assert_eq!(f.saved().session(&f.session.id).unwrap(), marked);
    assert_eq!(f.read("read", 1).unwrap(), marked);
    assert!(f.read("read", 0).is_err());
}

#[test]
fn lock_release_allows_prefix_only_and_invalid_ranges_still_fail() {
    let f = Fixture::new();
    let db = rusqlite::Connection::open(&f.path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let marked = sdable_core::project_storage::after_next_begin_busy_for_test(
        move || db.execute_batch("ROLLBACK").unwrap(),
        || f.read("prefix", 0),
    )
    .unwrap();
    assert_eq!(marked.last_read_sequence, Some(0));
    assert_eq!(f.saved().unread_event_count(&f.session.id), 1);
    let error = f.read("beyond", 20).unwrap_err();
    assert!(matches!(
        error
            .find_source::<sdable_core::session::SessionError>()
            .unwrap()
            .root_failure(),
        sdable_core::session::SessionError::ReadBeyondTranscript { .. }
    ));
    assert_eq!(f.saved().session(&f.session.id).unwrap(), marked);
}

#[test]
fn nonbusy_storage_failure_is_not_deferred_and_does_not_adopt_candidate() {
    let f = Fixture::new();
    let mut guard = f
        .controller
        .lock_read_marker(&f.session.id, "read")
        .unwrap();
    let backup = f.path.with_extension("saved");
    std::fs::rename(&f.path, &backup).unwrap();
    std::fs::create_dir(&f.path).unwrap();
    let error = guard
        .mark_read(&f.session.id, "read".into(), f.session.revision, Some(0))
        .unwrap_err();
    assert!(
        !error
            .find_source::<sdable_core::session::SessionError>()
            .unwrap()
            .is_project_begin_busy()
    );
    assert_eq!(guard.session(&f.session.id).unwrap(), f.session);
    std::fs::remove_dir(&f.path).unwrap();
    std::fs::rename(&backup, &f.path).unwrap();
    assert_eq!(f.saved().session(&f.session.id).unwrap(), f.session);
}

#[test]
fn invalid_identity_and_schema_remain_errors_without_session_changes() {
    let f = Fixture::new();
    let mut guard = f
        .controller
        .lock_read_marker(&f.session.id, "read")
        .unwrap();
    let missing = SessionId::from("missing".to_owned());
    let error = guard
        .mark_read(&missing, "missing".into(), 0, Some(0))
        .unwrap_err();
    assert!(matches!(
        error
            .find_source::<sdable_core::session::SessionError>()
            .unwrap()
            .root_failure(),
        sdable_core::session::SessionError::SessionNotFound(_)
    ));
    let db = rusqlite::Connection::open(&f.path).unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    db.pragma_update(None, "user_version", 999999).unwrap();
    let error = guard
        .mark_read(&f.session.id, "schema".into(), f.session.revision, Some(0))
        .unwrap_err();
    assert!(
        !error
            .find_source::<sdable_core::session::SessionError>()
            .unwrap()
            .is_project_begin_busy()
    );
    assert_eq!(guard.session(&f.session.id).unwrap(), f.session);
    db.pragma_update(None, "user_version", version).unwrap();
    assert_eq!(f.saved().session(&f.session.id).unwrap(), f.session);
}

#[test]
fn recovered_busy_write_is_recorded_as_committed_without_message_content() {
    const CHILD: &str = "SDABLE_READ_DIAGNOSTIC_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "agent_runtime::session_controller::project_stores::read_marker_tests::recovered_busy_write_is_recorded_as_committed_without_message_content", "--nocapture"])
            .env(CHILD, "1").output().unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let root = tempfile::tempdir().unwrap();
    crate::runtime_log::host_diagnostics::install(root.path().to_owned(), "read-test").unwrap();
    lock_release_allows_prefix_only_and_invalid_ranges_still_fail();
    let log = crate::runtime_log::host_diagnostics::read(None).content;
    let observation = log
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|value| value["kind"] == "sessionWrite")
        .expect("Session write diagnostic");
    assert_eq!(observation["data"]["busy"], true);
    assert_eq!(observation["data"]["outcome"], "committed");
    assert_eq!(observation["data"].as_object().unwrap().len(), 4);
}
