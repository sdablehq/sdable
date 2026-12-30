#![cfg(test)]
use super::*;

#[test]
fn initializing_host_reference_blocks_publication_until_released() {
    let root = tempfile::tempdir().unwrap();
    let controller = SessionController::new();
    let config = codex_acp_launch_config(
        Path::new("node"),
        &root.path().join("connector.js"),
        Path::new("/bin/true"),
        &root.path().join("mcp.js"),
        None,
    );
    let host = Arc::new(AcpHost::start(config).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), Arc::clone(&host));
    assert!(!controller.is_connected("codex"));
    let mut published = false;
    let result = controller.with_idle_connector("codex", || {
        published = true;
        Ok(())
    });
    assert!(
        result
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("in use")
    );
    assert!(!published);
    assert_eq!(
        controller.with_idle_connector("claude", || Ok(7)).unwrap(),
        7
    );
    drop(host);
    assert_eq!(
        controller.with_idle_connector("codex", || Ok(9)).unwrap(),
        9
    );
    controller.invalidate("codex");
    assert_eq!(
        controller.with_idle_connector("codex", || Ok(11)).unwrap(),
        11
    );
}

#[test]
fn selected_draft_close_does_not_block_another_driver_lookup() {
    use crate::agent_runtime::connection_shutdown_tests::{fixture, prepare_native_draft};
    let (directory, mut config) = fixture();
    config
        .environment
        .insert("TEST_WAIT_CLOSE".into(), "1".into());
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let host = Arc::new(AcpHost::start_owned(config, Arc::clone(&runtime.owners)).unwrap());
    let project = ProjectId::from("project".to_owned());
    let server = prepare_native_draft(&host, &project);
    let other = Arc::new(
        AcpHost::start(codex_acp_launch_config(
            Path::new("node"),
            &directory.path().join("connector.js"),
            Path::new("/bin/true"),
            &directory.path().join("mcp.js"),
            None,
        ))
        .unwrap(),
    );
    {
        let mut hosts = runtime.acp.lock().unwrap();
        hosts.insert("opencode".into(), host);
        hosts.insert("codex".into(), other);
    }
    let log = directory.path().join("closes.log");
    let available = thread::scope(|scope| {
        let closing = scope.spawn(|| {
            controller.discard_draft_transports(&project, Some("opencode"), Some("draft"))
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while std::fs::read_to_string(&log).as_deref().ok() != Some("draft-provider\n") {
            assert!(
                Instant::now() < deadline,
                "expected an actual session/close request"
            );
            thread::yield_now();
        }
        assert!(!closing.is_finished());
        let available = runtime
            .drivers
            .try_lock()
            .is_ok_and(|registry| registry.driver("codex").is_some());
        server.request("test/confirm", json!({})).unwrap();
        closing.join().unwrap().unwrap();
        available
    });
    runtime.owners.shutdown(Duration::from_secs(3)).unwrap();
    assert!(server.process.is_settled());
    assert_eq!(std::fs::read_to_string(log).unwrap(), "draft-provider\n");
    assert!(
        available,
        "a pending OpenCode draft close blocked the Codex registry lookup"
    );
}
