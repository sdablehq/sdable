#![cfg(test)]
use super::*;
use sdable_core::authority::{AttemptId, ChangeId};
use sdable_core::session::{AgentTurnOutcome, AgentTurnPhase, AgentTurnStatus, TurnId};

struct Fixture {
    _directory: tempfile::TempDir,
    path: PathBuf,
    project: ProjectId,
    session: SessionId,
    controller: Arc<SessionController>,
    observed: Arc<Mutex<Vec<AgentTurn>>>,
}

impl Fixture {
    fn new() -> Self {
        Self::with_change(None)
    }

    fn with_change(subject: Option<(ChangeId, AttemptId)>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("turn-notifications".to_owned());
        let mut store = SessionStore::default();
        let session = if let Some((change, attempt)) = subject {
            store.open_change_session(
                &project,
                change,
                vec![],
                sdable_core::authority::Stage::Running,
                Some(attempt),
                "codex".into(),
                "open".into(),
            )
        } else {
            store.open_global_session(
                &project,
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
        }
        .unwrap()
        .id;
        SessionStore::create_project_database(&path, &project, &store).unwrap();
        let controller = Arc::new(SessionController::new());
        controller.register(&project, path.clone()).unwrap();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::clone(&observed);
        let committed_path = path.clone();
        controller.observe_turns(move |turn| {
            let connection = rusqlite::Connection::open_with_flags(
                &committed_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            let persisted = connection.query_row(
                "SELECT session_id,event_id,status,phase,outcome,revision,finished_at_ms,error FROM turns WHERE id=?1",
                [turn.id.as_str()],
                |row| Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                )),
            ).unwrap();
            assert_eq!(persisted, (
                turn.session_id.as_str().to_owned(),
                turn.event_id.clone(),
                serde_json::to_string(&turn.status).unwrap(),
                serde_json::to_string(&turn.phase).unwrap(),
                turn.outcome.map(|outcome| serde_json::to_string(&outcome).unwrap()),
                i64::try_from(turn.revision).unwrap(),
                turn.finished_at_ms.map(|value| i64::try_from(value).unwrap()),
                turn.error.clone(),
            ));
            output.lock().unwrap().push(turn.clone());
        });
        Self {
            _directory: directory,
            path,
            project,
            session,
            controller,
            observed,
        }
    }

    fn admit(&self, suffix: &str) -> SessionTurnGuard {
        let (cancel, _) = mpsc::channel();
        self.controller
            .register_turn(
                format!("stream:{suffix}"),
                self.project.clone(),
                self.session.clone(),
                "model".into(),
                None,
                None,
                None,
                TurnId::from(format!("turn:{suffix}")),
                "input".into(),
                format!("assistant:{suffix}"),
                cancel,
            )
            .unwrap()
    }
}

#[test]
fn release_notification_follows_terminal_commit_and_releases_active_slot() {
    let fixture = Fixture::new();
    let mut guard = fixture.admit("release");
    let releases = Arc::new(Mutex::new(Vec::new()));
    let observed = Arc::clone(&releases);
    let controller = Arc::downgrade(&fixture.controller);
    fixture
        .controller
        .observe_turn_releases(move |session, turn| {
            assert!(
                !controller
                    .upgrade()
                    .unwrap()
                    .has_active_turn(session.as_str())
            );
            observed
                .lock()
                .unwrap()
                .push((session.clone(), turn.clone()));
        });
    fixture
        .controller
        .mutate_durable_turn(&fixture.project, |next| {
            next.finish_turn(
                guard.turn_id(),
                AgentTurnStatus::Completed,
                None,
                None,
                now_ms(),
            )
            .map(|_| ())
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
    assert!(releases.lock().unwrap().is_empty());
    assert!(fixture.controller.has_active_turn(fixture.session.as_str()));
    let turn_id = guard.turn_id().clone();
    drop(guard);
    assert_eq!(
        *releases.lock().unwrap(),
        vec![(fixture.session.clone(), turn_id)]
    );
}

#[test]
fn committed_lifecycle_notifies_without_prose_and_idempotent_state_is_silent() {
    let fixture = Fixture::new();
    let mut guard = fixture.admit("normal");
    guard.mark_running().unwrap();
    fixture
        .controller
        .mark_session_turn_dispatched(fixture.session.as_str())
        .unwrap();
    let dispatched_count = fixture.observed.lock().unwrap().len();
    fixture
        .controller
        .mark_session_turn_dispatched(fixture.session.as_str())
        .unwrap();
    assert_eq!(fixture.observed.lock().unwrap().len(), dispatched_count);
    guard.mark_settling().unwrap();
    fixture
        .controller
        .mutate_durable_turn(&fixture.project, |next| {
            next.finish_turn(
                guard.turn_id(),
                AgentTurnStatus::Completed,
                Some("provider".into()),
                None,
                now_ms(),
            )
            .map(|_| ())
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
    let notifications = fixture.observed.lock().unwrap().clone();
    assert_eq!(
        notifications
            .iter()
            .map(|turn| turn.phase)
            .collect::<Vec<_>>(),
        vec![
            AgentTurnPhase::Accepted,
            AgentTurnPhase::Dispatching,
            AgentTurnPhase::Dispatched,
            AgentTurnPhase::Settling,
            AgentTurnPhase::Terminal,
        ]
    );
    assert!(
        notifications
            .windows(2)
            .all(|pair| pair[0].revision < pair[1].revision)
    );
    assert_eq!(
        notifications.last().unwrap().outcome,
        Some(AgentTurnOutcome::Completed)
    );
    assert!(
        fixture
            .controller
            .history_messages(fixture.session.as_str())
            .unwrap()
            .0
            .is_empty()
    );
    drop(guard);
    assert_eq!(fixture.observed.lock().unwrap().len(), notifications.len());
}

#[test]
fn cancellation_and_lost_worker_publish_their_original_core_outcomes() {
    let fixture = Fixture::new();
    let guard = fixture.admit("cancel");
    guard.mark_running().unwrap();
    fixture
        .controller
        .mark_session_turn_dispatched(fixture.session.as_str())
        .unwrap();
    fixture
        .controller
        .cancel_turn(fixture.session.as_str())
        .unwrap();
    assert_eq!(
        fixture.observed.lock().unwrap().last().unwrap().status,
        AgentTurnStatus::Cancelling
    );
    drop(guard);
    let terminal = fixture.observed.lock().unwrap().last().unwrap().clone();
    assert_eq!(terminal.phase, AgentTurnPhase::Terminal);
    assert_eq!(terminal.outcome, Some(AgentTurnOutcome::Unknown));
    assert_eq!(
        fixture
            .controller
            .snapshot(&fixture.project)
            .unwrap()
            .turn(&terminal.id),
        Some(terminal)
    );
}

#[test]
fn adopting_an_already_committed_transaction_notifies_and_unrelated_writes_do_not() {
    let fixture = Fixture::new();
    let guard = fixture.admit("adopt");
    let count = fixture.observed.lock().unwrap().len();
    let mut store = fixture.controller.lock(&fixture.project).unwrap();
    store.persist(store.clone()).unwrap();
    assert_eq!(fixture.observed.lock().unwrap().len(), count);
    let mut next = store.clone();
    next.mark_turn_running(guard.turn_id()).unwrap();
    next.persist_project_delta(&fixture.path, &fixture.project, &store)
        .unwrap();
    store.adopt_committed(next.clone()).unwrap();
    assert_eq!(
        fixture.observed.lock().unwrap().last().cloned(),
        next.turn(guard.turn_id())
    );
    assert_eq!(fixture.observed.lock().unwrap().len(), count + 1);
    drop(store);
    drop(guard);
}

#[test]
fn turn_activity_only_notifies_for_committed_active_edges() {
    let change = ChangeId::from("change:activity".to_owned());
    let attempt = AttemptId::from("attempt:activity".to_owned());
    assert_turn_activity_edges(
        Fixture::with_change(Some((change.clone(), attempt))),
        Some(SessionSubject::Change { change_id: change }),
    );
    assert_turn_activity_edges(Fixture::new(), None);
}

fn assert_turn_activity_edges(fixture: Fixture, subject: Option<SessionSubject>) {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let output = Arc::clone(&observed);
    fixture
        .controller
        .observe_turn_activity(move |project, session, subject, active| {
            output.lock().unwrap().push((
                project.clone(),
                session.clone(),
                subject.cloned(),
                active,
            ));
        });

    fixture
        .controller
        .mutate_durable_turn(&fixture.project, |next| {
            next.enqueue_message(
                &fixture.session,
                TurnId::from("queued".to_owned()),
                sdable_core::session::QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: None,
                    model: "model".into(),
                    reasoning_effort: None,
                    service_tier: None,
                    content: "ordinary queued message".into(),
                    images: vec![],
                    output_locale: "zh-CN".into(),
                    permission_mode: "requestApproval".into(),
                },
            )
            .unwrap();
            Ok(())
        })
        .unwrap();
    assert!(observed.lock().unwrap().is_empty());

    let started = (
        fixture.project.clone(),
        fixture.session.clone(),
        subject.clone(),
        true,
    );
    let mut guard = fixture.admit("activity");
    guard.mark_running().unwrap();
    fixture
        .controller
        .mark_session_turn_dispatched(fixture.session.as_str())
        .unwrap();
    fixture
        .controller
        .mark_session_turn_dispatched(fixture.session.as_str())
        .unwrap();
    guard.mark_settling().unwrap();
    assert_eq!(*observed.lock().unwrap(), [started.clone()]);

    fixture
        .controller
        .mutate_durable_turn(&fixture.project, |next| {
            next.finish_turn(
                guard.turn_id(),
                AgentTurnStatus::Completed,
                None,
                None,
                now_ms(),
            )
            .map(|_| ())
        })
        .unwrap();
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    let ended = (
        fixture.project.clone(),
        fixture.session.clone(),
        subject,
        false,
    );
    assert_eq!(*observed.lock().unwrap(), [started, ended]);
}
