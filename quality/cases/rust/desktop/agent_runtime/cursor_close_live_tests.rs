#![cfg(test)]
use crate::agent_runtime::*;

#[test]
#[ignore = "requires SDABLE_CURSOR_ACP_EXECUTABLE, SDABLE_CURSOR_NODE_RUNTIME and existing Cursor login"]
fn idle_cursor_connection_closes_through_its_provider() {
    let executable = PathBuf::from(
        std::env::var("SDABLE_CURSOR_ACP_EXECUTABLE").expect("explicit Cursor runtime"),
    );
    let node =
        PathBuf::from(std::env::var("SDABLE_CURSOR_NODE_RUNTIME").expect("explicit Node runtime"));
    assert!(executable.is_file() && node.is_file());
    let directory = tempfile::tempdir().unwrap();
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(&node),
        &executable,
        &directory.path().join("unused-mcp-launcher.mjs"),
    );
    config.args = ["--disable-auto-update", "--disable-project-configs", "acp"]
        .into_iter()
        .map(Into::into)
        .collect();
    config.current_dir = directory.path().to_path_buf();
    let controller = SessionController::default();
    struct Cleanup(Arc<AcpProcessOwners>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.force_close(Duration::from_secs(2));
        }
    }
    let _cleanup = Cleanup(Arc::clone(&controller.runtime.owners));
    let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap();
    host.ensure_initialized().unwrap();
    assert_eq!(controller.active_turn_count(), 0);
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    controller.begin_exit().unwrap();
    let started = Instant::now();
    let outcome = controller
        .request_close_agent_connections(Duration::from_secs(10))
        .unwrap();
    eprintln!(
        "real Cursor normal close: elapsed={:?}, pending={:?}, recovered={:?}",
        started.elapsed(),
        outcome.pending,
        outcome.recovery,
    );
    assert!(outcome.pending.is_empty());
    assert!(outcome.recovery.is_empty());
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}
