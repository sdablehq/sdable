#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{AuthorityStore, ChangeId, CommandId},
    authority_storage::AuthorityRepository,
    session::{SessionId, SessionReadScope, SessionStore},
};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

pub(in crate::commands) struct Fixture {
    pub directory: tempfile::TempDir,
    pub controller: Arc<crate::control_plane::change::ChangeController>,
    pub sessions: Arc<agent_runtime::SessionController>,
    pub project: ProjectId,
    pub change: ChangeId,
    pub session: SessionId,
}
impl Fixture {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let project = ProjectId::from("reader:host".to_owned());
        let mut store = AuthorityStore::default();
        let change = store
            .create_change_with_description(
                &project,
                CommandId::from("create".to_owned()),
                "Before".into(),
                "Before description".into(),
                vec![],
                vec![],
                vec![],
                None,
            )
            .unwrap();
        let change = crate::commands::definition_recovery::test_support::qualify_store(
            &mut store, &project, &change,
        );
        let controller = Arc::new(crate::control_plane::change::make_controller(
            store,
            directory.path().join("project.sqlite3"),
        ));
        let path = directory.path().join("project.sqlite3");
        let mut session_store = SessionStore::default();
        let session = session_store
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                change.stage,
                None,
                "codex".into(),
                "open".into(),
            )
            .unwrap();
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            &mut session_store,
            &session.id,
            "initial",
            sdable_core::session::SessionAnchorKind::UserMessage,
        );
        session_store
            .finish_turn(
                &turn.id,
                sdable_core::session::AgentTurnStatus::Completed,
                None,
                None,
                20,
            )
            .unwrap();
        session_store
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        let sessions = Arc::new(agent_runtime::SessionController::new());
        sessions.register(&project, path).unwrap();
        Self {
            directory,
            controller,
            sessions,
            project,
            change: change.id,
            session: session.id,
        }
    }

    pub fn while_writers_wait<T: Send + 'static>(
        &self,
        read: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let path = self.directory.path().join("project.sqlite3");
        let project = self.project.clone();
        let change = self.change.clone();
        let session = self.session.clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let controller = self.sessions.clone();
        let active = std::thread::spawn(move || {
            let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
            let before = repo.change(&project, &change).unwrap();
            let mut sessions = controller.lock_family(&session).unwrap();
            let (_, committed) = repo
                .update_change_with_sessions(
                    &project,
                    &change,
                    &[CommandId::from("joint".to_owned())],
                    &sessions,
                    |authority, sessions| {
                        authority
                            .update_change_draft(
                                &project,
                                &change,
                                CommandId::from("joint".to_owned()),
                                before.revision,
                                "After".into(),
                                "After description".into(),
                                vec![],
                                vec![],
                                vec![],
                                None,
                            )
                            .map_err(ErrorInput::source)?;
                        sessions
                            .archive_session(
                                &session,
                                "archive".into(),
                                sessions.session(&session).unwrap().revision,
                            )
                            .map_err(ErrorInput::source)?;
                        entered_tx.send(()).unwrap();
                        release_rx.recv_timeout(Duration::from_secs(15)).unwrap();
                        Ok(())
                    },
                )
                .unwrap();
            sessions.adopt_committed(committed).unwrap();
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let (waiting_tx, waiting_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let controller = self.controller.clone();
        let project = self.project.clone();
        let waiting = waiting_tx.clone();
        let done = done_tx.clone();
        let authority_writer = std::thread::spawn(move || {
            controller
                .authority
                .write_owned(&project, |repo| {
                    waiting.send(()).unwrap();
                    repo.create_change(
                        &project,
                        CommandId::from("queued".to_owned()),
                        sdable_core::authority::CreateChangeInput {
                            title: "Queued".into(),
                            ..Default::default()
                        },
                    )
                    .map_err(ErrorInput::from)?;
                    done.send(()).unwrap();
                    Ok(())
                })
                .unwrap();
        });
        let sessions = self.sessions.clone();
        let project = self.project.clone();
        let session_writer = std::thread::spawn(move || {
            waiting_tx.send(()).unwrap();
            let mut guard = sessions.lock(&project).unwrap();
            let mut next = guard.clone();
            next.open_global_session(
                &project,
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                "queued-session".into(),
            )
            .unwrap();
            guard.persist(next).unwrap();
            done_tx.send(()).unwrap();
        });
        for _ in 0..2 {
            waiting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert!(done_rx.recv_timeout(Duration::from_millis(50)).is_err());
        let (read_tx, read_rx) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            assert!(read_tx.send(read()).is_ok());
        });
        let observed = read_rx.recv_timeout(Duration::from_secs(2));
        let writers_still_waiting = done_rx.try_recv().is_err();
        release_tx.send(()).unwrap();
        active.join().unwrap();
        authority_writer.join().unwrap();
        session_writer.join().unwrap();
        reader.join().unwrap();
        assert!(
            writers_still_waiting,
            "read must finish before the active transaction releases"
        );
        observed.expect("actual Host reader must bypass both domain writers")
    }
}

#[test]
fn slow_external_work_does_not_block_same_or_other_project_reads() {
    let fixture = Fixture::new();
    let directory = fixture.directory.path();
    let other = ProjectId::from("reader:other".to_owned());
    let other_path = directory.join("other.sqlite3");
    sdable_core::project_storage::ProjectDatabase::create(&other_path, &other).unwrap();
    let repository = AuthorityRepository::open_project(&other_path, &other).unwrap();
    let other_resources = directory.join("other-resources");
    std::fs::create_dir_all(&other_resources).unwrap();
    fixture
        .controller
        .register(other.clone(), repository, other_resources)
        .unwrap();

    let counter = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let long_order = counter.clone();
    let long = std::thread::spawn(move || {
        let revision = controller
            .authority
            .read_owned_ordered(&project, &long_order, |repository, revision| {
                repository
                    .read_session_scope(&project, &SessionReadScope::Project)
                    .map(|_| revision)
            })
            .unwrap();
        started_tx.send(revision).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        revision
    });
    let first = started_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    let same_project = fixture
        .controller
        .authority
        .read_owned_ordered(&fixture.project, &counter, |repository, revision| {
            repository
                .read_session_scope(&fixture.project, &SessionReadScope::Project)
                .map(|_| revision)
        })
        .unwrap();
    let other_project = fixture
        .controller
        .authority
        .read_owned_ordered(&other, &counter, |repository, revision| {
            repository
                .read_session_scope(&other, &SessionReadScope::Project)
                .map(|_| revision)
        })
        .unwrap();

    assert!(same_project > first);
    assert!(other_project > same_project);
    release_tx.send(()).unwrap();
    assert_eq!(long.join().unwrap(), first);
}

#[test]
fn later_order_reads_a_snapshot_at_least_as_new() {
    let fixture = Fixture::new();
    let counter = std::sync::atomic::AtomicU64::new(0);
    let read = |counter: &std::sync::atomic::AtomicU64| -> (u64, u64) {
        fixture
            .controller
            .authority
            .read_owned_ordered(&fixture.project, counter, |repository, revision| {
                repository
                    .query_change_cards(
                        &fixture.project,
                        &sdable_core::authority::ChangeListQuery::default(),
                        &crate::commands::change_query::epoch(),
                        true,
                    )
                    .map(|page| (revision, page.total_count))
            })
            .unwrap()
    };
    let (first_revision, first_count) = read(&counter);
    assert_eq!(first_count, 1);
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |authority| {
            authority
                .create_change(
                    &fixture.project,
                    CommandId::from("second".to_owned()),
                    sdable_core::authority::CreateChangeInput {
                        title: "Second".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let (second_revision, second_count) = read(&counter);
    assert!(second_revision > first_revision);
    assert_eq!(
        second_count, 2,
        "a later order must not observe the earlier committed snapshot"
    );
}

#[test]
fn material_detail_observes_committed_revision_while_writers_wait() {
    use crate::commands::work_round::CoordinatorRead;
    let fixture = Fixture::new();
    let controller = fixture.controller.clone();
    let sessions = fixture.sessions.clone();
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let observed = fixture.while_writers_wait(move || {
        let order = std::sync::atomic::AtomicU64::new(0);
        let missing = controller
            .change_detail_ordered(
                CoordinatorRead::from_test_sessions(&sessions),
                &project,
                &ChangeId::from("missing".to_owned()),
                &order,
            )
            .err()
            .unwrap();
        assert!(matches!(
            missing.find_source::<sdable_core::authority::AuthorityError>(),
            Some(sdable_core::authority::AuthorityError::ChangeNotFound(_))
        ));
        let (runtime, _, _) = controller
            .change_detail_ordered(
                CoordinatorRead::from_test_sessions(&sessions),
                &project,
                &change,
                &order,
            )
            .unwrap();
        (runtime.change.title, runtime.change.description)
    });
    assert_eq!(observed, ("Before".into(), "Before description".into()));
    let (runtime, _, _) = fixture
        .controller
        .change_detail_ordered(
            CoordinatorRead::from_test_sessions(&fixture.sessions),
            &fixture.project,
            &fixture.change,
            &std::sync::atomic::AtomicU64::new(0),
        )
        .unwrap();
    assert_eq!(runtime.change.title, "After");
    assert_eq!(runtime.change.description, "After description");
}
