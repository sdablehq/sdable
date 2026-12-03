use objc2::{class, msg_send, rc::autoreleasepool, runtime::AnyObject};
use sdable_core::error::ErrorInput;
use std::{
    ffi::{CStr, OsStr, c_char},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

pub(super) fn application_path() -> Result<PathBuf, ErrorInput> {
    autoreleasepool(|_| unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let identifier: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"com.openai.codex".as_ptr()];
        if workspace.is_null() || identifier.is_null() {
            return Err("macOS application discovery is unavailable".into());
        }
        let url: *mut AnyObject =
            msg_send![workspace, URLForApplicationWithBundleIdentifier: identifier];
        if url.is_null() {
            return Err("Codex App (com.openai.codex) is not registered on this Mac".into());
        }
        let path: *const c_char = msg_send![url, fileSystemRepresentation];
        if path.is_null() {
            return Err("Codex App has no filesystem application URL".into());
        }
        Ok(PathBuf::from(OsStr::from_bytes(
            CStr::from_ptr(path).to_bytes(),
        )))
    })
}
