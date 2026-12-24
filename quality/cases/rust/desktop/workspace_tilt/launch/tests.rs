#![cfg(test)]
#![cfg(unix)]
use super::*;
#[test]
fn host_eof_before_approval_cannot_execute_child_effect() {
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("effect");
    let mut child = Command::new("/bin/sh")
        .args(["-c", GATE, "sdable-tilt-gate", "/usr/bin/touch"])
        .arg(&marker)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdin.take());
    assert_eq!(child.wait().unwrap().code(), Some(125));
    assert!(!marker.exists());
}
