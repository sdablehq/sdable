#![cfg(test)]
use super::PreviewComputerObservation;
#[test]
fn native_capture_requires_target_but_not_optional_application_diagnostics() {
    let mut value = serde_json::json!({"outputPath":"/capture.png","url":"tauri://pid/42/window/2","revision":1,
        "targetObservation":{"windowId":2,"pid":42,"instanceKey":"attempt::tauri","startedAt":"start",
        "supervisorPid":40,"supervisorStartedAt":"start","executablePath":"/app","observedAtMs":1},
        "windowStateError":"application diagnostics unavailable"});
    let observation: PreviewComputerObservation = serde_json::from_value(value.clone()).unwrap();
    observation.require_target("attempt::tauri").unwrap();
    assert!(observation.webview_window_state.is_none());
    assert!(observation.require_target("other::tauri").is_err());
    value["targetObservation"]["pid"] = 43.into();
    assert!(serde_json::from_value::<PreviewComputerObservation>(value)
        .unwrap()
        .require_target("attempt::tauri")
        .is_err());
}
