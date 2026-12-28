#![cfg(test)]
use super::*;

#[test]
fn failed_stdout_reader_rejects_input_and_preserves_its_failure() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("preview-tauri");
    std::fs::create_dir(&directory).unwrap();
    let accepted = root.path().join("accepted");
    std::fs::write(
        directory.join("worker.mjs"),
        format!(
            "printf '\\377\\n'\nwhile IFS= read -r request; do printf accepted > {:?}; done\n",
            accepted
        ),
    )
    .unwrap();
    let mut channel = NativeChannel::start(
        root.path(),
        Path::new("/bin/sh"),
        Path::new("unused"),
        42,
        None,
    )
    .unwrap();
    let failure = tauri::async_runtime::block_on(channel.reader.as_mut().unwrap()).unwrap_err();
    let source = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
        failure,
    );
    let rejected = channel
        .call(serde_json::json!({"action":"input"}))
        .unwrap_err();
    let rejected = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
        rejected,
    );
    assert_eq!(rejected.error_id(), source.error_id());
    assert!(
        !accepted.exists(),
        "failed reader must not accept another input"
    );
}

#[test]
fn stdout_eof_rejects_input_even_while_protocol_child_is_alive() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("preview-tauri");
    std::fs::create_dir(&directory).unwrap();
    let accepted = root.path().join("accepted");
    std::fs::write(
        directory.join("worker.mjs"),
        format!(
            "exec 1>&-\nwhile IFS= read -r request; do printf accepted > {:?}; done\n",
            accepted,
        ),
    )
    .unwrap();
    let mut channel = NativeChannel::start(
        root.path(),
        Path::new("/bin/sh"),
        Path::new("unused"),
        42,
        None,
    )
    .unwrap();
    tauri::async_runtime::block_on(channel.reader.as_mut().unwrap()).unwrap();
    assert!(
        channel
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none()
    );
    assert!(channel.call(serde_json::json!({"action":"input"})).is_err());
    assert!(!accepted.exists());
}
