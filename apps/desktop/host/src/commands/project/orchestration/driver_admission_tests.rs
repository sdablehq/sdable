#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;
use sdable_core::{
    authority::{AuthorityError, CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    command_execution::{CommandExecutor, CommandObserver},
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

struct PausedGit {
    gate: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
    calls: AtomicUsize,
}
impl PausedGit {
    fn visit(&self, command: &Command) {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if command.get_args().any(|arg| arg == "rev-parse") {
            if let Some((entered, release)) = self.gate.lock().unwrap().take() {
                entered.send(()).unwrap();
                release.recv_timeout(Duration::from_secs(15)).unwrap();
            }
        }
    }
}
impl CommandExecutor for PausedGit {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.visit(&command);
        crate::control_plane::process::command_executor().output(command, input, timeout, lease)
    }
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.visit(&command);
        crate::control_plane::process::command_executor()
            .output_observed(command, input, timeout, lease, observer)
    }
}
fn git(source: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(source)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}
fn fixture() -> (Fixture, PathBuf, String) {
    let fixture = Fixture::new();
    let source = fixture.directory.path().join("source");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init", "-b", "main"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    let head = git(&source, &["rev-parse", "HEAD"]);
    {
        fixture
            .controller
            .authority
            .write_owned(&fixture.project, |repository| {
                repository.change(&fixture.project, &fixture.change).unwrap();
                repository
                    .set_change_prepared(&fixture.project, &fixture.change, 0, true, "mark")
                    .unwrap();
                let revision = repository
                    .orchestration_read()
                    .orchestration_snapshot(&fixture.project)
                    .unwrap()
                    .configuration
                    .revision;
                repository
                    .orchestration()
                    .play_orchestration(
                        &fixture.project,
                        revision,
                        Delegation {
                            id: "human".into(),
                            policy: POLICY.into(),
                            granted_at_ms: 1,
                        },
                    )
                    .unwrap();
                Ok::<(), ErrorInput>(())
            })
            .unwrap();
    }
    (fixture, source, head)
}
fn admit_prepared_draft(
    controller: &crate::control_plane::change::ChangeController,
    project: &ProjectId,
    id: &str,
    git: &crate::git::GitSession,
    source: &Path,
) -> Result<Option<AdmittedOperation>, ErrorInput> {
    let prepared = controller.authority.read_owned(project, |repository| {
        Ok(repository
            .orchestration_read()
            .next_prepared_candidate(project)?)
    })?;
    let Some(prepared) = prepared else {
        return Ok(None);
    };
    let reference = prepared.reference.clone();
    let (_, commit) = super::super::change_draft::resolve_change_ref(git, source, reference)?;
    let basis = serde_json::json!({"revision":prepared.revision,"commit":commit});
    controller.authority.write_owned(project, |repository| {
        repository
            .orchestration()
            .admit_next_prepared_with_basis(project, id, &prepared, basis)
            .map_err(ErrorInput::from)
    })
}

struct Pending {
    worker: std::thread::JoinHandle<Result<Option<AdmittedOperation>, ErrorInput>>,
    reached: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
    executor: Arc<PausedGit>,
}
fn start(fixture: &Fixture, source: &Path) -> Pending {
    let (entered, reached) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let executor = Arc::new(PausedGit {
        gate: Mutex::new(Some((entered, released))),
        calls: AtomicUsize::new(0),
    });
    let session = crate::commands::definition_materials::test_git().with_executor(executor.clone());
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let source = source.to_path_buf();
    let worker = std::thread::spawn(move || {
        admit_prepared_draft(&controller, &project, "start", &session, &source)
    });
    Pending {
        worker,
        reached,
        release,
        executor,
    }
}

#[test]
fn actual_git_callback_allows_same_project_session_commit_before_git_resumes() {
    let (fixture, source, head) = fixture();
    let pending = start(&fixture, &source);
    pending
        .reached
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    let sessions = fixture.sessions.clone();
    let project = fixture.project.clone();
    let (committed, result) = mpsc::channel();
    let writer = std::thread::spawn(move || {
        let mut guard = sessions.lock(&project).unwrap();
        let mut next = guard.clone();
        next.open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "agent".into(),
            "during-git".into(),
        )
        .unwrap();
        committed.send(guard.persist(next)).unwrap();
    });
    let observed = result.recv_timeout(Duration::from_secs(2));
    pending.release.send(()).unwrap();
    writer.join().unwrap();
    let operation = pending.worker.join().unwrap().unwrap().unwrap();
    observed
        .expect("Session SQL commit must complete while the real Git owner is paused")
        .unwrap();
    assert_eq!(operation.link().basis["commit"], head);
    assert!(
        fixture
            .sessions
            .read(&fixture.project)
            .unwrap()
            .session_for_open_command("during-git")
            .is_some()
    );
    let calls = pending.executor.calls.load(Ordering::SeqCst);
    let git =
        crate::commands::definition_materials::test_git().with_executor(pending.executor.clone());
    assert!(
        admit_prepared_draft(
            &fixture.controller,
            &fixture.project,
            "later",
            &git,
            &source
        )
        .unwrap()
        .is_none()
    );
    assert_eq!(
        pending.executor.calls.load(Ordering::SeqCst),
        calls,
        "consumed marker must not replay Git"
    );
}

#[test]
fn prepared_draft_git_observation_does_not_hold_the_authority_writer() {
    let (fixture, source, head) = fixture();
    let pending = start(&fixture, &source);
    pending
        .reached
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    let controller = fixture.controller.clone();
    let project = fixture.project.clone();
    let (committed, result) = mpsc::channel();
    let writer = std::thread::spawn(move || {
        let created = controller.authority.write_owned(&project, |repository| {
            repository
                .create_change(
                    &project,
                    CommandId::from("during-draft-git".to_owned()),
                    CreateChangeInput {
                        title: "Concurrent".into(),
                        description: "Concurrent".into(),
                        ..Default::default()
                    },
                )
                .map(|_| ())
                .map_err(ErrorInput::from)
        });
        committed.send(created).unwrap();
    });
    let observed = result.recv_timeout(Duration::from_secs(2));
    pending.release.send(()).unwrap();
    writer.join().unwrap();
    let operation = pending.worker.join().unwrap().unwrap().unwrap();
    observed
        .expect("Authority write must complete while the Draft Git observation is paused")
        .unwrap();
    assert_eq!(operation.link().basis["commit"], head);
}

#[test]
fn actual_git_observation_is_rejected_if_change_revision_changes_while_paused() {
    let (fixture, source, _) = fixture();
    let pending = start(&fixture, &source);
    pending
        .reached
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    let path = fixture.directory.path().join("project.sqlite3");
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let (changed, result) = mpsc::channel();
    let writer = std::thread::spawn(move || -> Result<(), AuthorityError> {
        let mut repository = AuthorityRepository::open_project(&path, &project)?;
        let before = repository.change(&project, &change)?;
        repository
            .update_change(&project, &change, &[], &[], |authority| {
                authority
                    .update_change_draft(
                        &project,
                        &change,
                        CommandId::from("edit".to_owned()),
                        before.revision,
                        "Changed".into(),
                        "Changed basis".into(),
                        vec![],
                        vec![],
                        vec![],
                        None,
                    )
                    .map_err(ErrorInput::source)
            })
            .unwrap();
        changed.send(()).unwrap();
        Ok(())
    });
    let committed = result.recv_timeout(Duration::from_secs(2));
    pending.release.send(()).unwrap();
    writer.join().unwrap().unwrap();
    let operation = pending.worker.join().unwrap().unwrap();
    committed.expect("basis edit must commit outside the Git callback transaction");
    assert!(operation.is_none());
    assert!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |repository| {
                repository
                    .orchestration_read()
                    .orchestration_operation("start")
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .is_none()
    );
}

#[test]
fn actual_git_failure_leaves_reservation_empty_and_explicit_retry_records_once() {
    let (fixture, source, head) = fixture();
    let missing = fixture.directory.path().join("not-a-repository");
    std::fs::create_dir(&missing).unwrap();
    let git = crate::commands::definition_materials::test_git();
    assert!(
        admit_prepared_draft(
            &fixture.controller,
            &fixture.project,
            "start",
            &git,
            &missing
        )
        .is_err()
    );
    assert!(
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |repository| {
                repository
                    .orchestration_read()
                    .orchestration_snapshot(&fixture.project)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .subscriptions
            .is_empty()
    );
    let operation = admit_prepared_draft(
        &fixture.controller,
        &fixture.project,
        "start",
        &git,
        &source,
    )
    .unwrap()
    .unwrap();
    assert_eq!(operation.link().basis["commit"], head);
    let snapshot = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repository| {
            repository
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        (snapshot.subscriptions.len(), snapshot.operations.len()),
        (1, 1)
    );
}

fn record_start(fixture: &Fixture, id: &str) -> OrchestrationOperation {
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            let op = repository
                .orchestration()
                .admit_next_prepared(&fixture.project, id, |_| Ok(serde_json::json!({})))?
                .expect("prepared Draft should be admitted");
            Ok(op.operation().clone())
        })
        .unwrap()
}

fn settle_receipt(
    fixture: &Fixture,
    id: &str,
    outcome: OperationState,
    result: serde_json::Value,
) -> Result<(), ErrorInput> {
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            Ok(repository.orchestration().settle_orchestration_operation(
                &fixture.project,
                id,
                outcome,
                Some(result),
            )?)
        })
}

#[test]
fn restart_keeps_an_unstarted_delegated_start_recoverable() {
    let (fixture, _, _) = fixture();
    let start = record_start(&fixture, "start");
    let (lifecycle, operation, active, paused) = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repository| {
            let before = repository.change(&fixture.project, &fixture.change)?;
            assert_eq!(before.stage, sdable_core::authority::Stage::Draft);
            assert!(before.attempt_id.is_none());
            repository
                .orchestration()
                .prepare_after_restart(&fixture.project)?;
            let lifecycle =
                repository.observe_change_lifecycle(&fixture.project, &fixture.change)?;
            let snapshot = repository
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?;
            let operation = snapshot
                .operations
                .iter()
                .find(|operation| operation.id == start.id)
                .cloned()
                .expect("the admitted Start remains persisted across restart");
            let active = snapshot
                .subscriptions
                .iter()
                .find(|subscription| subscription.id == start.subscription_id)
                .and_then(|subscription| subscription.active_operation_id.clone());
            Ok::<_, ErrorInput>((lifecycle, operation, active, snapshot.configuration.paused))
        })
        .unwrap();
    assert_eq!(lifecycle.stage, sdable_core::authority::Stage::Draft);
    assert!(!lifecycle.has_attempt);
    assert!(
        operation.state.unsettled(),
        "a Start that never dispatched must stay unsettled so it can be rebuilt"
    );
    assert_eq!(active.as_deref(), Some(start.id.as_str()));
    assert!(
        paused,
        "restart pauses the Coordinator until the Human explicitly plays"
    );
    let restored =
        AdmittedOperation::restore(fixture.project.clone(), fixture.change.clone(), operation);
    assert_eq!(restored.operation().id, start.id);
    assert_eq!(restored.change(), &fixture.change);
}

#[test]
fn worker_owns_settlement_without_blocking_another_operation() {
    let (fixture, _, _) = fixture();
    let start = record_start(&fixture, "start");
    let draft_worker = WorkerKey::Start(start.id.clone());
    let slots = Mutex::new(BTreeMap::from([(
        fixture.project.clone(),
        DriverSlot {
            in_flight: BTreeSet::from([draft_worker]),
            ..Default::default()
        },
    )]));
    let recover = |operation| {
        operation_for_recovery(
            &slots,
            &fixture.controller.authority,
            &fixture.project,
            operation,
        )
        .unwrap()
    };
    assert!(matches!(
        recover(start.clone()),
        OperationRecovery::WorkerOwned
    ));

    let other = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            let other = repo.create_change(
                &fixture.project,
                CommandId::from("other-draft".to_owned()),
                CreateChangeInput {
                    title: "Other".into(),
                    description: "Other prepared Draft".into(),
                    ..Default::default()
                },
            )?;
            let other = crate::commands::definition_recovery::test_support::qualify(
                repo,
                &fixture.project,
                &other,
            );
            repo.set_change_prepared(&fixture.project, &other.id, 0, true, "other-mark")?;
            Ok(other.id)
        })
        .unwrap();
    let other_start = record_start(&fixture, "other-start");
    assert!(
        matches!(recover(other_start.clone()), OperationRecovery::Unsettled(current) if current == other_start)
    );
    settle_receipt(
        &fixture,
        &other_start.id,
        OperationState::Succeeded,
        serde_json::json!({}),
    )
    .unwrap();
    let accept_worker = WorkerKey::Accept(other_start.subscription_id.clone());
    slots
        .lock()
        .unwrap()
        .get_mut(&fixture.project)
        .unwrap()
        .in_flight
        .insert(accept_worker);
    for (id, kind) in [
        ("prepare", OperationKind::PrepareAccept),
        ("accept", OperationKind::Accept),
    ] {
        let operation = fixture
            .controller
            .authority
            .write_owned(&fixture.project, |repo| {
                let op = repo
                    .orchestration()
                    .admit_orchestration_operation(
                        &fixture.project,
                        &other_start.subscription_id,
                        id,
                        kind,
                        serde_json::json!({}),
                    )?
                    .unwrap();
                assert_eq!(op.change(), &other);
                Ok(op.operation().clone())
            })
            .unwrap();
        assert!(matches!(recover(operation), OperationRecovery::WorkerOwned));
        settle_receipt(
            &fixture,
            id,
            OperationState::Succeeded,
            serde_json::json!({}),
        )
        .unwrap();
    }
}

#[test]
fn worker_terminal_receipt_survives_a_stale_driver_snapshot() {
    let (fixture, _, _) = fixture();
    let stale = record_start(&fixture, "start");
    let worker_receipt = serde_json::json!({"change": {}, "services": [], "sessionId": "first"});
    settle_receipt(
        &fixture,
        &stale.id,
        OperationState::Succeeded,
        worker_receipt.clone(),
    )
    .unwrap();

    let denied = settle_receipt(
        &fixture,
        &stale.id,
        OperationState::Succeeded,
        serde_json::json!({"status":"completed","sourceCommandId":stale.id}),
    )
    .unwrap_err();
    assert!(matches!(
        denied.find_source::<AuthorityError>(),
        Some(AuthorityError::Persistence(message)) if message.to_string() == "Settled operation cannot be rewritten"
    ));
    assert!(matches!(
        operation_for_recovery(
            &Mutex::default(),
            &fixture.controller.authority,
            &fixture.project,
            stale.clone()
        )
        .unwrap(),
        OperationRecovery::Settled
    ));
    let persisted = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repo| {
            Ok(repo
                .orchestration_read()
                .orchestration_operation(&stale.id)?
                .unwrap())
        })
        .unwrap();
    assert_eq!(persisted.state, OperationState::Succeeded);
    assert_eq!(persisted.result, Some(worker_receipt));
}

#[test]
fn unsettled_operation_returns_to_driver_after_worker_exit() {
    let (fixture, _, _) = fixture();
    let stale = record_start(&fixture, "start");
    let unknown = serde_json::json!({"ownerResult": "unconfirmed"});
    settle_receipt(
        &fixture,
        &stale.id,
        OperationState::Unknown,
        unknown.clone(),
    )
    .unwrap();

    let OperationRecovery::Unsettled(current) = operation_for_recovery(
        &Mutex::default(),
        &fixture.controller.authority,
        &fixture.project,
        stale.clone(),
    )
    .unwrap() else {
        panic!("unsettled operation should be available for recovery");
    };
    assert_eq!(current.id, stale.id);
    assert_eq!(current.state, OperationState::Unknown);
    assert_eq!(current.result, Some(unknown));
    let failure = serde_json::json!({"status": "failed", "sourceCommandId": current.id});
    settle_receipt(
        &fixture,
        &current.id,
        OperationState::Failed,
        failure.clone(),
    )
    .unwrap();

    let snapshot = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |repo| {
            Ok(repo
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?)
        })
        .unwrap();
    assert_eq!(snapshot.operations.len(), 1);
    assert_eq!(snapshot.operations[0].id, stale.id);
    assert_eq!(snapshot.operations[0].state, OperationState::Failed);
    assert_eq!(snapshot.operations[0].result, Some(failure));
    assert_eq!(snapshot.subscriptions[0].active_operation_id, None);
}
