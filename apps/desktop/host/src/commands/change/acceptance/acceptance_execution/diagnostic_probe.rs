use super::*;
use tauri::Listener;
use sdable_core::{
    Project,
    acceptance::{AcceptProgress, AcceptStepState},
    authority::CommandId,
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::mpsc,
    thread,
};

struct Worker {
    inner: Arc<dyn CommandExecutor>,
    deadline: Instant,
    marker: PathBuf,
    release: PathBuf,
    child_timeout_first: bool,
}
impl CommandExecutor for Worker {
    fn deadline(&self) -> Option<Instant> {
        Some(self.deadline)
    }
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.inner.output(command, input, timeout, lease)
    }
    fn output_cleanup(
        &self,
        _command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done",
                "git-qualification",
            ])
            .arg(&self.marker)
            .arg(&self.release);
        let timeout = if self.child_timeout_first {
            timeout.min(Duration::from_secs(1))
        } else {
            timeout
        };
        self.inner
            .output_cleanup(command, input, timeout, lease, observer)
    }
    fn output_observed(
        &self,
        _: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done",
                "accept-diagnostic",
            ])
            .arg(&self.marker)
            .arg(&self.release);
        self.inner
            .output_observed(command, input, timeout, lease, observer)
    }
}
struct Release(PathBuf);
impl Drop for Release {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.0, "release");
        control_plane::process::resume_admission();
    }
}

pub(crate) fn run(app: &tauri::AppHandle, root: &Path, project: &Project) {
    run_case(app, root, project, false);
    run_case(app, root, project, true);
}

fn run_case(app: &tauri::AppHandle, root: &Path, project: &Project, child_timeout_first: bool) {
    let state = app.state::<RegistryState>();
    let tag = if child_timeout_first {
        "child-first"
    } else {
        "caller-first"
    };
    let create = CommandId::from(format!("diagnostic-create-{tag}"));
    let change = state
        .change
        .authority
        .write_owned(&project.id, |authority| {
            authority
                .create_change(
                    &project.id,
                    create,
                    sdable_core::authority::CreateChangeInput {
                        title: "Diagnostic".into(),
                        description: "Fixture".into(),
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let lease = state
        .change
        .authority
        .write_owned(&project.id, |authority| {
            let mut next = authority
                .begin_change(
                    &project.id,
                    &change.id,
                    &[CommandId::from(format!("diagnostic:cleanup:{tag}"))],
                    &[],
                )
                .unwrap();
            let lease = next
                .acquire_writer_lease(&project.id, "diagnostic-probe")
                .unwrap();
            let mut progress = AcceptProgress::new(
                project.id.clone(),
                change.id.clone(),
                change.revision,
                "diagnostic".into(),
            );
            progress.presented_basis = Some(sdable_core::acceptance::AcceptPresentedBasis {
                execution_source: None,
                final_commit_message: Some("fixture commit".into()),
                candidate_id: sdable_core::candidate::CandidateId::from(
                    "candidate:fixture".to_string(),
                ),
                candidate_basis: "fixture".into(),
                review_basis: sdable_core::candidate::CandidateReviewBasis {
                    ready_request_id: "fixture".into(),
                    review_session_id: sdable_core::session::SessionId::from(
                        "session:fixture".to_string(),
                    ),
                    policy_digest: "fixture".into(),
                    semantic_input_digest: "fixture".into(),
                    result: sdable_core::evidence::review::ReviewResult {
                        codebase: sdable_core::evidence::review::CodebaseVerdict {
                            summary: Some("Fixture".into()),
                            approved: true,
                            reason: "Fixture only".into(),
                        },
                        verdicts: vec![],
                    },
                },
                limitations: vec![],
                integration: None,
            });
            progress
                .step_mut(AcceptStep::StopChangeSessions)
                .unwrap()
                .state = AcceptStepState::Completed;
            let receipt = next
                .prepare_change_effect(
                    CommandId::from(format!("diagnostic:cleanup:{tag}")),
                    &lease,
                    &change.id,
                    "cleanup fixture".into(),
                )
                .unwrap();
            progress
                .step_mut(AcceptStep::CleanupWorktree)
                .unwrap()
                .receipt_id = Some(receipt.id);
            next.set_accept_progress(progress).unwrap();
            next.commit().unwrap();
            Ok(lease)
        })
        .unwrap();
    let commit = state
        .git
        .execute_sync(|git| {
            git.resolve_ref(&project.source_path, "HEAD")
                .map_err(ErrorInput::source)
        })
        .unwrap();
    let workspace_id = format!("diagnostic-{tag}");
    state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &project.source_path,
                &workspace_id,
                &commit,
                Some("HEAD"),
            )
            .map_err(ErrorInput::source)
        })
        .unwrap();
    let git = state
        .git
        .execute_sync(|git| Ok::<_, ErrorInput>(git.clone()))
        .unwrap();
    let identity = ExecutionIdentity {
        execution_id: "diagnostic-probe".into(),
        project_id: project.id.clone(),
        change_id: change.id.clone(),
        command_id: "diagnostic".into(),
    };
    let initial_state = AcceptExecution {
        execution_id: identity.execution_id.clone(),
        stop_failure: None,
        project_id: identity.project_id.clone(),
        change_id: identity.change_id.clone(),
        command_id: identity.command_id.clone(),
        step: Some(AcceptStep::CleanupWorktree),
        stopping: false,
    };
    let owner = Arc::new(Execution {
        continuation: None,
        runtime_root: std::path::PathBuf::new(),
        app: app.clone(),
        identity,
        cleanup: Mutex::new(None),
        cleanup_failure: Mutex::new(None),
        process: Mutex::new(None),
        primary: Mutex::new(None),
        lease: Mutex::new(None),
        control: ExecutionControl::new(Instant::now(), EXECUTION_BUDGET),
        completion: Mutex::new(()),
        finished: AtomicBool::new(false),
        worker_done: AtomicBool::new(false),
        processes: AtomicUsize::new(0),
    });
    state
        .accept_executions
        .register(
            (project.id.as_str().into(), change.id.as_str().into()),
            Arc::clone(&owner),
            initial_state,
        )
        .unwrap();
    let marker = root.join(format!("diagnostic-started-{tag}"));
    let release = root.join(format!("diagnostic-release-{tag}"));
    let _guard = Release(release.clone());
    let slot = Arc::new(Mutex::new(None));
    let executor = Arc::new(Worker {
        inner: executor(Arc::clone(&owner)),
        deadline: Instant::now() + Duration::from_secs(3),
        marker: marker.clone(),
        release: release.clone(),
        child_timeout_first,
    });
    let git = git
        .with_executor(executor)
        .with_cleanup_progress(slot.clone(), None);
    let source = project.source_path.clone();
    let id = change.id.clone();
    let worker_lease = lease.clone();
    let worker_owner = Arc::clone(&owner);
    let worker_app = app.clone();
    let (send, receive) = mpsc::channel();
    let thread = thread::spawn(move || {
        CURRENT.with(|current| *current.borrow_mut() = Some(Arc::clone(&worker_owner)));
        let _scope = Scope;
        adopt(&worker_lease);
        let state = worker_app.state::<RegistryState>();
        let result = super::super::acceptance_effects::execute_accept_step(
            &state,
            &worker_lease,
            &id,
            AcceptStep::CleanupWorktree,
            || {
                git.remove_temporary_workspace(&source, &workspace_id, &commit)
                    .map(|_| "removed".to_owned())
                    .map_err(ErrorInput::source)
            },
        );
        release_after_failure(&state, &worker_lease).unwrap();
        send.send(result).unwrap();
    });
    let limit = Instant::now() + Duration::from_secs(2);
    while !marker.exists() {
        assert!(Instant::now() < limit);
        thread::sleep(Duration::from_millis(10));
    }
    control_plane::process::begin_exit().unwrap();
    let failure = receive
        .recv_timeout(Duration::from_secs(20))
        .unwrap()
        .unwrap_err()
        .0;
    let snapshot = slot
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .snapshot()
        .unwrap()
        .failure
        .unwrap();
    let progress = state
        .change
        .authority
        .read_owned(&project.id, |authority| {
            authority.accept_progress(&change.id)
        })
        .unwrap()
        .unwrap();
    let persisted = progress
        .step(AcceptStep::CleanupWorktree)
        .unwrap()
        .diagnostic
        .as_ref()
        .unwrap();
    let stop = owner.current_state().unwrap().stop_failure.clone().unwrap();
    let diagnostic = failure.diagnostic_data();
    assert_eq!(failure.error_id(), snapshot.error_id());
    assert_eq!(persisted["data"]["errorId"], diagnostic["errorId"]);
    assert_eq!(stop["data"]["errorId"], diagnostic["errorId"]);
    assert_eq!(stop["data"]["handlingErrors"], diagnostic["handlingErrors"]);
    assert_eq!(
        snapshot.diagnostic_data()["handlingErrors"],
        diagnostic["handlingErrors"]
    );
    assert_eq!(
        persisted["data"]["handlingErrors"],
        diagnostic["handlingErrors"]
    );
    let handling = diagnostic["handlingErrors"].as_array().unwrap();
    let ids = handling
        .iter()
        .map(|item| item["data"]["errorId"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), handling.len());
    assert!(handling.iter().any(|item| item["code"]
        == serde_json::json!(ErrorScope::named("acceptStopUnconfirmed").descriptor().code)));
    assert!(
        state
            .change
            .authority
            .read_owned(&project.id, |authority| {
                authority.lease_is_current(&lease)
            })
            .unwrap()
    );
    if child_timeout_first {
        assert_eq!(
            failure.code,
            ErrorScope::named("processExecutionTimedOut")
                .descriptor()
                .code
        );
        assert!(diagnostic["context"].get("cleanupReason").is_none());
    } else {
        assert_eq!(diagnostic["context"]["cleanupReason"], "callerDeadline");
        assert_eq!(diagnostic["context"]["cleanupStage"], "Qualification");
    }
    let _ = settle_result::<()>(&owner, Err(failure.into()));
    let changed = Arc::new((Mutex::new(()), std::sync::Condvar::new()));
    let listener = app.listen("sdable-projection-invalidated", {
        let changed = Arc::clone(&changed);
        move |_| {
            let _guard = changed.0.lock().unwrap();
            changed.1.notify_all();
        }
    });
    std::fs::write(&release, "release").unwrap();
    assert!(tauri::async_runtime::block_on(
        control_plane::process::wait_for_idle(Duration::from_secs(5))
    ));
    let (guard, wait) = changed.1.wait_timeout_while(
        changed.0.lock().unwrap(),
        Duration::from_secs(5),
        |_| !owner.finished.load(Ordering::Acquire),
    ).unwrap();
    drop(guard);
    app.unlisten(listener);
    assert!(!wait.timed_out());
    assert!(
        !state
            .change
            .authority
            .read_owned(&project.id, |authority| {
                authority.lease_is_current(&lease)
            })
            .unwrap()
    );
    let history = state
        .change
        .authority
        .read_owned(&project.id, |authority| {
            authority.accept_progress(&change.id)
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        history
            .step(AcceptStep::CleanupWorktree)
            .unwrap()
            .diagnostic
            .as_ref(),
        Some(persisted)
    );
    thread.join().unwrap();
    control_plane::process::resume_admission();
    println!(
        "accept-diagnostic: actual Git failure and persisted Accept step retain identical error and handling diagnostics"
    );
}
