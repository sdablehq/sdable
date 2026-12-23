use super::*;
use tauri::Manager;

pub(crate) fn install<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let host = app.clone();
    let diagnostics = app.clone();
    let owner: Arc<TaskSupervisor> = Arc::new_cyclic(|weak: &std::sync::Weak<TaskSupervisor>| {
        let weak = weak.clone();
        TaskSupervisor::new(
            tauri::async_runtime::handle().inner().clone(),
            move || {
                let queued = weak.clone();
                if let Err(error) = host.run_on_main_thread(move || {
                    if let Some(owner) = queued.upgrade() {
                        owner.poll();
                    }
                }) && let Some(owner) = weak.upgrade()
                {
                    owner.fail(supervision_failed(&format!(
                        "App result dispatcher unavailable: {error}"
                    )));
                }
            },
            move |error| report(&diagnostics, error),
        )
    });
    app.manage(owner);
}

pub(crate) fn supervisor<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<Arc<TaskSupervisor>, ScopedError> {
    app.try_state::<Arc<TaskSupervisor>>()
        .map(|owner| Arc::clone(owner.inner()))
        .ok_or_else(|| admission_failed("App task result receiver is not installed"))
}

pub(crate) fn report<R: tauri::Runtime>(app: &tauri::AppHandle<R>, error: ScopedError) {
    let _ = report_retained(app, error);
}

pub(crate) fn report_retained<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    error: ScopedError,
) -> ScopedError {
    report_component(app, "hostTasks", error)
}

pub(crate) fn report_component<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    component: &'static str,
    error: ScopedError,
) -> ScopedError {
    report_with_projection(app, component, error, |diagnostic| {
        crate::startup::emit_diagnostics_changed(
            app,
            (component != "hostTasks").then_some(diagnostic),
        )
        .map_err(ErrorInput::source)
    })
}

fn report_with_projection<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    component: &'static str,
    mut error: ScopedError,
    publish: impl FnOnce(&crate::startup::StartupDiagnostic) -> Result<(), ErrorInput>,
) -> ScopedError {
    if crate::control_plane::resource_closing::ResourceClosing::in_scoped(&error) {
        return error;
    }
    crate::runtime_log::host_diagnostics::record_component(&mut error, component);
    if crate::commands::agent_preparation::is_connection_error(&error) {
        return error;
    }
    if let Some(diagnostics) = app.try_state::<crate::startup::StartupDiagnostics>() {
        let projection = diagnostic(component, &error);
        diagnostics.append_host(projection.clone());
        let published = crate::response::unwind::sync(
            "hostDiagnosticProjection",
            std::panic::AssertUnwindSafe(|| publish(&projection)),
        )
        .and_then(|result| {
            result.map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
        });
        if let Err(handling) = published {
            error.handling_failed(handling);
            crate::runtime_log::host_diagnostics::record_component(&mut error, component);
            diagnostics.append_host(diagnostic(component, &error));
        }
    }
    error
}

fn diagnostic(component: &str, error: &ScopedError) -> crate::startup::StartupDiagnostic {
    let data = crate::response::failure_data(error);
    crate::startup::StartupDiagnostic {
        id: error.error_id().unwrap_or("hostTasks").to_owned(),
        code: error.code.get(),
        scenario: data
            .get("scenario")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("hostTaskSupervisionFailed")
            .to_owned(),
        component: component.into(),
        summary: crate::i18n::response_message(
            sdable_core::session_context::OutputLocale::EnUs,
            error.code.get(),
        )
        .into(),
        technical_detail: error.technical_detail.clone(),
        data,
    }
}

#[cfg(test)]
mod tests;
