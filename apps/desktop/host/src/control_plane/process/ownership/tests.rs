#![cfg(test)]
#![cfg(unix)]
use super::*;

fn isolated(name: &str) -> bool {
    if std::env::var_os("SDABLE_ISOLATED_PROCESS_RECEPTION_TEST").is_some() {
        return false;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--test-threads=1", "--nocapture"])
        .env("SDABLE_ISOLATED_PROCESS_RECEPTION_TEST", "1")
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
fn child() -> (Child, ProcessActivityGuard) {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "while :; do sleep 0.05; done"])
        .stdin(std::process::Stdio::piped());
    spawn_owned(&mut command).unwrap()
}

#[test]
fn completed_reader_panic_is_received_before_retirement_releases_child() {
    if isolated("completed_reader_panic_is_received_before_retirement_releases_child") {
        return;
    }
    let (child, activity) = child();
    let pid = child.id();
    let received = Arc::new(Mutex::new(None));
    let received_for_settle = Arc::clone(&received);
    let mut reader = start_owned_reader_with_settlement(
        &activity,
        "finishedReaderPanicFixture",
        || -> Result<(), ErrorInput> { panic!("finished reader panic fixture") },
        move |result| {
            *received_for_settle.lock().unwrap() = result.err();
            Ok(())
        },
    )
    .unwrap();
    let observed = tauri::async_runtime::block_on(&mut reader).unwrap_err();
    let from_callback = received.lock().unwrap().clone().unwrap();
    assert_eq!(
        ErrorScope::named("processTaskFailed")
            .capture(observed)
            .error_id(),
        ErrorScope::named("processTaskFailed")
            .capture(from_callback)
            .error_id()
    );
    let snapshot = reader.failure().unwrap();
    assert_eq!(
        ErrorScope::named("processTaskFailed")
            .capture(snapshot)
            .code,
        ErrorScope::named("hostTaskPanicked").descriptor().code
    );
    retire_owned_child_with_readers(child, activity, vec![reader]);
    tauri::async_runtime::block_on(super::super::tasks::finish(Duration::from_secs(3))).unwrap();
    assert_eq!(active_process_count(), 0);
    assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0);
}

#[test]
fn reader_projection_unwind_preserves_primary_identity_and_handling_failure() {
    if isolated("reader_projection_unwind_preserves_primary_identity_and_handling_failure") {
        return;
    }
    let (child, activity) = child();
    let primary = ErrorScope::named("processTaskFailed").message("reader primary fixture");
    let identity = primary.error_id().unwrap().to_owned();
    let mut reader = start_owned_reader_with_settlement(
        &activity,
        "readerProjectionFixture",
        move || Err(primary.into()),
        |_| -> Result<(), ErrorInput> { panic!("reader projection fixture") },
    )
    .unwrap();
    let failure = ErrorScope::named("processTaskFailed")
        .capture(tauri::async_runtime::block_on(&mut reader).unwrap_err());
    assert_eq!(failure.error_id(), Some(identity.as_str()));
    assert!(
        !failure.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    retire_owned_child_with_readers(child, activity, vec![reader]);
    tauri::async_runtime::block_on(super::super::tasks::finish(Duration::from_secs(3))).unwrap();
    assert_eq!(active_process_count(), 0);
}

#[test]
fn reader_observer_drop_still_receives_ordinary_failure_at_original_owner() {
    if isolated("reader_observer_drop_still_receives_ordinary_failure_at_original_owner") {
        return;
    }
    let (child, activity) = child();
    let record = Arc::clone(&activity.0);
    let primary = ErrorScope::named("processTaskFailed").message("ordinary reader failure fixture");
    let identity = primary.error_id().unwrap().to_owned();
    let reader = start_owned_reader(&activity, "ordinaryReaderFixture", move || {
        Err(primary.into())
    })
    .unwrap();
    drop(reader);
    tauri::async_runtime::block_on(super::super::tasks::finish(Duration::from_secs(3))).unwrap();
    let failure = ErrorScope::named("processTaskFailed")
        .capture(record.failure.lock().unwrap().clone().unwrap());
    assert_eq!(failure.error_id(), Some(identity.as_str()));
    retire_owned_child(child, activity);
    assert_eq!(active_process_count(), 0);
}

#[test]
fn unreaped_retirement_survives_release_guard_and_original_exit_retries_it() {
    if isolated("unreaped_retirement_survives_release_guard_and_original_exit_retries_it") {
        return;
    }
    let (child, activity) = child();
    let pid = child.id();
    begin_exit().unwrap();
    let record = Arc::clone(&activity.0);
    *record.retirement.lock() = Some(RetiredChild {
        child,
        readers: Vec::new(),
    });
    record.retired.store(true, Ordering::Release);
    drop(activity);
    assert_eq!(active_process_ids().unwrap(), vec![pid]);
    assert!(
        tauri::async_runtime::block_on(force_close(Duration::from_secs(3)))
            .unwrap()
            .is_empty()
    );
    tauri::async_runtime::block_on(super::super::tasks::finish(Duration::from_secs(3))).unwrap();
    assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0);
}
