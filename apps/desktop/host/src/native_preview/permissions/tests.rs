#![cfg(test)]
use super::*;
#[test]
fn permission_payload_preserves_independent_grants() {
    assert_eq!(
        serde_json::to_value(NativePermissions {
            accessibility: true,
            screen_recording: false
        })
        .unwrap(),
        serde_json::json!({"accessibility":true,"screenRecording":false})
    );
    assert!(serde_json::from_str::<NativePermission>("\"capture\"").is_err());
    assert!(
        NativePermission::Accessibility
            .settings_url()
            .ends_with("Privacy_Accessibility")
    );
    assert!(
        NativePermission::ScreenRecording
            .settings_url()
            .ends_with("Privacy_ScreenCapture")
    );
}
