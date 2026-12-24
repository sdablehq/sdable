#![cfg(test)]

use super::*;
use std::os::windows::io::AsHandle;

#[test]
fn activation_failure_reaps_suspended_child_without_running_it() {
    let key = "SDABLE_ACTIVATION_MARKER";
    if let Some(marker) = std::env::var_os(key) {
        std::fs::write(marker, b"started").unwrap();
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("child");
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.arg("activation_failure_reaps").env(key, &marker);
    let mut observed = None;
    let result = spawn_with(
        &mut command,
        |child| {
            observed = Some(child.as_handle().try_clone_to_owned()?);
            Err(io::Error::other("activation rejected"))
        },
        rollback,
    );
    assert!(matches!(result, Err(error) if error.to_string() == "activation rejected"));
    let handle = observed.unwrap();
    assert_eq!(
        unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) },
        WAIT_OBJECT_0
    );
    assert!(!marker.exists());
}

#[test]
fn failed_rollback_transfers_both_handles_for_retry() {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.arg("--list");
    let result = spawn_with(
        &mut cmd,
        |_| Err(io::Error::other("activation rejected")),
        |_, _, _| Err(io::Error::other("rollback interrupted")),
    )
    .unwrap();
    let crate::Launch::CleanupRequired(mut child, group, error) = result else {
        panic!("required cleanup was lost")
    };
    let live = !child_exited(&child).unwrap() && !group.is_empty().unwrap();
    rollback(&mut child, &group, true).unwrap();
    assert!(live);
    assert!(group.is_empty().unwrap());
    assert!(error.to_string().contains("rollback interrupted"));
}

#[test]
fn windows_program_resolution_rejects_shell_and_relative_paths() {
    let temp = tempfile::tempdir().unwrap();
    let tools = temp.path().join("程序 A");
    std::fs::create_dir(&tools).unwrap();
    let search = || vec![".".into(), tools.clone()];
    std::fs::write(tools.join("fixture.cmd"), "exit 99").unwrap();
    assert!(native_in("fixture", search()).is_none());
    std::fs::copy(std::env::current_exe().unwrap(), tools.join("fixture.exe")).unwrap();
    for invalid in [
        "fixture.cmd",
        "../fixture",
        r"..\fixture",
        "fixture&exit",
        "fixture.ps1",
    ] {
        assert!(native_in(invalid, search()).is_none());
    }
    let executable = native_in("fixture", search()).unwrap();
    assert_eq!(executable, tools.join("fixture.exe"));
    assert!(
        Command::new(executable)
            .arg("--list")
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn reused_pid_outside_job_is_rejected_and_double_stop_is_safe() {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.arg("--list");
    suspend(&mut cmd);
    let mut child = cmd.spawn().unwrap();
    let (mut group, activation) = bind_suspended(child.as_handle()).unwrap();
    let original = group.leader();
    let started = group.leader_start().unwrap();
    group.leader = std::process::id();
    let mismatch = group.leader_start();
    group.leader = original;
    let verified = group.leader_start();
    drop(activation);
    let deadline = Instant::now() + Duration::from_secs(5);
    assert!(group.force(deadline).unwrap());
    assert!(forced_exit(child.wait().unwrap()));
    assert!(group.force(deadline).unwrap());
    assert!(
        mismatch
            .unwrap_err()
            .to_string()
            .contains("no longer belongs")
    );
    assert_eq!(verified.unwrap(), started);
}
