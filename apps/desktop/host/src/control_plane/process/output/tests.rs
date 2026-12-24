#![cfg(test)]
#![cfg(unix)]
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub(super) fn isolated(name: &str) -> bool {
    if std::env::var_os("SDABLE_ISOLATED_OUTPUT_RECEPTION_TEST").is_some() {
        return false;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--test-threads=1", "--nocapture"])
        .env("SDABLE_ISOLATED_OUTPUT_RECEPTION_TEST", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "This isolated synchronous test root awaits the observer and both process outcomes, then checks real reap and lease release."
)]
fn git_cancellation_has_its_own_identity_and_keeps_acceptance_semantics() {
    if isolated("git_cancellation_has_its_own_identity_and_keeps_acceptance_semantics") {
        return;
    }
    struct Lease(Arc<AtomicBool>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    for git in [true, false] {
        let (registered_pid, registration) = std::sync::mpsc::channel();
        let held = Arc::new(AtomicBool::new(true));
        let lease = Lease(Arc::clone(&held));
        let stop = Arc::new(AtomicBool::new(false));
        let cancellation = Arc::clone(&stop);
        let register: Box<dyn FnOnce(u32) -> Result<(), ErrorInput> + Send> =
            Box::new(move |pid| {
                let _ = registered_pid.send(pid);
                Ok(())
            });
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "while :; do sleep 0.05; done"]);
        let observer = tauri::async_runtime::spawn(async move {
            if git {
                super::super::output_for_git(
                    command,
                    None,
                    Instant::now(),
                    Duration::from_secs(5),
                    cancellation,
                    lease,
                    register,
                )
                .await
            } else {
                super::super::output_for_acceptance(
                    command,
                    None,
                    Instant::now(),
                    Duration::from_secs(5),
                    cancellation,
                    lease,
                    register,
                )
                .await
            }
        });
        let pid = registration.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(held.load(Ordering::Acquire));
        stop.store(true, Ordering::Release);
        let error = tauri::async_runtime::block_on(observer)
            .unwrap()
            .unwrap_err();
        let failure = ErrorScope::named("processTaskFailed").capture(error);
        let (scope, label) = if git {
            ("gitOperationCancelled", "Git operation")
        } else {
            ("acceptExecutionStopped", "acceptance subprocess")
        };
        assert_eq!(failure.code, ErrorScope::named(scope).descriptor().code);
        assert_eq!(
            failure.technical_detail,
            format!("{label} stopped by Human")
        );
        assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0);
        assert!(!held.load(Ordering::Acquire));
        assert_eq!(ownership::active_process_count(), 0);
    }
    let error = tauri::async_runtime::block_on(super::super::output_for_git(
        Command::new("/missing/sdable-git-output-fixture"),
        None,
        Instant::now(),
        Duration::from_secs(3),
        Arc::new(AtomicBool::new(false)),
        (),
        Box::new(|_| Ok(())),
    ))
    .unwrap_err();
    assert_eq!(
        error.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    assert_ne!(
        ErrorScope::named("processTaskFailed").capture(error).code,
        ErrorScope::named("gitOperationCancelled").descriptor().code
    );
}

#[test]
fn registration_unwind_keeps_child_and_admission_until_real_reap() {
    if isolated("registration_unwind_keeps_child_and_admission_until_real_reap") {
        return;
    }
    let pid = Arc::new(AtomicU32::new(0));
    let registered_pid = Arc::clone(&pid);
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "while :; do sleep 0.05; done"]);
    let error = tauri::async_runtime::block_on(run_output_with_timeout(
        command,
        None,
        Duration::from_secs(3),
        "register unwind fixture",
        Some(Box::new(move |value| {
            registered_pid.store(value, Ordering::Release);
            panic!("output registration unwind fixture");
        })),
        false,
    ))
    .unwrap_err();
    let failure = ErrorScope::named("processTaskFailed").capture(error);
    assert_eq!(
        failure.code,
        ErrorScope::named("hostTaskPanicked").descriptor().code
    );
    assert!(pid.load(Ordering::Acquire) > 0);
    assert_ne!(
        unsafe { libc::kill(pid.load(Ordering::Acquire) as i32, 0) },
        0
    );
    assert_eq!(ownership::active_process_count(), 0);
    let mut next = Command::new("/bin/sh");
    next.args(["-c", "printf next"]);
    let output = tauri::async_runtime::block_on(run_output_with_timeout(
        next,
        None,
        Duration::from_secs(3),
        "next admission",
        None,
        false,
    ))
    .unwrap();
    assert_eq!(output.stdout, b"next");
}

#[test]
fn output_observer_drop_keeps_received_failure_and_real_cleanup() {
    if isolated("output_observer_drop_keeps_received_failure_and_real_cleanup") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("started");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "echo $$ > \"$1\"; while :; do sleep 0.05; done",
            "output-observer",
        ])
        .arg(&marker);
    struct Lease(Arc<AtomicBool>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let held = Arc::new(AtomicBool::new(true));
    let lease = Lease(Arc::clone(&held));
    let waiter = tauri::async_runtime::spawn(async move {
        run_output_leased(
            command,
            None,
            Duration::from_secs(2),
            "dropped output observer",
            None,
            false,
            Some(Box::new(lease)),
        )
        .await
    });
    let started = std::time::Instant::now();
    let pid: i32 = loop {
        if let Ok(pid) = std::fs::read_to_string(&marker) {
            break pid.trim().parse().unwrap();
        }
        assert!(started.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(5));
    };
    waiter.abort();
    let _ = tauri::async_runtime::block_on(waiter);
    assert!(held.load(Ordering::Acquire));
    tauri::async_runtime::block_on(tasks::finish(Duration::from_secs(5))).unwrap();
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0);
    assert!(!held.load(Ordering::Acquire));
    assert_eq!(ownership::active_process_count(), 0);
}

#[test]
fn execution_timeout_keeps_source_identity_through_process_settlement_and_response() {
    if isolated("execution_timeout_keeps_source_identity_through_process_settlement_and_response") {
        return;
    }
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 1"]);
    let error = tauri::async_runtime::block_on(run_output_with_timeout(
        command,
        None,
        Duration::from_millis(60),
        "modelCatalog",
        None,
        false,
    ))
    .unwrap_err();
    let source = ErrorScope::named("refresh_agent_models").capture(error);
    assert_eq!(
        source.code,
        sdable_core::error::ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert_eq!(source.context["timeoutMs"], 60);
    assert!(source.context["elapsedMs"].as_u64().unwrap() >= 60);
    assert_eq!(ownership::active_process_count(), 0);
    let error_id = source.error_id().map(str::to_owned);
    let received = ErrorScope::named("get_agent_catalog").capture(source.clone());
    assert_eq!(received.error_id(), error_id.as_deref());
    let response = crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        crate::response::transport_error(ErrorScope::named("get_agent_catalog"), received),
    );
    let encoded = serde_json::to_value(response).unwrap();
    assert_eq!(encoded["code"], 90808);
    assert_eq!(encoded["data"]["errorId"], serde_json::json!(error_id));
}

#[test]
fn model_discovery_stdout_reception_uses_the_same_execution_deadline() {
    if isolated("model_discovery_stdout_reception_uses_the_same_execution_deadline") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("child");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "sleep 0.35 & echo $! > \"$1\"; printf catalog",
            "model-output",
        ])
        .arg(&marker);
    let started = Instant::now();
    let error = tauri::async_runtime::block_on(run_output_with_deadline(
        command,
        started,
        Duration::from_millis(80),
        "modelCatalog",
    ))
    .unwrap_err();
    let error = ErrorScope::named("refresh_agent_models").capture(error);
    assert_eq!(
        error.code,
        ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert_eq!(error.context["stage"], "modelCatalog stdout");
    assert_eq!(error.context["timeoutMs"], 80);
    assert!(error.context["elapsedMs"].as_u64().unwrap() >= 80);
    assert!(error.context["elapsedMs"].as_u64().unwrap() < 300);
    assert_eq!(ownership::active_process_count(), 0);
}

struct WriterToken {
    authority: Arc<std::sync::Mutex<sdable_core::authority::AuthorityStore>>,
    lease: sdable_core::authority::WriterLease,
}
impl Drop for WriterToken {
    fn drop(&mut self) {
        self.authority
            .lock()
            .unwrap()
            .release_writer_lease(&self.lease)
            .unwrap();
    }
}
#[test]
fn acceptance_stop_keeps_real_writer_lease_until_process_reap_then_allows_recovery_and_other_change()
 {
    if isolated(
        "acceptance_stop_keeps_real_writer_lease_until_process_reap_then_allows_recovery_and_other_change",
    ) {
        return;
    }
    use sdable_core::authority::AuthorityStore;
    let authority = Arc::new(std::sync::Mutex::new(AuthorityStore::default()));
    let project = sdable_core::ProjectId::from("acceptance".to_string());
    let lease = authority
        .lock()
        .unwrap()
        .acquire_writer_lease(&project, "Change A")
        .unwrap();
    let token = WriterToken {
        authority: Arc::clone(&authority),
        lease,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = Arc::clone(&stop);
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("running");
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "echo $$ > \"$1\"; sleep 10", "acceptance-stop"])
        .arg(&marker);
    let observer = tauri::async_runtime::spawn(run_controlled(
        command,
        None,
        Instant::now(),
        Duration::from_secs(5),
        cancel,
        token,
        None,
    ));
    let deadline = Instant::now() + Duration::from_secs(2);
    while !marker.exists() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid: i32 = std::fs::read_to_string(&marker)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(unsafe { libc::kill(pid, 0) }, 0);
    assert!(
        authority
            .lock()
            .unwrap()
            .acquire_writer_lease(&project, "Change B")
            .is_err()
    );
    stop.store(true, Ordering::Release);
    let error = tauri::async_runtime::block_on(observer)
        .unwrap()
        .unwrap_err();
    assert_eq!(
        ErrorScope::named("acceptFailed").capture(error).code,
        ErrorScope::named("acceptExecutionStopped")
            .descriptor()
            .code
    );
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0);
    let next = authority
        .lock()
        .unwrap()
        .acquire_writer_lease(&project, "Change B")
        .unwrap();
    authority
        .lock()
        .unwrap()
        .release_writer_lease(&next)
        .unwrap();
    let recovered = authority
        .lock()
        .unwrap()
        .acquire_writer_lease(&project, "Change A recovery")
        .unwrap();
    authority
        .lock()
        .unwrap()
        .release_writer_lease(&recovered)
        .unwrap();
}
#[test]
fn acceptance_total_deadline_and_ordinary_failure_release_actual_writer() {
    if isolated("acceptance_total_deadline_and_ordinary_failure_release_actual_writer") {
        return;
    }
    use sdable_core::authority::AuthorityStore;
    for script in ["exit 7", "sleep 10"] {
        let authority = Arc::new(std::sync::Mutex::new(AuthorityStore::default()));
        let project = sdable_core::ProjectId::from("acceptance".to_string());
        let lease = authority
            .lock()
            .unwrap()
            .acquire_writer_lease(&project, "Change A")
            .unwrap();
        let token = WriterToken {
            authority: Arc::clone(&authority),
            lease,
        };
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        let started = Instant::now() - Duration::from_millis(100);
        let result = tauri::async_runtime::block_on(run_controlled(
            command,
            None,
            started,
            Duration::from_millis(200),
            Arc::new(AtomicBool::new(false)),
            token,
            None,
        ));
        if script == "exit 7" {
            assert_eq!(result.unwrap().status.code(), Some(7));
        } else {
            let error = ErrorScope::named("acceptFailed").capture(result.unwrap_err());
            assert_eq!(
                error.code,
                ErrorScope::named("processExecutionTimedOut")
                    .descriptor()
                    .code
            );
            assert!(started.elapsed() < Duration::from_secs(2));
        }
        authority
            .lock()
            .unwrap()
            .acquire_writer_lease(&project, "Change B")
            .unwrap();
    }
}

#[test]
fn acceptance_normal_completion_stops_background_hook_writer() {
    if isolated("acceptance_normal_completion_stops_background_hook_writer") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("late-write");
    let pid_file = directory.path().join("descendant-pid");
    let mut command = Command::new("/bin/sh");
    command.args([
        "-c",
        "(exec </dev/null >/dev/null 2>&1; sleep 0.3; printf escaped > \"$1\") & printf \"%s\" \"$!\" > \"$2\"; printf material; exit 7",
        "hook-fixture",
    ]).arg(&marker).arg(&pid_file);
    let output = tauri::async_runtime::block_on(run_controlled(
        command,
        None,
        Instant::now(),
        Duration::from_secs(3),
        Arc::new(AtomicBool::new(false)),
        (),
        None,
    ))
    .unwrap();
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(output.stdout, b"material");
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().parse().unwrap();
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        !marker.exists(),
        "background hook wrote after owner completed"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated fixture awaits the observed process and its owned lease."
)]
fn observed_output_failure_stops_original_process_and_releases_lease() {
    if isolated("observed_output_failure_stops_original_process_and_releases_lease") {
        return;
    }
    struct Observer;
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
            if !bytes.is_empty() {
                return Err(ErrorInput::message("sample rejected"));
            }
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    struct Lease(Arc<AtomicBool>, std::sync::mpsc::Sender<()>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
            let _ = self.1.send(());
        }
    }
    let held = Arc::new(AtomicBool::new(true));
    let (release, released) = std::sync::mpsc::channel();
    let pid = Arc::new(AtomicU32::new(0));
    let registered = pid.clone();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "printf sample; while :; do sleep 1; done"]);
    let result = tauri::async_runtime::block_on(super::run_observed(
        command,
        None,
        Instant::now(),
        Duration::from_secs(5),
        Arc::new(AtomicBool::new(false)),
        Lease(held.clone(), release),
        Some(Box::new(move |value| {
            registered.store(value, Ordering::Release);
            Ok(())
        })),
        Arc::new(Observer),
        "observed material command",
        false,
        true,
    ));
    let error = result.unwrap_err();
    assert!(error.as_error().to_string().contains("sample rejected"));
    assert!(pid.load(Ordering::Acquire) > 0);
    assert_ne!(
        unsafe { libc::kill(pid.load(Ordering::Acquire) as i32, 0) },
        0
    );
    let _ = released.recv_timeout(Duration::from_secs(5));
    assert!(
        !held.load(Ordering::Acquire),
        "owned readers did not settle"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated fixture awaits the actual observed process result."
)]
fn observed_output_delivers_running_child_stdout_without_accumulation() {
    if isolated("observed_output_delivers_running_child_stdout_without_accumulation") {
        return;
    }
    struct Observer(std::sync::Mutex<Vec<u8>>);
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    let observer = Arc::new(Observer(std::sync::Mutex::new(Vec::new())));
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "printf sample; sleep 0.05"]);
    let result = tauri::async_runtime::block_on(super::run_observed(
        command,
        None,
        Instant::now(),
        Duration::from_secs(5),
        Arc::new(AtomicBool::new(false)),
        (),
        Some(Box::new(|_| Ok(()))),
        observer.clone(),
        "observed material command",
        false,
        true,
    ))
    .unwrap();
    assert!(result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(&*observer.0.lock().unwrap(), b"sample");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated fixture awaits the controlled process stop."
)]
fn observed_control_check_stops_running_process() {
    if isolated("observed_control_check_stops_running_process") {
        return;
    }
    struct Observer(AtomicBool);
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
            self.0.store(true, Ordering::Release);
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            if self.0.load(Ordering::Acquire) {
                Err(ErrorInput::message("control deadline"))
            } else {
                Ok(())
            }
        }
    }
    let pid = Arc::new(AtomicU32::new(0));
    let registered = pid.clone();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "printf sample; while :; do sleep 1; done"]);
    let result = tauri::async_runtime::block_on(super::run_observed(
        command,
        None,
        Instant::now(),
        Duration::from_secs(5),
        Arc::new(AtomicBool::new(false)),
        (),
        Some(Box::new(move |value| {
            registered.store(value, Ordering::Release);
            Ok(())
        })),
        Arc::new(Observer(AtomicBool::new(false))),
        "observed material command",
        false,
        true,
    ));
    assert!(
        result
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("control deadline")
    );
    assert!(pid.load(Ordering::Acquire) > 0);
    assert_ne!(
        unsafe { libc::kill(pid.load(Ordering::Acquire) as i32, 0) },
        0
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated fixture awaits and joins the exact retained process owner."
)]
fn observed_stop_with_unconfirmed_exit_retains_lease_until_actual_settlement() {
    if isolated("observed_stop_with_unconfirmed_exit_retains_lease_until_actual_settlement") {
        return;
    }
    struct Observer;
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
            Err(ErrorInput::message("injected observation failure"))
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    struct Lease(Arc<AtomicBool>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("started");
    let trigger = directory.path().join("trigger");
    let release = directory.path().join("release");
    struct ReleaseOnDrop(std::path::PathBuf, std::path::PathBuf);
    impl Drop for ReleaseOnDrop {
        fn drop(&mut self) {
            let _ = std::fs::write(&self.0, "trigger");
            let _ = std::fs::write(&self.1, "release");
        }
    }
    let _release_guard = ReleaseOnDrop(trigger.clone(), release.clone());
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "echo ready > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done; printf sample; while [ ! -f \"$3\" ]; do sleep 0.05; done", "bounded-owner"]).arg(&marker).arg(&trigger).arg(&release);
    let held = Arc::new(AtomicBool::new(true));
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = {
        let held = held.clone();
        std::thread::spawn(move || {
            let result = tauri::async_runtime::block_on(super::run_observed(
                command,
                None,
                Instant::now(),
                Duration::from_secs(8),
                Arc::new(AtomicBool::new(false)),
                Lease(held),
                Some(Box::new(|_| Ok(()))),
                Arc::new(Observer),
                "observed material command",
                false,
                true,
            ));
            sender.send(result).unwrap();
        })
    };
    let limit = Instant::now() + Duration::from_secs(3);
    while !marker.exists() {
        assert!(Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(10));
    }
    super::super::begin_exit().unwrap();
    std::fs::write(&trigger, "trigger").unwrap();
    let result = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(result.is_err());
    assert!(held.load(Ordering::Acquire));
    std::fs::write(&release, "release").unwrap();
    assert!(tauri::async_runtime::block_on(super::super::wait_for_idle(
        Duration::from_secs(5)
    )));
    assert!(!held.load(Ordering::Acquire));
    worker.join().unwrap();
    super::super::resume_admission();
}

#[cfg(target_os = "macos")]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated test drives a real command timeout and waits for settlement"
)]
fn credential_timeout_excludes_captured_output() {
    if isolated("credential_timeout_excludes_captured_output") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let proof = dir.path().join("written");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            r#"printf synthetic-stdout; printf synthetic-stderr >&2; : > "$1"; exec /bin/sleep 20"#,
            "fixture",
        ])
        .arg(&proof);
    let error =
        tauri::async_runtime::block_on(credential_output(command, None, Duration::from_secs(2)))
            .unwrap_err();
    assert!(proof.exists());
    let message = format!("{error:?}");
    assert!(!message.contains("synthetic-stdout") && !message.contains("synthetic-stderr"));
}
