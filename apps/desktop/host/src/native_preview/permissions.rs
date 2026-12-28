use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NativePermission {
    Accessibility,
    ScreenRecording,
}

impl NativePermission {
    #[cfg(target_os = "macos")]
    pub(crate) fn settings_command(self) -> Result<std::process::Command, ErrorInput> {
        let mut command = std::process::Command::new("/usr/bin/open");
        command.arg(self.settings_url());
        Ok(command)
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn settings_command(self) -> Result<std::process::Command, ErrorInput> {
        Err("System permission settings are unavailable on this host".into())
    }

    #[cfg(any(test, target_os = "macos"))]
    pub(crate) fn settings_url(self) -> &'static str {
        match self {
            Self::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::ScreenRecording => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn request_permission(permission: NativePermission) {
    use std::ffi::c_void;
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: *const c_void;
        fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: *const c_void;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            count: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        fn CFRelease(value: *const c_void);
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGRequestScreenCaptureAccess() -> bool;
    }
    unsafe {
        match permission {
            NativePermission::Accessibility => {
                let key = kAXTrustedCheckOptionPrompt;
                let value = kCFBooleanTrue;
                let options = CFDictionaryCreate(
                    std::ptr::null(),
                    &key,
                    &value,
                    1,
                    std::ptr::null(),
                    std::ptr::null(),
                );
                if !options.is_null() {
                    AXIsProcessTrustedWithOptions(options);
                    CFRelease(options);
                }
            }
            NativePermission::ScreenRecording => {
                CGRequestScreenCaptureAccess();
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn request_permission(_: NativePermission) {}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativePermissions {
    accessibility: bool,
    screen_recording: bool,
}

#[cfg(target_os = "macos")]
pub(crate) fn read_permissions() -> Result<NativePermissions, ErrorInput> {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    Ok(unsafe {
        NativePermissions {
            accessibility: AXIsProcessTrusted(),
            screen_recording: CGPreflightScreenCaptureAccess(),
        }
    })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn read_permissions() -> Result<NativePermissions, ErrorInput> {
    Err("Operating-system permissions are only available on macOS".into())
}

#[cfg(test)]
mod tests;

impl NativePermissions {
    pub(crate) fn checks(&self) -> Vec<sdable_core::checks::CheckItem> {
        vec![
            crate::check_projection::condition(
                "accessibility",
                "Accessibility",
                self.accessibility,
                "permissionRequired",
                "Accessibility permission has not been granted",
            ),
            crate::check_projection::condition(
                "screenRecording",
                "Screen recording",
                self.screen_recording,
                "permissionRequired",
                "Screen recording permission has not been granted",
            ),
        ]
    }
}
