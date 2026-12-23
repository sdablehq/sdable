#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the Host runtime"
)]
use super::*;

#[test]
fn output_suffix_keeps_both_diagnostic_streams() {
    assert_eq!(
        output_suffix(b"ready", b"warning"),
        "; stdout: ready; stderr: warning"
    );
}

#[cfg(unix)]
#[test]
fn async_executor_reaps_success_and_times_out_children() {
    if crate::control_plane::process::isolated_process_test(
        "control_plane::process::tests::async_executor_reaps_success_and_times_out_children",
    ) {
        return;
    }
    let baseline = active_process_count();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "printf ready; printf warning >&2"]);
    let output = tauri::async_runtime::block_on(output_with_timeout_async(
        command,
        Duration::from_secs(5),
        "executor test",
    ))
    .expect("successful child");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"ready");
    assert_eq!(output.stderr, b"warning");
    assert_eq!(active_process_count(), baseline);

    let mut slow = Command::new("/bin/sh");
    slow.args(["-c", "sleep 1"]);
    let error = tauri::async_runtime::block_on(output_with_timeout_async(
        slow,
        Duration::from_millis(10),
        "executor timeout test",
    ))
    .expect_err("slow child should time out");
    assert!(error.as_error().to_string().contains("timed out"));
    assert!(error.find_source::<tokio::time::error::Elapsed>().is_some());
    assert_eq!(active_process_count(), baseline);
}

#[cfg(debug_assertions)]
#[test]
fn poisoned_pid_diagnostics_remain_unknown() {
    let registry = Mutex::new(BTreeSet::new());
    let _ = std::panic::catch_unwind(|| {
        let _guard = registry.lock().unwrap();
        panic!("poison test");
    });
    assert!(process_ids_from(&registry).is_err());
}

#[cfg(unix)]
pub(super) fn gated_fixture(marker: &std::path::Path) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            REGISTERED_START_GATE,
            "sdable-native-gate",
            "/bin/sh",
            "-c",
            "printf launched > \"$1\"; printf ready",
            "fixture-command",
        ])
        .arg(marker);
    command
}

#[cfg(unix)]
#[test]
fn registered_start_releases_only_after_registration_and_reaps_failure() {
    if crate::control_plane::process::isolated_process_test(
        "control_plane::process::tests::registered_start_releases_only_after_registration_and_reaps_failure",
    ) {
        return;
    }
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("launched");
    let baseline = active_process_count();
    let recorded = Arc::new(Mutex::new(None));
    let recorded_for_launch = recorded.clone();
    let output = tauri::async_runtime::block_on(output_with_registered_start_async(
        gated_fixture(&marker),
        move |pid| {
            assert_eq!(unsafe { libc::getpgid(pid as i32) }, pid as i32);
            *recorded_for_launch.lock().unwrap() = Some(pid);
            Ok(())
        },
        Duration::from_secs(5),
        "registered fixture",
    ))
    .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"ready");
    assert!(marker.is_file());
    assert!(recorded.lock().unwrap().is_some());
    assert_eq!(active_process_count(), baseline);

    std::fs::remove_file(&marker).unwrap();
    let error = tauri::async_runtime::block_on(output_with_registered_start_async(
        gated_fixture(&marker),
        |_| {
            Err(sdable_core::error::ErrorScope::named("projectPreparation")
                .source(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "publication refused",
                ))
                .into())
        },
        Duration::from_secs(5),
        "registered fixture",
    ))
    .unwrap_err();
    assert!(error.as_error().to_string().contains("publication refused"));
    assert_eq!(
        error.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let projected =
        sdable_core::error::ErrorScope::named("previewServiceStartupFailed").capture(error);
    assert_eq!(
        projected.code,
        sdable_core::error::ErrorScope::named("projectPreparation")
            .descriptor()
            .code
    );
    assert!(
        !marker.exists(),
        "registration failure must not release the gate"
    );
    assert_eq!(active_process_count(), baseline);
}

#[cfg(unix)]
#[test]
fn registered_gate_parent_eof_launches_nothing() {
    if crate::control_plane::process::isolated_process_test(
        "control_plane::process::tests::registered_gate_parent_eof_launches_nothing",
    ) {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("launched");
    let baseline = active_process_count();
    let output = tauri::async_runtime::block_on(output_with_timeout_async(
        gated_fixture(&marker),
        Duration::from_secs(5),
        "early parent exit fixture",
    ))
    .unwrap();
    assert!(!output.status.success());
    assert!(
        !marker.exists(),
        "closed parent stdin must not launch the command"
    );
    assert_eq!(active_process_count(), baseline);
}
