#![cfg(test)]
#![cfg(unix)]
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn isolated(name: &str) -> bool {
    if std::env::var("SDABLE_COMMAND_EXECUTOR_TEST").as_deref() == Ok(name) {
        return false;
    }
    let case = format!("control_plane::process::command_execution::tests::{name}");
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &case, "--nocapture"])
        .env("SDABLE_COMMAND_EXECUTOR_TEST", name)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
    true
}

struct Lease(Arc<AtomicUsize>);
impl Drop for Lease {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn explicit_executor_preserves_input_complete_output_and_lease() {
    if isolated("explicit_executor_preserves_input_complete_output_and_lease") {
        return;
    }
    let released = Arc::new(AtomicUsize::new(0));
    let mut command = Command::new("/bin/cat");
    command.arg("-");
    let bytes = vec![b'x'; 300 * 1024];
    let output = command_executor()
        .output(
            command,
            Some(bytes.clone()),
            Duration::from_secs(5),
            Box::new(Lease(Arc::clone(&released))),
        )
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, bytes);
    assert_eq!(released.load(Ordering::SeqCst), 1);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous isolated test root awaits the real process owner's cleanup."
)]
fn explicit_executor_timeout_reaps_the_group_and_allows_the_next_command() {
    if isolated("explicit_executor_timeout_reaps_the_group_and_allows_the_next_command") {
        return;
    }
    let released = Arc::new(AtomicUsize::new(0));
    let executor = command_executor();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 10 & wait"]);
    let failure = executor
        .output(
            command,
            None,
            Duration::from_millis(50),
            Box::new(Lease(Arc::clone(&released))),
        )
        .unwrap_err();
    assert!(
        failure
            .find_source::<sdable_core::error::ScopedError>()
            .is_some()
    );
    assert!(tauri::async_runtime::block_on(super::super::wait_for_idle(
        Duration::from_secs(3)
    )));
    assert_eq!(released.load(Ordering::SeqCst), 1);
    assert_eq!(super::super::active_process_count(), 0);
    let output = executor
        .output(
            Command::new("/usr/bin/true"),
            None,
            Duration::from_secs(2),
            Box::new(()),
        )
        .unwrap();
    assert!(output.status.success());
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated fixture awaits the actual process tail and checks resource admission after real cleanup."
)]
fn cancelled_request_keeps_workspace_write_use_until_real_output_tail_finishes() {
    if isolated("cancelled_request_keeps_workspace_write_use_until_real_output_tail_finishes") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let output = Command::new("git")
        .args(["init", "-b", "main"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let workspace = root.path().canonicalize().unwrap();
    let git = crate::git::Git::new(command_executor());
    let resources = git
        .session()
        .workspace_resources(&workspace)
        .unwrap()
        .unwrap();
    let usage = git
        .borrow_workspace_write(
            &resources.common_dir,
            &workspace,
            crate::git::ReceiptOwner {
                project_id: "request-cancel".to_owned().into(),
                command_id: "one-call".into(),
            },
        )
        .unwrap();
    let cancellation = crate::agents::ToolRequestCancellation::default();
    let request = cancellation.clone();
    let executor = command_executor_for_request(
        Some(cancellation.clone()),
        Arc::new(move || request.check()),
    );
    let started = root.path().join("started");
    let release = root.path().join("release");
    let work_started = started.clone();
    let work_release = release.clone();
    let worker = std::thread::spawn(move || {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                r#"trap '' TERM; echo $$ > "$1"; while [ ! -f "$2" ]; do sleep 0.05; done"#,
                "runtime-write-tail",
            ])
            .arg(work_started)
            .arg(work_release);
        executor.output(command, None, Duration::from_secs(8), Box::new(usage))
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !started.exists() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    super::super::begin_exit().unwrap();
    cancellation.cancel();
    assert!(worker.join().unwrap().is_err());
    assert!(
        git.session()
            .ensure_workspace_writer_admission(&workspace)
            .is_err()
    );
    assert!(
        git.session().read_material(&workspace).is_err(),
        "Host closing refuses new process work without dropping the old write use"
    );
    std::fs::write(&release, "release").unwrap();
    assert!(tauri::async_runtime::block_on(super::super::wait_for_idle(
        Duration::from_secs(5)
    )));
    super::super::resume_admission();
    assert!(
        git.session()
            .ensure_workspace_writer_admission(&workspace)
            .is_ok()
    );
    assert!(git.session().read_material(&workspace).is_ok());
}

#[test]
fn request_cancel_before_spawn_and_business_check_failure_have_no_effect() {
    if isolated("request_cancel_before_spawn_and_business_check_failure_have_no_effect") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("must-not-run");
    let cancellation = crate::agents::ToolRequestCancellation::default();
    cancellation.cancel();
    let executor = command_executor_for_request(Some(cancellation), Arc::new(|| Ok(())));
    let mut command = Command::new("/usr/bin/touch");
    command.arg(&marker);
    assert!(
        executor
            .output(command, None, Duration::from_secs(2), Box::new(()))
            .is_err()
    );
    assert!(!marker.exists());
    let executor = command_executor_for_request(
        None,
        Arc::new(|| {
            Err(ErrorScope::named("gitOperationCancelled")
                .message("original request is no longer active")
                .into())
        }),
    );
    let mut command = Command::new("/usr/bin/touch");
    command.arg(&marker);
    let error = executor
        .output(command, None, Duration::from_secs(2), Box::new(()))
        .unwrap_err();
    assert_eq!(
        ErrorScope::named("processTaskFailed").capture(error).code,
        ErrorScope::named("gitOperationCancelled").descriptor().code
    );
    assert!(!marker.exists());
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The fixture owns and joins its observed command while delivering cancellation."
)]
fn observed_request_cancellation_preserves_original_error_identity() {
    if isolated("observed_request_cancellation_preserves_original_error_identity") {
        return;
    }
    struct Observer;
    impl sdable_core::command_execution::CommandObserver for Observer {
        fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
            Ok(())
        }
        fn check(&self) -> Result<(), ErrorInput> {
            Ok(())
        }
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("started");
    let cancellation = crate::agents::ToolRequestCancellation::default();
    let request = cancellation.clone();
    let executor = command_executor_for_request(
        Some(cancellation.clone()),
        Arc::new(move || request.check()),
    );
    let work_marker = marker.clone();
    let worker = std::thread::spawn(move || {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "touch \"$1\"; sleep 10", "cancel-test"])
            .arg(work_marker);
        executor.output_observed(
            command,
            None,
            Duration::from_secs(5),
            Box::new(()),
            Arc::new(Observer),
        )
    });
    let limit = Instant::now() + Duration::from_secs(3);
    while !marker.exists() {
        assert!(Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(2));
    }
    cancellation.cancel();
    let expected =
        ErrorScope::named("processTaskFailed").capture(cancellation.check().unwrap_err());
    let actual =
        ErrorScope::named("processTaskFailed").capture(worker.join().unwrap().unwrap_err());
    assert_eq!(actual.code, expected.code);
    assert_eq!(actual.technical_detail, expected.technical_detail);
}
