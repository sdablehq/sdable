use super::{AppUpdate, ErrorInput, ErrorScope, record_failure};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, io::Write};
use tauri::Manager;

pub(super) fn verify_version(signature: &str, version: &str) -> Result<(), ErrorInput> {
    let decoded = STANDARD.decode(signature).map_err(ErrorInput::source)?;
    let text = std::str::from_utf8(&decoded).map_err(ErrorInput::source)?;
    let Some(comment) = text
        .lines()
        .nth(2)
        .and_then(|s| s.strip_prefix("trusted comment: "))
    else {
        return Err("Missing signed App version".into());
    };
    let mut versions = comment
        .split('\t')
        .filter_map(|s| s.strip_prefix("version:"));
    if versions.next() != Some(version) || versions.next().is_some() {
        return Err("Signed App version differs from the update manifest".into());
    }
    Ok(())
}

const RECEIPT: &str = "pending-app-update-version";

pub(super) fn remember(app: &tauri::AppHandle, version: &str) -> Result<(), ErrorInput> {
    let dir = app.path().app_cache_dir().map_err(ErrorInput::source)?;
    fs::create_dir_all(&dir).map_err(ErrorInput::source)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(ErrorInput::source)?;
    file.write_all(version.as_bytes())
        .map_err(ErrorInput::source)?;
    file.as_file().sync_all().map_err(ErrorInput::source)?;
    file.persist(dir.join(RECEIPT))
        .map_err(|error| ErrorInput::source(error.error))?;
    Ok(())
}

// An interrupted update is diagnostic only. External installs have no receipt
// and always go through the same startup storage preparation.
pub(super) fn previous_target(app: &tauri::AppHandle) -> Option<String> {
    let path = app.path().app_cache_dir().ok()?.join(RECEIPT);
    let version = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(path);
    semver::Version::parse(&version).ok().map(|v| v.to_string())
}

pub(super) fn require_executable() -> Result<(), ErrorInput> {
    if !std::env::current_exe()
        .map_err(ErrorInput::source)?
        .is_file()
    {
        return Err("Sdable executable missing. Reinstall from the official DMG.".into());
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

impl AppUpdate {
    pub(crate) fn observe_restart(&self, app: &tauri::AppHandle) {
        if let Some(expected) = previous_target(app)
            && expected != app.package_info().version.to_string()
            && let Ok(mut status) = self.status.lock()
        {
            let _ = record_failure(
                &mut status.error,
                ErrorScope::named("install_app_update"),
                ErrorInput::message(format!(
                    "Expected Sdable {expected}, running {}. Check for updates or reinstall the official DMG.",
                    app.package_info().version
                )),
            );
        }
    }
}
