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
