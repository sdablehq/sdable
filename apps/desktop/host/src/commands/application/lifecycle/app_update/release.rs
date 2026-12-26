use super::{AppUpdate, ErrorInput, ErrorScope, record_failure};
use std::{fs, io::Write};
use tauri::Manager;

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
        return Err("Sdable executable missing. Reinstall from the official installer.".into());
    }
    Ok(())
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
                    "Expected Sdable {expected}, running {}. Check for updates or reinstall the official installer.",
                    app.package_info().version
                )),
            );
        }
    }
}
