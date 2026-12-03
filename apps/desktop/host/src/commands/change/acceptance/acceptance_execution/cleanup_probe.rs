use super::*;
use tauri::Listener;
use std::{path::Path, process::Command, sync::mpsc, thread};

struct Observer;
impl sdable_core::command_execution::CommandObserver for Observer {
    fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn check(&self) -> Result<(), ErrorInput> {
        Ok(())
    }
}

struct Permit {
    held: Arc<AtomicBool>,
    authority: Arc<Mutex<sdable_core::authority::AuthorityStore>>,
    lease: WriterLease,
}
impl Drop for Permit {
    fn drop(&mut self) {
        self.authority
            .lock()
            .unwrap()
            .release_writer_lease(&self.lease)
            .unwrap();
        self.held.store(false, Ordering::Release);
    }
}
struct Release(std::path::PathBuf);
impl Drop for Release {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.0, "release");
        control_plane::process::resume_admission();
    }
}

fn owner(app: &tauri::AppHandle, project: &ProjectId) -> Arc<Execution> {
    let identity = ExecutionIdentity {
        execution_id: "cleanup-probe".into(),
        project_id: project.clone(),
        change_id: sdable_core::authority::ChangeId::from("cleanup-probe".to_string()),
        command_id: "cleanup-probe".into(),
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
    app.state::<RegistryState>()
        .accept_executions
        .register(
            (project.as_str().to_owned(), "cleanup-probe".into()),
            Arc::clone(&owner),
            initial_state,
        )
        .unwrap();
    owner
}

pub(crate) fn run(app: &tauri::AppHandle, root: &Path, project_id: &ProjectId) {
    let owner = owner(app, project_id);
    let state = app.state::<RegistryState>();
    let project_lease = state
        .change
        .authority
        .write_owned(project_id, |authority| {
            let mut next = authority.begin_project(project_id, &[], &[]).unwrap();
            let lease = next
                .acquire_writer_lease(project_id, "accept-probe")
                .unwrap();
            next.commit().unwrap();
            Ok(lease)
        })
        .unwrap();
    let executor = AcceptCommandExecutor {
        owner: Arc::clone(&owner),
    };
    let mut success = Command::new("/bin/sh");
    success.args(["-c", "printf cleanup-stdout"]);
    let output = executor
        .output_cleanup(
            success,
            None,
            Duration::from_secs(3),
            Box::new(()),
            Arc::new(Observer),
        )
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"cleanup-stdout");
    let mut ordinary = Command::new("/bin/sh");
    ordinary.args(["-c", "exit 7"]);
    assert_eq!(
        executor
            .output(ordinary, None, Duration::from_secs(3), Box::new(()))
            .unwrap()
            .status
            .code(),
        Some(7)
    );
    let missing = Command::new(root.join("nonexistent-command"));
    assert!(
        executor
            .output(missing, None, Duration::from_secs(3), Box::new(()))
            .is_err()
    );

    let marker = root.join("cleanup-probe-started");
    let release = root.join("cleanup-probe-release");
    let _release = Release(release.clone());
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done",
            "cleanup-probe",
        ])
        .arg(&marker)
        .arg(&release);
    let held = Arc::new(AtomicBool::new(true));
    let authority = Arc::new(Mutex::new(sdable_core::authority::AuthorityStore::default()));
    let project = ProjectId::from("cleanup-conflict-probe".to_string());
    let lease = authority
        .lock()
        .unwrap()
        .acquire_writer_lease(&project, "cleanup")
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    let thread_held = Arc::clone(&held);
    let thread_authority = Arc::clone(&authority);
    let adopted_lease = project_lease.clone();
    let started = Instant::now();
    let worker = thread::spawn(move || {
        CURRENT.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&executor.owner)));
        let _scope = Scope;
        adopt(&adopted_lease);
        let result = executor.output_cleanup(
            command,
            None,
            Duration::from_secs(2),
            Box::new(Permit {
                held: thread_held,
                authority: thread_authority,
                lease,
            }),
            Arc::new(Observer),
        );
        let state = executor.owner.app.state::<RegistryState>();
        release_after_failure(&state, &adopted_lease).unwrap();
        sender.send(result).unwrap();
    });
    let limit = Instant::now() + Duration::from_secs(2);
    while !marker.exists() {
        assert!(Instant::now() < limit);
        thread::sleep(Duration::from_millis(10));
    }
    control_plane::process::begin_exit().unwrap();
    let error = receiver
        .recv_timeout(Duration::from_secs(16))
        .unwrap()
        .unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(16));
    let error = ErrorScope::named("acceptFailed").capture(error);
    let primary = owner.primary.lock().unwrap().clone().unwrap();
    assert_eq!(error.error_id(), primary.error_id());
    assert_eq!(
        error.code,
        ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert!(
        !error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let stop_failure = owner.current_state().unwrap().stop_failure.clone().unwrap();
    let stop_error = crate::response::error_from_response(&stop_failure).unwrap();
    assert_eq!(stop_error.error_id(), error.error_id());
    let unconfirmed =
        serde_json::json!(ErrorScope::named("acceptStopUnconfirmed").descriptor().code);
    assert!(
        error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["code"] == unconfirmed)
    );
    assert_eq!(
        owner.current_state().unwrap().step,
        Some(AcceptStep::CleanupWorktree)
    );
    assert_eq!(owner.processes.load(Ordering::Acquire), 1);
    assert!(
        state
            .change
            .authority
            .read_owned(project_id, |authority| {
                authority.lease_is_current(&project_lease)
            })
            .unwrap()
    );
    state
        .change
        .authority
        .write_owned(project_id, |authority| {
            let mut next = authority.begin_project(project_id, &[], &[]).unwrap();
            assert!(
                next.acquire_writer_lease(project_id, "conflicting-writer")
                    .is_err()
            );
            Ok(())
        })
        .unwrap();
    assert!(held.load(Ordering::Acquire));
    assert!(
        authority
            .lock()
            .unwrap()
            .acquire_writer_lease(&project, "conflict")
            .is_err()
    );
    assert!(!owner.finished.load(Ordering::Acquire));
    assert!(
        app.state::<RegistryState>()
            .accept_executions
            .get(&(project_id.as_str().to_owned(), "cleanup-probe".into()))
            .unwrap()
            .is_some()
    );
    let _ = settle_result::<()>(&owner, Err(error.into()));
    assert!(held.load(Ordering::Acquire));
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
    assert!(!held.load(Ordering::Acquire));
    assert!(
        !state
            .change
            .authority
            .read_owned(project_id, |authority| {
                authority.lease_is_current(&project_lease)
            })
            .unwrap()
    );
    {
        let lease = state
            .change
            .authority
            .write_owned(project_id, |authority| {
                let mut next = authority.begin_project(project_id, &[], &[]).unwrap();
                let lease = next
                    .acquire_writer_lease(project_id, "recovery-writer")
                    .unwrap();
                next.commit().unwrap();
                Ok(lease)
            })
            .unwrap();
        release_after_failure(&state, &lease).unwrap();
    }
    let next = authority
        .lock()
        .unwrap()
        .acquire_writer_lease(&project, "recovery")
        .unwrap();
    authority
        .lock()
        .unwrap()
        .release_writer_lease(&next)
        .unwrap();
    assert_eq!(owner.processes.load(Ordering::Acquire), 0);
    assert!(
        app.state::<RegistryState>()
            .accept_executions
            .get(&(project_id.as_str().to_owned(), "cleanup-probe".into()))
            .unwrap()
            .is_none()
    );
    worker.join().unwrap();
    control_plane::process::resume_admission();
    println!(
        "accept-cleanup: elapsed_ms={} timeout retains original error, owner and conflicting writer lease until real exit; success and ordinary exit verified",
        started.elapsed().as_millis()
    );
}
