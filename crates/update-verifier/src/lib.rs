//! Shared metadata checks for authenticated Tauri update signatures.
use base64::{Engine, engine::general_purpose::STANDARD};

/// Call after signature verification. This does not authenticate the payload.
pub fn verify_version(signature: &str, version: &str) -> Result<(), &'static str> {
    let decoded = STANDARD
        .decode(signature)
        .map_err(|_| "Invalid signed App metadata")?;
    let text = std::str::from_utf8(&decoded).map_err(|_| "Invalid signed App metadata")?;
    let Some(comment) = text
        .lines()
        .nth(2)
        .and_then(|s| s.strip_prefix("trusted comment: "))
    else {
        return Err("Missing signed App version");
    };
    let mut versions = comment
        .split('\t')
        .filter_map(|s| s.strip_prefix("version:"));
    if versions.next() != Some(version) || versions.next().is_some() {
        return Err("Signed App version differs from the update manifest");
    }
    Ok(())
}

#[test]
fn only_the_authenticated_comment_can_bind_the_release_version() {
    for (comment, valid) in [
        ("timestamp:1\tfile:Sdable.app.tar.gz\tversion:0.2.3", true),
        ("timestamp:1\tversion:0.2.2", false),
        ("version:0.2.3\tversion:0.2.2", false),
        ("timestamp:1", false),
    ] {
        let signature = STANDARD.encode(format!(
            "untrusted comment: version:0.2.3\nabc\ntrusted comment: {comment}\ndef\n"
        ));
        assert_eq!(verify_version(&signature, "0.2.3").is_ok(), valid);
    }
}
