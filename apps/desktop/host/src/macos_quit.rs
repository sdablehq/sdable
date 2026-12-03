
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};
use sdable_core::error::ErrorInput;
use std::sync::OnceLock;

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

unsafe extern "C-unwind" fn should_terminate(
    _delegate: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> usize {
    if let Some(app) = APP.get() {
        app.exit(0);
    }
    0
}

pub(crate) fn install(app: tauri::AppHandle) -> Result<(), ErrorInput> {
    let ns_app: *mut AnyObject = unsafe { msg_send![class!(NSApplication), sharedApplication] };
    if ns_app.is_null() {
        return Err("AppKit application is unavailable for exit coordination".into());
    }
    let delegate: *mut AnyObject = unsafe { msg_send![ns_app, delegate] };
    if delegate.is_null() {
        return Err("AppKit delegate is unavailable for exit coordination".into());
    }
    let class = unsafe { objc2::ffi::object_getClass(delegate) };
    let selector = sel!(applicationShouldTerminate:);
    if !unsafe { objc2::ffi::class_getInstanceMethod(class, selector) }.is_null() {
        return Err("AppKit delegate already owns applicationShouldTerminate:".into());
    }
    APP.set(app)
        .map_err(|_| "AppKit exit coordination is already installed")?;
    let imp: Imp = unsafe { std::mem::transmute(should_terminate as *const ()) };
    let installed =
        unsafe { objc2::ffi::class_addMethod(class.cast_mut(), selector, imp, c"Q@:@".as_ptr()) };
    if !installed.as_bool() {
        return Err("Could not install AppKit exit coordination".into());
    }
    Ok(())
}
