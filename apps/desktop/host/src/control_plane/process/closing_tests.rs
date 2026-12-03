#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the Host runtime"
)]
#![cfg(unix)]
use super::tests::gated_fixture;
use super::*;
use std::{path::Path, process::Stdio, time::Instant};

fn wait_marker(path: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(pid) = text.trim().parse() {
                return pid;
            }
        }
        assert!(Instant::now() < deadline, "fixture did not become ready");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn refuser(marker: &Path) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "trap '' TERM; echo $$ > \"$1\"; while :; do sleep 0.05; done",
            "close-fixture",
        ])
        .arg(marker);
    command
}

fn alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

#[test]
fn original_deadline_during_close_keeps_owner_until_explicit_force() {
    if isolated("original_deadline_during_close_keeps_owner_until_explicit_force") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("ready");
    let command = refuser(&marker);
    let waiter = tauri::async_runtime::spawn(output_with_timeout_async(
        command,
        Duration::from_millis(500),
        "closing deadline fixture",
    ));
    let pid = wait_marker(&marker);
    let pending = tauri::async_runtime::block_on(request_close(Duration::from_millis(20))).unwrap();
    assert_eq!(pending, vec![pid]);
    let error = tauri::async_runtime::block_on(waiter).unwrap().unwrap_err();
    assert!(error.find_source::<tokio::time::error::Elapsed>().is_some());
    assert!(alive(pid), "deadline must not escalate normal close");
    assert_eq!(active_process_ids().unwrap(), vec![pid]);
    assert!(
        tauri::async_runtime::block_on(force_close(Duration::from_secs(2)))
            .unwrap()
            .is_empty()
    );
    assert!(!alive(pid), "explicit force must reap the same Child");
}

#[test]
fn aborting_caller_preserves_finite_child_supervisor() {
    if isolated("aborting_caller_preserves_finite_child_supervisor") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("ready");
    let waiter = tauri::async_runtime::spawn(output_with_timeout_async(
        refuser(&marker),
        Duration::from_secs(30),
        "aborted caller fixture",
    ));
    let pid = wait_marker(&marker);
    begin_exit().unwrap();
    waiter.abort();
    let _ = tauri::async_runtime::block_on(waiter);
    assert!(alive(pid));
    assert_eq!(
        tauri::async_runtime::block_on(request_close(Duration::from_millis(20))).unwrap(),
        vec![pid]
    );
    assert!(
        tauri::async_runtime::block_on(force_close(Duration::from_secs(2)))
            .unwrap()
            .is_empty()
    );
    assert!(!alive(pid));
}

#[test]
fn return_to_app_does_not_reset_old_child_close_intent() {
    if isolated("return_to_app_does_not_reset_old_child_close_intent") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("ready");
    let waiter = tauri::async_runtime::spawn(output_with_timeout_async(
        refuser(&marker),
        Duration::from_millis(500),
        "old closing child",
    ));
    let pid = wait_marker(&marker);
    begin_exit().unwrap();
    resume_admission();
    let mut fresh = Command::new("/bin/sh");
    fresh.args(["-c", "printf fresh"]);
    let output = tauri::async_runtime::block_on(output_with_timeout_async(
        fresh,
        Duration::from_secs(2),
        "new admission",
    ))
    .unwrap();
    assert_eq!(output.stdout, b"fresh");
    let error = tauri::async_runtime::block_on(waiter).unwrap().unwrap_err();
    assert!(error.find_source::<tokio::time::error::Elapsed>().is_some());
    assert!(alive(pid), "old callback must retain its closing policy");
    assert!(
        tauri::async_runtime::block_on(force_close(Duration::from_secs(2)))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn protocol_child_receives_no_generic_term_and_retirement_keeps_it_owned() {
    if isolated("protocol_child_receives_no_generic_term_and_retirement_keeps_it_owned") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("ready");
    let signaled = directory.path().join("signaled");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "trap 'echo term > \"$2\"' TERM; echo $$ > \"$1\"; while :; do sleep 0.05; done",
            "protocol-fixture",
        ])
        .arg(&marker)
        .arg(&signaled)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let (child, activity) = spawn_protocol_owned(&mut command).unwrap();
    let pid = wait_marker(&marker);
    assert!(
        tauri::async_runtime::block_on(request_close(Duration::from_millis(20)))
            .unwrap()
            .is_empty()
    );
    assert!(
        !signaled.exists(),
        "live protocol owner must choose its own notification"
    );
    assert!(alive(pid));
    retire_owned_child(child, activity);
    assert_eq!(active_process_ids().unwrap(), vec![pid]);
    assert!(
        alive(pid),
        "retirement must not force a closing protocol Child"
    );
    assert!(
        tauri::async_runtime::block_on(force_close(Duration::from_secs(2)))
            .unwrap()
            .is_empty()
    );
    assert!(!alive(pid));
}

#[test]
fn output_reader_deadline_preserves_pending_owner_after_root_exit() {
    if isolated("output_reader_deadline_preserves_pending_owner_after_root_exit") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("child");
    let release = directory.path().join("release");
    let exit_root = directory.path().join("exit-root");
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "/bin/sh -c 'trap \"\" TERM; echo $$ > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.05; done' child \"$1\" \"$2\" & while [ ! -f \"$3\" ]; do sleep 0.05; done", "reader-fixture"])
        .arg(&marker).arg(&release).arg(&exit_root);
    let waiter = tauri::async_runtime::spawn(output_with_timeout_async(
        command,
        Duration::from_secs(2),
        "reader closing fixture",
    ));
    let descendant = wait_marker(&marker);
    begin_exit().unwrap();
    std::fs::write(&exit_root, b"go").unwrap();
    let error = tauri::async_runtime::block_on(waiter).unwrap().unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("reader did not close")
    );
    assert!(error.find_source::<tokio::time::error::Elapsed>().is_some());
    assert!(
        alive(descendant),
        "reader deadline must not kill a pending descendant"
    );
    assert_eq!(
        active_process_count(),
        1,
        "reader still belongs to the original supervisor"
    );
    std::fs::write(&release, b"go").unwrap();
    assert!(tauri::async_runtime::block_on(wait_for_idle(
        Duration::from_secs(3)
    )));
}

#[cfg(unix)]
fn isolated(name: &str) -> bool {
    if std::env::var_os("SDABLE_ISOLATED_PROCESS_CLOSE_TEST").is_some() {
        return false;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--test-threads=1", "--nocapture"])
        .env("SDABLE_ISOLATED_PROCESS_CLOSE_TEST", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "isolated owner test failed: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

#[cfg(unix)]
#[test]
fn shutdown_race_reaps_registered_child_before_ending_admission() {
    if isolated("shutdown_race_reaps_registered_child_before_ending_admission") {
        return;
    }
    use std::sync::{Arc, Barrier, mpsc};
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("late");
    let (registered, seen) = mpsc::channel();
    let registration = Arc::new(Barrier::new(2));
    let worker_gate = Arc::clone(&registration);
    let command = gated_fixture(&marker);
    let worker = std::thread::spawn(move || {
        tauri::async_runtime::block_on(output_with_registered_start_async(
            command,
            move |pid| {
                registered.send(pid).unwrap();
                worker_gate.wait();
                Ok(())
            },
            Duration::from_secs(5),
            "race fixture",
        ))
    });
    let pid = seen.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(active_process_ids().unwrap().contains(&pid));
    let (started, close_started) = mpsc::channel();
    let closer = std::thread::spawn(move || {
        started.send(()).unwrap();
        tauri::async_runtime::block_on(request_close(Duration::from_secs(3)))
    });
    close_started.recv().unwrap();
    registration.wait();
    assert!(closer.join().unwrap().unwrap().is_empty());
    let _ = worker.join().unwrap();
    assert!(active_process_ids().unwrap().is_empty());
    let late = gated_fixture(&marker);
    assert!(
        tauri::async_runtime::block_on(output_with_timeout_async(
            late,
            Duration::from_secs(2),
            "late probe",
        ))
        .is_err()
    );
    resume_admission();
}

#[cfg(unix)]
#[test]
fn normal_close_reports_term_refuser_until_explicit_force_reaps_it() {
    if isolated("normal_close_reports_term_refuser_until_explicit_force_reaps_it") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("running");
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("trap '' TERM; printf ready > \"$1\"; while :; do sleep 1; done")
        .arg("fixture")
        .arg(&marker);
    let worker = std::thread::spawn(move || {
        tauri::async_runtime::block_on(output_with_timeout_async(
            command,
            Duration::from_secs(10),
            "TERM refuser",
        ))
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !marker.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(marker.exists());
    let pids = active_process_ids().unwrap();
    assert_eq!(pids.len(), 1);
    let pending =
        tauri::async_runtime::block_on(request_close(Duration::from_millis(100))).unwrap();
    assert_eq!(pending, pids);
    assert_eq!(active_process_ids().unwrap(), pids);
    let forced = tauri::async_runtime::block_on(force_close(Duration::from_secs(2))).unwrap();
    assert!(forced.is_empty());
    let interrupted = worker.join().unwrap().unwrap_err();
    assert!(crate::control_plane::resource_closing::ResourceClosing::in_input(&interrupted));
    assert!(active_process_ids().unwrap().is_empty());
    resume_admission();
}

#[test]
fn closing_admission_keeps_cleanup_commands_supervised() {
    if isolated("closing_admission_keeps_cleanup_commands_supervised") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    for forced in [false, true] {
        if forced {
            assert!(
                tauri::async_runtime::block_on(force_close(Duration::from_secs(1)))
                    .unwrap()
                    .is_empty()
            );
        } else {
            begin_exit().unwrap();
        }
        let denied = tauri::async_runtime::block_on(output_with_timeout_async(
            Command::new("/usr/bin/true"),
            Duration::from_secs(1),
            "new business command",
        ));
        assert!(denied.is_err(), "business admission must stay closed");

        let marker = directory.path().join(format!("ready-{forced}"));
        let release = directory.path().join(format!("release-{forced}"));
        let signaled = directory.path().join(format!("signaled-{forced}"));
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "trap 'echo term > \"$3\"; exit 77' TERM; echo $$ > \"$1\"; while [ ! -f \"$2\" ]; do sleep 0.01; done; printf cleaned",
            "cleanup-fixture",
        ]).arg(&marker).arg(&release).arg(&signaled);
        let waiter = tauri::async_runtime::spawn(output_with_timeout_cleanup_async(
            command,
            Duration::from_secs(5),
            "owned cleanup command",
        ));
        let pid = wait_marker(&marker);
        assert_eq!(active_process_ids().unwrap(), vec![pid]);
        assert_eq!(
            tauri::async_runtime::block_on(request_close(Duration::from_millis(30))).unwrap(),
            vec![pid]
        );
        assert!(!signaled.exists(), "cleanup must keep its owner's protocol");
        assert!(alive(pid));
        std::fs::write(&release, "go").unwrap();
        let output = tauri::async_runtime::block_on(waiter).unwrap().unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"cleaned");
        assert!(!alive(pid));
        assert!(active_process_ids().unwrap().is_empty());
    }
}

#[test]
fn close_observation_keeps_original_scope_and_deadline_after_return() {
    if isolated("close_observation_keeps_original_scope_and_deadline_after_return") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let first_marker = directory.path().join("first");
    let first = tauri::async_runtime::spawn(output_with_timeout_async(
        refuser(&first_marker),
        Duration::from_secs(30),
        "original close scope",
    ));
    let first_pid = wait_marker(&first_marker);
    let observation = request_stop(crate::control_plane::shutdown::StopMode::Normal).unwrap();
    let report = tauri::async_runtime::block_on(
        observation.wait_settled(Instant::now() + Duration::from_millis(20)),
    );
    assert_eq!(
        report.pending,
        vec![format!("Managed process PID {first_pid} is still closing")]
    );
    resume_admission();
    let second_marker = directory.path().join("second");
    let second = tauri::async_runtime::spawn(output_with_timeout_async(
        refuser(&second_marker),
        Duration::from_secs(30),
        "new close scope",
    ));
    let second_pid = wait_marker(&second_marker);
    let start = Instant::now();
    let again =
        tauri::async_runtime::block_on(observation.wait_settled(start + Duration::from_secs(2)));
    assert!(
        start.elapsed() < Duration::from_millis(100),
        "same observation must not renew its window"
    );
    assert_eq!(again.pending, report.pending);
    assert!(
        alive(second_pid),
        "old observation must not close new resources"
    );
    let forced = request_stop(crate::control_plane::shutdown::StopMode::Force).unwrap();
    assert!(
        tauri::async_runtime::block_on(
            forced.wait_settled(Instant::now() + Duration::from_secs(3))
        )
        .settled()
    );
    let _ = tauri::async_runtime::block_on(first);
    let _ = tauri::async_runtime::block_on(second);
}

#[test]
fn accepted_stop_does_not_notify_cleanup_registered_after_snapshot() {
    if isolated("accepted_stop_does_not_notify_cleanup_registered_after_snapshot") {
        return;
    }
    use crate::control_plane::shutdown::StopMode;
    fn reap(child: &mut std::process::Child, owner: &ProcessActivityGuard) {
        let until = Instant::now() + Duration::from_secs(3);
        while owner.try_wait(child).unwrap().is_none() {
            assert!(
                Instant::now() < until,
                "original Child must be reaped by its owner"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    for mode in [StopMode::Normal, StopMode::Force] {
        resume_admission();
        let directory = tempfile::tempdir().unwrap();
        let original_marker = directory.path().join("original");
        let mut original_command = Command::new("/bin/sh");
        original_command
            .args([
                "-c",
                "trap 'exit 0' TERM; echo $$ > \"$1\"; while :; do sleep 0.01; done",
                "original",
            ])
            .arg(&original_marker);
        let (mut original, original_owner) = spawn_owned(&mut original_command).unwrap();
        wait_marker(&original_marker);
        let captured = std::sync::Arc::new(std::sync::Barrier::new(2));
        let proceed = std::sync::Arc::new(std::sync::Barrier::new(2));
        let worker_captured = captured.clone();
        let worker_proceed = proceed.clone();
        let worker = std::thread::spawn(move || {
            let observation = super::ownership::capture_stop(mode).unwrap();
            worker_captured.wait();
            worker_proceed.wait();
            super::ownership::notify_stop(&observation, mode).unwrap();
            observation
        });
        captured.wait();
        let cleanup_marker = directory.path().join("cleanup");
        let (mut cleanup, cleanup_owner) =
            spawn_owned_for_cleanup(&mut refuser(&cleanup_marker)).unwrap();
        let cleanup_pid = wait_marker(&cleanup_marker);
        proceed.wait();
        let observation = worker.join().unwrap();
        assert!(
            original_owner.close_signal_sent(),
            "the accepted original target must be notified"
        );
        assert!(
            !cleanup_owner.close_signal_sent(),
            "late cleanup cannot join the old signal scope"
        );
        assert!(alive(cleanup_pid));
        reap(&mut original, &original_owner);
        drop(original_owner);
        assert!(tauri::async_runtime::block_on(observation.wait_settled(Instant::now())).settled());
        assert_eq!(active_process_ids().unwrap(), vec![cleanup_pid]);
        let later = request_stop(StopMode::Force).unwrap();
        assert!(cleanup_owner.close_signal_sent());
        reap(&mut cleanup, &cleanup_owner);
        drop(cleanup_owner);
        assert!(tauri::async_runtime::block_on(later.wait_settled(Instant::now())).settled());
        assert!(!alive(cleanup_pid));
    }
}
