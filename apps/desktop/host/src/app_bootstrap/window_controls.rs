use std::{ffi::c_void, sync::OnceLock};
use tauri::{Emitter, Listener, Manager};

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

unsafe extern "C" {
    fn sdable_window_controls(
        window: *mut c_void,
        width: f64,
        height: f64,
        notify: extern "C" fn(i32),
    );
}

extern "C" fn controls_changed(visible: i32) {
    if let Some(app) = APP.get() {
        let _ = app.emit_to(
            crate::MAIN_WINDOW_LABEL,
            "sdable-brand-controls-visible",
            visible != 0,
        );
    }
}

// Only the main webview has project branding. AppKit owns pointer tracking,
// including movement onto native buttons where the webview loses hover.
pub(super) fn install(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window(crate::MAIN_WINDOW_LABEL) else {
        return;
    };
    let _ = APP.set(app.clone());
    let target = window.clone();
    window.listen("sdable-project-brand", move |event| {
        let Ok([width, height]) = serde_json::from_str::<[u32; 2]>(event.payload()) else {
            return;
        };
        let main = target.clone();
        let _ = target.run_on_main_thread(move || {
            if let Ok(native) = main.ns_window() {
                // SAFETY: Tauri owns the NSWindow for this synchronous call on
                // the main thread. The bridge never retains the raw pointer.
                unsafe {
                    sdable_window_controls(
                        native,
                        width.min(240).into(),
                        height.min(96).into(),
                        controls_changed,
                    )
                };
            }
        });
    });
}
