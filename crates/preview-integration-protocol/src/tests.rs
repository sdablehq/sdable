#![cfg(test)]
use super::*;
use serde_json::{Value, json};

#[test]
fn version_one_request_and_response_round_trip_without_field_changes() {
    let mut request =
        json!({"protocolVersion": 1, "projectRoot": "/demo", "workingDirectory": "."});
    let parsed: PreviewIntegrationRequest = serde_json::from_value(request.clone()).unwrap();
    assert_eq!(
        parsed.protocol_version,
        PREVIEW_INTEGRATION_PROTOCOL_VERSION
    );
    assert_eq!(serde_json::to_value(parsed).unwrap(), request);
    request["extra"] = Value::Null;
    assert!(serde_json::from_value::<PreviewIntegrationRequest>(request).is_err());

    let response = json!({
        "protocolVersion": 1,
        "plan": {
            "status": "ready", "revision": "rev", "additions": ["plugin"], "reason": null,
            "changes": [{"path": "lib.rs", "operation": "create", "patch": "+app"}]
        },
        "mutations": [{"path": "lib.rs", "before": null, "after": "app"}]
    });
    let parsed: PreviewIntegrationResponse = serde_json::from_value(response.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), response);
    for pointer in ["", "/plan", "/plan/changes/0", "/mutations/0"] {
        let mut invalid = response.clone();
        invalid.pointer_mut(pointer).unwrap()["extra"] = Value::Null;
        assert!(serde_json::from_value::<PreviewIntegrationResponse>(invalid).is_err());
    }
}
