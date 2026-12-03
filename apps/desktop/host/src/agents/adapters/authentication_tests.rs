#![cfg(test)]
use super::*;

#[cfg(unix)]
fn script(contents: &str) -> (tempfile::TempDir, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("provider");
    std::fs::write(&path, format!("#!/bin/sh\n{contents}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (directory, path)
}

#[tokio::test]
#[cfg(unix)]
async fn codex_probe_distinguishes_missing_from_failed_or_unknown_status() {
    use AgentAuthenticationPreparationState::{Error, Missing, Ready};
    for (contents, expected, diagnostic) in [
        ("echo 'Not logged in' >&2; exit 1", Missing, None),
        (
            "echo 'Error checking login status: storage unavailable' >&2; exit 1",
            Error,
            Some("storage unavailable"),
        ),
        ("exit 1", Error, Some("no output")),
        (
            "echo 'unexpected status' >&2; exit 0",
            Error,
            Some("unexpected status"),
        ),
        ("echo 'Logged in using ChatGPT' >&2; exit 0", Ready, None),
    ] {
        let (_directory, path) = script(contents);
        let result = account_authentication_status("codex", &path, None)
            .await
            .unwrap();
        assert_eq!(result.state, expected);
        match diagnostic {
            Some(detail) => assert!(
                result
                    .diagnostic
                    .unwrap()
                    .as_error()
                    .to_string()
                    .contains(detail)
            ),
            None => assert!(result.diagnostic.is_none()),
        }
    }
    let error =
        account_authentication_status("codex", Path::new("/nonexistent/sdable-codex"), None)
            .await
            .unwrap();
    assert_eq!(error.state, Error);
    assert!(error.diagnostic.is_some());
}

#[tokio::test]
#[cfg(unix)]
async fn opencode_stored_credentials_are_not_a_login_fact() {
    for count in [0, 1] {
        let (_directory, path) = script(&format!("echo '{count} credentials'"));
        let result = account_authentication_status("opencode", &path, None)
            .await
            .unwrap();
        assert_eq!(result.state, AgentAuthenticationPreparationState::Unchecked);
        assert!(result.diagnostic.is_none());
    }
    let (_directory, path) = script("echo 'provider storage failed' >&2; exit 1");
    let result = account_authentication_status("opencode", &path, None)
        .await
        .unwrap();
    assert_eq!(result.state, AgentAuthenticationPreparationState::Error);
    assert!(result.diagnostic.is_some());
}
