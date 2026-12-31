use super::*;
use sha2::{Digest, Sha256};
use std::io::Read;
use tauri::{Emitter, Manager};

pub(super) const DIAGNOSTICS_CHANGED: &str = "sdable-host-diagnostics-changed";

pub(crate) fn emit_diagnostics_changed<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    diagnostic: Option<&StartupDiagnostic>,
) -> tauri::Result<()> {
    app.emit(DIAGNOSTICS_CHANGED, diagnostic)
}

pub(crate) fn install_host_diagnostics<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let result = (|| -> Result<(), ErrorInput> {
        let root = app.path().app_data_dir().map_err(ErrorInput::source)?;
        let mut binary = std::fs::File::open(std::env::current_exe()?)?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let count = binary.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        let build = format!("{} sha256:{:x}", env!("CARGO_PKG_VERSION"), hash.finalize());
        crate::runtime_log::host_diagnostics::install(root.join("diagnostics"), &build)?;
        crate::runtime_log::host_diagnostics::crashes::install(app).map_err(ErrorInput::source)
    })();
    if let Err(error) = result {
        crate::control_plane::task_supervisor::report(
            app,
            ErrorScope::named("startupInitializationFailed").capture(error),
        );
    }
}

pub(crate) fn diagnostic_snapshot(state: &StartupDiagnostics) -> Vec<StartupDiagnostic> {
    let mut diagnostics = state
        .snapshot()
        .into_iter()
        .map(|diagnostic| (diagnostic.id.clone(), diagnostic))
        .collect::<std::collections::BTreeMap<_, _>>();
    for diagnostic in crate::runtime_log::host_diagnostics::startup_diagnostics() {
        match diagnostics.entry(diagnostic.id.clone()) {
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                if let Some(attachment) = diagnostic.data.get("hostDiagnostic")
                    && let Some(current) = entry.get_mut().data.as_object_mut()
                {
                    current.insert("hostDiagnostic".into(), attachment.clone());
                }
            }
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(diagnostic);
            }
        }
    }
    diagnostics.into_values().collect()
}
