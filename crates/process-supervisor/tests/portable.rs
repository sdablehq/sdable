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

#[test]
fn congested_stdin_retries_only_unwritten_frames() {
    use process_supervisor::try_write_frame;
    if let Some(marker) = env::var_os("SDABLE_WAIT_FOR_DRAIN") {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !std::path::Path::new(&marker).exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        let mut received = Vec::new();
        io::stdin().read_to_end(&mut received).unwrap();
        fs::write(marker, received).unwrap();
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("drain");
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", "congested_stdin_retries_only_unwritten_frames"])
        .env("SDABLE_WAIT_FOR_DRAIN", &marker)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take();
    assert_eq!(
        try_write_frame(&mut input, &[1; 131072])
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
    let frame = [b'x'; 128];
    let start = Instant::now();
    let mut sent = 0;
    while try_write_frame(&mut input, &frame).unwrap() {
        sent += 1;
        assert!(sent < 100000);
    }
    assert!(sent > 0 && start.elapsed() < Duration::from_secs(5));
    assert!(!try_write_frame(&mut input, &frame).unwrap());
    fs::write(&marker, b"").unwrap();
    drop(input);
    assert!(child.wait().unwrap().success());
    assert_eq!(fs::read(marker).unwrap(), frame.repeat(sent));
}
