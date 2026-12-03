#![cfg(test)]
use super::*;
#[test]
fn startup_budget_includes_service_and_cleanup_time() {
    assert_eq!(
        call_budget("start", &serde_json::json!({"timeoutSeconds":240})).as_secs(),
        330
    );
    assert_eq!(call_budget("stop", &serde_json::json!({})).as_secs(), 90);
}
#[test]
fn cleanup_preserves_original_failure() {
    let failure = cleanup_failure(Some("build timed out".into()), "process still alive".into());
    let diagnostic = sdable_core::error::ErrorScope::named("test_project_startup")
        .capture(failure)
        .diagnostic_data();
    assert!(
        diagnostic["sources"]
            .to_string()
            .contains("build timed out")
    );
    assert!(
        diagnostic["handlingErrors"]
            .to_string()
            .contains("process still alive")
    );
}
#[test]
fn failed_stop_preserves_workspace_and_successful_retry_removes_it() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let remove = || std::fs::remove_dir(&workspace).map_err(ErrorInput::source);
    assert!(
        cleanup_workspace(&workspace, || Err("still running".into()), remove)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Workspace retained")
    );
    assert!(workspace.is_dir());
    cleanup_workspace(&workspace, || Ok(()), remove).unwrap();
    assert!(!workspace.exists());
}
