#![cfg(test)]
#![cfg(unix)]
use super::*;
use std::os::unix::fs::PermissionsExt;
fn shell(script: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shell");
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (dir, path)
}
#[test]
fn ignores_startup_noise_and_preserves_space_in_path() {
    let (dir, shell) = shell(
        "printf '/unrelated/startup/path\\n'; printf '\\036SDABLE_EXECUTABLE=%s\\n' \"$0 executable\"",
    );
    let executable = dir.path().join("shell executable");
    std::fs::write(&executable, "").unwrap();
    assert_eq!(
        resolve_with_shell_blocking(&shell, "claude", SHELL_TIMEOUT).unwrap(),
        Some(executable)
    );
}

#[test]
fn many_commands_cost_one_shell_and_missing_stays_distinct() {
    let directory = tempfile::tempdir().unwrap();
    let dir = &directory;
    let present = dir.path().join("present");
    std::fs::write(&present, "").unwrap();
    let stdout = format!(
        "startup noise\n\u{1e}SDABLE_EXECUTABLE=present={}\n\u{1e}SDABLE_EXECUTABLE=absent=\n",
        present.display()
    );
    let resolved =
        parse_many_resolution(&stdout, &["present".to_string(), "absent".to_string()]).unwrap();
    assert_eq!(resolved.get("present"), Some(&Some(present)));
    assert_eq!(resolved.get("absent"), Some(&None));
    let resolved = parse_many_resolution("", &["silent".to_string()]).unwrap();
    assert_eq!(resolved.get("silent"), Some(&None));
    assert!(parse_many_resolution("\u{1e}SDABLE_EXECUTABLE=present=relative/path\n", &[]).is_err());
}

#[test]
fn missing_is_distinct_from_failed_startup_and_invalid_output() {
    let (_dir, missing) = shell("printf '\\036SDABLE_EXECUTABLE=\\n'");
    assert_eq!(
        resolve_with_shell_blocking(&missing, "claude", SHELL_TIMEOUT).unwrap(),
        None
    );
    let (_dir2, failed) = shell("echo 'startup failed' >&2; exit 2");
    assert!(
        resolve_with_shell_blocking(&failed, "claude", SHELL_TIMEOUT)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("startup failed")
    );
    let (_dir3, invalid) = shell("echo /a/path");
    assert!(resolve_with_shell_blocking(&invalid, "claude", SHELL_TIMEOUT).is_err());
}
#[test]
#[ignore = "reads the user's login shell; explicit local verification only"]
fn live_claude_executable_resolution() {
    assert!(
        resolve_from_login_shell_blocking("claude")
            .unwrap()
            .is_some()
    );
}

#[allow(
    clippy::disallowed_methods,
    reason = "Standalone synchronous executable-resolution fixtures drive the async owner using isolated shell scripts"
)]
fn resolve_with_shell_blocking(
    shell: &Path,
    name: &str,
    timeout: Duration,
) -> Result<Option<PathBuf>, ErrorInput> {
    tauri::async_runtime::block_on(resolve_with_shell(shell, name, timeout))
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Standalone synchronous test root drives production async resolution within an async runtime without user shell access"
)]
fn timeout_retains_reason_and_retry_can_resolve() {
    tauri::async_runtime::block_on(async {
        let (_dir, slow) = shell("sleep 0.2; printf '\\036SDABLE_EXECUTABLE=/bin/sh\\n'");
        let error = resolve_with_shell(&slow, "fixture", Duration::from_millis(10))
            .await
            .unwrap_err();
        assert!(
            error.as_error().to_string().contains("timed out"),
            "{error}",
            error = error.as_error()
        );
        let observed = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("probe_agent_connector_update"),
            error,
        );
        assert!(observed.technical_detail.contains("timed out"));
        assert_eq!(
            resolve_with_shell(&slow, "fixture", Duration::from_secs(3))
                .await
                .unwrap(),
            Some(PathBuf::from("/bin/sh")),
        );
    });
}
