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
    let result = spawn_with(&mut command, |child| {
        observed = Some(child.as_handle().try_clone_to_owned()?);
        Err(io::Error::other("activation rejected"))
    });
    assert!(matches!(result, Err(error) if error.to_string() == "activation rejected"));
    let handle = observed.unwrap();
    assert_eq!(
        unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) },
        WAIT_OBJECT_0
    );
    assert!(!marker.exists());
}
