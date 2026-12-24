#![cfg(test)]
use super::*;

#[test]
fn only_not_found_is_absence() {
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_CANCELLED, ERROR_NO_SUCH_LOGON_SESSION,
    };
    for code in [
        ERROR_ACCESS_DENIED,
        ERROR_CANCELLED,
        ERROR_NO_SUCH_LOGON_SESSION,
    ] {
        assert_eq!(
            failure(io::Error::from_raw_os_error(code as i32))
                .unwrap_err()
                .raw_os_error(),
            Some(code as i32)
        );
    }
    assert!(failure(io::Error::from_raw_os_error(ERROR_NOT_FOUND as i32)).is_ok());
    assert!(Entry::new("test", "a/b").is_err());
}

#[test]
fn temporary_entry_is_scoped_and_deletion_is_idempotent() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let service = format!(
        "org.example.sdable-fixture-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let entry = Entry::new(&service, "fixture").unwrap();
    assert!(entry.read().unwrap().is_none());
    for invalid in ["", " ", "one\ntwo", "invalid\0"] {
        assert!(entry.store(invalid).is_err());
    }
    entry.store("fixture 一").unwrap();
    let first = entry.read();
    let peer = Entry::new(&service, "peer").unwrap().read();
    let other = Entry::new(&format!("{service}.other"), "fixture")
        .unwrap()
        .read();
    let replaced = entry.store("fixture 二").and_then(|_| entry.read());
    entry.remove().unwrap();
    entry.remove().unwrap();
    assert!(entry.read().unwrap().is_none());
    assert!(peer.unwrap().is_none() && other.unwrap().is_none());
    assert_eq!(first.unwrap().as_deref(), Some("fixture 一"));
    assert_eq!(replaced.unwrap().as_deref(), Some("fixture 二"));
}
