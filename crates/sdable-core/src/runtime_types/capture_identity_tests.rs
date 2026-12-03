#![cfg(test)]
use super::PreviewCapture;

#[test]
fn capture_requirement_keys_always_serialize_as_an_array() {
    for keys in [
        None,
        Some(serde_json::json!([])),
        Some(serde_json::json!(["b", "a"])),
    ] {
        let mut input = serde_json::json!({
            "id": "capture", "route": "/", "filePath": "/capture.png", "createdAtMs": 1
        });
        if let Some(value) = &keys {
            input["requirementKeys"] = value.clone();
        }
        let capture: PreviewCapture = serde_json::from_value(input).unwrap();
        let output = serde_json::to_value(&capture).unwrap();
        assert_eq!(
            output.get("requirementKeys"),
            Some(&keys.unwrap_or(serde_json::json!([])))
        );
        assert_eq!(
            serde_json::from_value::<PreviewCapture>(output).unwrap(),
            capture
        );
    }
}

#[test]
fn capture_source_turn_round_trips_without_attributing_legacy_observations() {
    let legacy = serde_json::json!({
        "id": "capture", "route": "/", "filePath": "/capture.png", "createdAtMs": 1
    });
    let capture: PreviewCapture = serde_json::from_value(legacy.clone()).unwrap();
    assert!(capture.source_turn_id.is_none());
    assert!(capture.webview_window_state.is_none());
    let mut sourced = legacy;
    sourced["sourceTurnId"] = serde_json::json!("turn:agent");
    sourced["webviewWindowState"] =
        serde_json::json!({"label":"main","isFullscreen":false,"observedAtMs":2});
    let capture: PreviewCapture = serde_json::from_value(sourced).unwrap();
    assert_eq!(
        capture.source_turn_id.as_ref().unwrap().as_str(),
        "turn:agent"
    );
    let restored: PreviewCapture =
        serde_json::from_str(&serde_json::to_string(&capture).unwrap()).unwrap();
    assert_eq!(capture, restored);
    let window = restored.webview_window_state.unwrap();
    assert!(!window.is_fullscreen);
    assert!(window.runtime_identity.is_none());
}
