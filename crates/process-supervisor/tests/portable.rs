#![cfg(test)]

use process_supervisor::{Launch, child_exited, spawn};
use std::{
    env, fs,
    io::{self, Read},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn exit_observation_does_not_consume_the_child_status() {
    if let Some(marker) = env::var_os("SDABLE_SUPERVISOR_TEST_CHILD") {
        fs::write(marker, b"running").unwrap();
        io::stdin().read_to_end(&mut Vec::new()).unwrap();
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("started");
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "exit_observation_does_not_consume_the_child_status",
        ])
        .env("SDABLE_SUPERVISOR_TEST_CHILD", &marker)
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    let Launch::Started(mut child, group) = spawn(&mut command).unwrap() else {
        panic!("launch failed")
    };
    assert_eq!(child.id(), group.leader());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        assert!(!child_exited(&child).unwrap());
        thread::sleep(Duration::from_millis(10));
    }
    assert!(marker.exists());
    assert!(!child_exited(&child).unwrap());
    #[cfg(unix)]
    assert_eq!(
        unsafe { libc::getpgid(child.id() as i32) },
        child.id() as i32
    );
    #[cfg(windows)]
    assert!(!group.is_empty().unwrap());
    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !child_exited(&child).unwrap() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(child_exited(&child).unwrap());
    assert!(child_exited(&child).unwrap());
    assert!(child.wait().unwrap().success());
}

#[test]
fn failed_launch_preserves_the_system_error() {
    let root = tempfile::tempdir().unwrap();
    let result = spawn(&mut Command::new(root.path().join("absent")));
    assert!(matches!(result, Err(error) if error.kind() == io::ErrorKind::NotFound));
}
