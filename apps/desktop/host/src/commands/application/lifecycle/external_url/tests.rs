#![cfg(test)]
use super::*;
#[test]
fn only_absolute_web_urls_without_credentials_reach_the_launcher() {
    for url in [
        "https://example.com/path?q=1#section",
        "http://localhost:1420",
    ] {
        assert!(validate(url).is_ok());
    }
    for url in [
        "/relative",
        "#section",
        "javascript:alert(1)",
        "file:///tmp/a",
        "mailto:a@b.com",
        "https://user:pass@example.com",
        "--help",
    ] {
        assert!(validate(url).is_err(), "{url}");
    }
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Standalone synchronous IPC fixture drives the production async URL command; invalid URLs must be rejected before any browser launch"
)]
fn async_external_url_command_rejects_invalid_material_before_launch() {
    tauri::async_runtime::block_on(async {
        let failure = open_external_url("file:///private/fixture".into())
            .await
            .unwrap_err();
        assert!(
            failure
                .failure()
                .technical_detail
                .contains("Only HTTP and HTTPS")
        );
        let error = open("https://user:secret@example.com").await.unwrap_err();
        assert!(error.as_error().to_string().contains("without credentials"));
    });
}
