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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tauri::Listener;

    #[test]
    fn preparation_diagnostics_are_readable_when_the_change_event_arrives() {
        let app = tauri::test::mock_builder()
            .manage(StartupDiagnostics::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let state = app.state::<StartupDiagnostics>();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let listener = app.listen(DIAGNOSTICS_CHANGED, {
            let observed = Arc::clone(&observed);
            let app = app.handle().clone();
            move |_| {
                let ids: Vec<_> = app
                    .state::<StartupDiagnostics>()
                    .snapshot()
                    .into_iter()
                    .map(|diagnostic| diagnostic.data["errorId"].clone())
                    .collect();
                observed.lock().unwrap().push(ids);
            }
        });
        let failure = |component| {
            let mut diagnostics = Vec::new();
            capture_result(&mut diagnostics, component, "start", || {
                Err(ErrorScope::named("startupOperationFailed").message("fixture startup failure"))
            });
            diagnostics
        };

        assert!(state.snapshot().is_empty());
        let preparing = failure("preview-bundles");
        let preparing_id = preparing[0].data["errorId"].clone();
        state.replace_preparation(app.handle(), preparing);
        let running = failure("post-ready-recovery");
        let running_id = running[0].data["errorId"].clone();
        state.append_preparation(app.handle(), running);
        state.append_preparation(app.handle(), Vec::new());
        state.replace_preparation(app.handle(), Vec::new());
        app.unlisten(listener);

        assert_eq!(
            *observed.lock().unwrap(),
            vec![
                vec![preparing_id.clone()],
                vec![preparing_id, running_id],
                Vec::new()
            ]
        );
    }

    #[test]
    fn current_memory_failure_survives_unavailable_local_diagnostics() {
        let app = tauri::test::mock_builder()
            .manage(StartupDiagnostics::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let state = app.state::<StartupDiagnostics>();
        let mut failure =
            ErrorScope::named("projectPreparation").message("current recovery failed");
        let id = failure.error_id().unwrap().to_owned();
        crate::runtime_log::host_diagnostics::record(&mut failure);
        let mut current = Vec::new();
        push_diagnostic(
            &mut current,
            "recovery",
            "Current recovery failed",
            failure,
            ErrorScope::named("startupInitializationFailed"),
        );
        state.replace_preparation(app.handle(), current);
        let first = diagnostic_snapshot(&state);
        let next = diagnostic_snapshot(&state);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].data["errorId"], id);
        assert_eq!(next[0].data, first[0].data);
        assert_eq!(first[0].scenario, "projectPreparation");
    }
}
