#[cfg(all(debug_assertions, feature = "desktop-automation"))]
#[path = "automation.rs"]
mod automation;

#[cfg(all(debug_assertions, feature = "desktop-automation"))]
fn managed_window_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    use tauri::Manager as _;

    let window_title = std::env::var("SDABLE_PREVIEW_WINDOW_TITLE")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let ready_title = window_title.clone();
    tauri::plugin::Builder::new("sdable-preview-window")
        .on_webview_ready(move |webview| {
            if let Some(title) = ready_title.as_deref() {
                let title = if webview.label() == "main" {
                    title.to_string()
                } else {
                    format!("{title} · {}", webview.label())
                };
                let _ = webview.window().set_title(&title);
            }
        })
        .on_event(move |app, event| {
            if window_title.is_some()
                && let tauri::RunEvent::WindowEvent { label, event, .. } = event
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.hide();
                }
            }
        })
        .build()
}

#[cfg(all(debug_assertions, feature = "desktop-automation"))]
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    automation::configure(builder).plugin(managed_window_plugin())
}

#[cfg(not(all(debug_assertions, feature = "desktop-automation")))]
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
}
