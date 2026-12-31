mod host_diagnostics;
pub(crate) use host_diagnostics::{
    diagnostic_snapshot, emit_diagnostics_changed, install_host_diagnostics,
};

use sdable_core::error::{ErrorInput, ErrorScope};
use serde::Serialize;
use serde_json::Value;
use std::{any::Any, panic::AssertUnwindSafe, sync::Mutex};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupDiagnostic {
    pub id: String,
    pub code: u32,
    pub scenario: String,
    pub component: String,
    pub summary: String,
    pub technical_detail: String,
    pub data: Value,
}

fn panic_detail(payload: Box<dyn Any + Send>) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic payload".to_string())
}

pub fn push_diagnostic(
    diagnostics: &mut Vec<StartupDiagnostic>,
    component: &str,
    summary: impl Into<String>,
    failure: impl Into<ErrorInput>,
    scope: ErrorScope,
) {
    let error = scope.capture(failure);
    let data = error.diagnostic_data();
    let scenario = data
        .get("scenario")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| scope.descriptor().scenario.clone());
    diagnostics.push(StartupDiagnostic {
        id: format!("startup:{component}"),
        code: error.code.get(),
        scenario,
        component: component.to_string(),
        summary: summary.into(),
        technical_detail: error.technical_detail.clone(),
        data,
    });
}

pub fn load_or_default<T, E>(
    diagnostics: &mut Vec<StartupDiagnostic>,
    component: &str,
    load: impl FnOnce() -> Result<T, E>,
) -> T
where
    T: Default,
    E: Into<ErrorInput>,
{
    match std::panic::catch_unwind(AssertUnwindSafe(load)) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => {
            push_diagnostic(
                diagnostics,
                component,
                format!("{component} could not be loaded"),
                error,
                ErrorScope::named("startupLoadFailed"),
            );
            T::default()
        }
        Err(payload) => {
            push_diagnostic(
                diagnostics,
                component,
                format!("{component} panicked while loading"),
                ErrorInput::message(panic_detail(payload)),
                ErrorScope::named("startupPanicked"),
            );
            T::default()
        }
    }
}

pub fn capture_result<E>(
    diagnostics: &mut Vec<StartupDiagnostic>,
    component: &str,
    operation: &str,
    action: impl FnOnce() -> Result<(), E>,
) where
    E: Into<ErrorInput>,
{
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.component == component)
    {
        return;
    }
    match std::panic::catch_unwind(AssertUnwindSafe(action)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => push_diagnostic(
            diagnostics,
            component,
            format!("{component} could not complete startup {operation}"),
            error,
            ErrorScope::named("startupOperationFailed"),
        ),
        Err(payload) => push_diagnostic(
            diagnostics,
            component,
            format!("{component} panicked during startup {operation}"),
            ErrorInput::message(panic_detail(payload)),
            ErrorScope::named("startupPanicked"),
        ),
    }
}

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct StartupDiagnostics(Mutex<DiagnosticCollection>);

#[derive(Default)]
struct DiagnosticCollection {
    preparation: Vec<StartupDiagnostic>,
    host: std::collections::VecDeque<StartupDiagnostic>,
}

impl StartupDiagnostics {
    pub(crate) fn replace_preparation<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        diagnostics: Vec<StartupDiagnostic>,
    ) {
        self.update_preparation(app, |current| {
            let changed = !current.is_empty() || !diagnostics.is_empty();
            *current = diagnostics;
            changed
        });
    }

    pub(crate) fn append_preparation<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        diagnostics: Vec<StartupDiagnostic>,
    ) {
        if !diagnostics.is_empty() {
            self.update_preparation(app, |current| {
                current.extend(diagnostics);
                true
            });
        }
    }

    fn update_preparation<R: tauri::Runtime>(
        &self,
        app: &tauri::AppHandle<R>,
        update: impl FnOnce(&mut Vec<StartupDiagnostic>) -> bool,
    ) {
        let changed = self
            .0
            .lock()
            .is_ok_and(|mut current| update(&mut current.preparation));
        if changed {
            let published = crate::response::unwind::sync(
                "hostDiagnosticProjection",
                std::panic::AssertUnwindSafe(|| emit_diagnostics_changed(app, None)),
            )
            .and_then(|result| {
                result.map_err(|error| ErrorScope::named("errorHandlingFailed").source(error))
            });
            if let Err(mut error) = published {
                crate::runtime_log::host_diagnostics::record(&mut error);
            }
        }
    }

    pub fn snapshot(&self) -> Vec<StartupDiagnostic> {
        self.0
            .lock()
            .map(|current| {
                current
                    .preparation
                    .iter()
                    .chain(current.host.iter())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn append_host(&self, diagnostic: StartupDiagnostic) {
        if let Ok(mut current) = self.0.lock() {
            current.host.push_back(diagnostic);
            while current.host.len() > 128 {
                current.host.pop_front();
            }
        }
    }
}

pub fn initialize<T, E: Into<ErrorInput>>(
    diagnostics: &mut Vec<StartupDiagnostic>,
    initialize: impl FnOnce(&mut Vec<StartupDiagnostic>) -> Result<T, E>,
) -> Result<T, crate::response::AppError> {
    match std::panic::catch_unwind(AssertUnwindSafe(|| initialize(diagnostics))) {
        Ok(Ok(state)) => Ok(state),
        Ok(Err(error)) => {
            let error = ErrorScope::named("startupInitializationFailed").capture(error);
            push_diagnostic(
                diagnostics,
                "host",
                "Sdable could not initialize its business state",
                error.clone(),
                ErrorScope::named("startupInitializationFailed"),
            );
            Err(error)
        }
        Err(payload) => {
            let error = ErrorScope::named("startupPanicked").message(panic_detail(payload));
            push_diagnostic(
                diagnostics,
                "host",
                "Sdable initialization panicked",
                error.clone(),
                ErrorScope::named("startupPanicked"),
            );
            Err(error)
        }
    }
}

pub fn command_allowed(initialized: bool, command: &str) -> bool {
    initialized
        || matches!(
            command,
            "get_startup_diagnostics"
                | "read_host_diagnostics"
                | "read_operation_trace"
                | "record_page_trace"
                | "reveal_operation_trace"
                | "inspect_storage_status"
                | "inspect_runtime_storage"
                | "get_startup_preparation"
                | "retry_startup_preparation"
                | "request_preparation_exit"
                | "get_app_exit_request"
                | "resolve_app_exit"
                | "force_quit_app"
        )
}

#[cfg(test)]
mod initialization_tests;
