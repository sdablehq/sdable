#![cfg(test)]
use super::*;
#[test]
fn append_rotate_truncate_and_missing_are_explicit() {
    let temporary_dir = tempfile::Builder::new().prefix("sdable-log-cursor-").tempdir().unwrap();
    let dir = temporary_dir.path();
    let path = dir.join("out.log");
    assert!(batch(&path, "stdout", None).error.is_some());
    fs::write(&path, "first\n").unwrap();
    let first = service_batch(&path, "stdout", None);
    assert_eq!(first.content, "first\n");
    assert!(
        service_batch(&path, "stdout", first.cursor.as_ref())
            .content
            .is_empty()
    );
    fs::write(&path, "first\nsecond\n").unwrap();
    let second = service_batch(&path, "stdout", first.cursor.as_ref());
    assert_eq!(second.content, "second\n");
    fs::rename(&path, dir.join("out.log.1")).unwrap();
    let missing = service_batch(&path, "stdout", second.cursor.as_ref());
    assert!(missing.error.is_some());
    assert_eq!(
        missing.cursor.as_ref().unwrap().offset,
        second.cursor.as_ref().unwrap().offset
    );
    fs::write(&path, "new generation\n").unwrap();
    let rotated = service_batch(&path, "stdout", second.cursor.as_ref());
    assert!(rotated.discontinuity);
    fs::write(&path, "rewritten content with more bytes\n").unwrap();
    assert!(service_batch(&path, "stdout", rotated.cursor.as_ref()).discontinuity);
    temporary_dir.close().unwrap();
}

#[test]
fn unproduced_log_is_empty_until_first_output() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("not-started/runtime.log");
    for _ in 0..2 {
        let empty = service_batch(&path, "process-group combined", None);
        assert!(empty.error.is_none());
        assert!(empty.content.is_empty());
        assert!(empty.cursor.is_none());
        assert!(!empty.discontinuity);
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "started\n").unwrap();
    let first = service_batch(&path, "process-group combined", None);
    assert_eq!(first.content, "started\n");
    assert!(first.error.is_none());
    assert!(
        service_batch(&path, "process-group combined", first.cursor.as_ref())
            .content
            .is_empty()
    );

    assert!(
        service_batch(root.path(), "invalid source", None)
            .error
            .is_some()
    );
}

#[test]
fn real_read_failure_keeps_source_identity_through_successful_batch_transport() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("missing.log");
    let batch = batch(&path, "retained", None);
    let error = batch.error.as_ref().unwrap().failure();
    let id = error.error_id().unwrap().to_string();
    assert_eq!(error.code.get(), 50103);
    assert!(
        sdable_core::error::ErrorInput::from(error.clone())
            .find_source::<std::io::Error>()
            .is_some()
    );
    let transport = serde_json::to_value(&batch).unwrap();
    assert_eq!(transport["error"]["code"], 50103);
    assert_eq!(transport["error"]["data"]["errorId"], id);
    assert_eq!(
        transport["error"]["data"]["context"]["logSource"]["source"],
        "retained"
    );
    assert_eq!(
        transport["error"]["data"]["context"]["logSource"]["path"],
        path.to_str().unwrap()
    );
}
