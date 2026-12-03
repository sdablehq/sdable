#![cfg(test)]
use super::*;
use serde_json::json;

#[test]
fn normalizes_load_and_resume_without_making_either_provider_vocabulary_canonical() {
    let cursor = AcpNegotiatedCapabilities::from_initialize(&json!({
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": { "image": true }
        }
    }));
    assert_eq!(cursor.restore, Some(AcpSessionRestoreMethod::Load));
    assert!(cursor.prompt_image);

    let codex = AcpNegotiatedCapabilities::from_initialize(&json!({
        "agentCapabilities": {
            "sessionCapabilities": { "resume": {}, "close": {} }
        }
    }));
    assert_eq!(codex.restore, Some(AcpSessionRestoreMethod::Resume));
    assert!(codex.close_session);
}

#[test]
fn resolves_standard_session_config_categories_without_provider_ids() {
    let result = json!({
        "configOptions": [{
            "id": "provider-model-id",
            "category": "model",
            "type": "select",
            "options": [{ "value": "model-a", "name": "Model A" }]
        }]
    });
    let option = acp_config_option(
        &result,
        AcpSessionConfigCategory::Model,
        "provider-model-id",
    )
    .expect("model config option");
    assert_eq!(
        validate_acp_config_value(option, &Value::String("model-a".to_string())).unwrap(),
        "provider-model-id"
    );
    assert!(validate_acp_config_value(option, &Value::String("model-b".to_string())).is_err());

    let without_category = json!({
        "configOptions": [{
            "id": "provider-model-id",
            "type": "select",
            "options": [{ "value": "model-a", "name": "Model A" }]
        }]
    });
    assert!(
        acp_config_option(
            &without_category,
            AcpSessionConfigCategory::Model,
            "provider-model-id"
        )
        .is_some()
    );

    let shared_category = json!({
        "configOptions": [
            {
                "id": "fast-mode",
                "category": "model_config",
                "type": "boolean",
                "currentValue": false
            },
            {
                "id": "verbosity",
                "category": "model_config",
                "type": "select",
                "currentValue": "normal",
                "options": [{ "value": "normal", "name": "Normal" }]
            }
        ]
    });
    assert_eq!(
        acp_config_option(
            &shared_category,
            AcpSessionConfigCategory::ModelConfig,
            "verbosity"
        )
        .and_then(|option| option.get("id"))
        .and_then(Value::as_str),
        Some("verbosity")
    );
    assert!(
        acp_config_option(
            &shared_category,
            AcpSessionConfigCategory::ModelConfig,
            "unknown"
        )
        .is_none()
    );
}

#[test]
fn validates_boolean_config_options_without_flattening_them_to_strings() {
    let option = serde_json::json!({
        "id": "fast",
        "category": "model_config",
        "type": "boolean",
        "currentValue": false
    });
    assert_eq!(
        validate_acp_config_value(&option, &Value::Bool(true)).unwrap(),
        "fast"
    );
    assert!(validate_acp_config_value(&option, &Value::String("on".to_string())).is_err());
    assert_eq!(
        acp_config_request_params("session:test", &option, Value::Bool(true)).unwrap(),
        json!({
            "sessionId": "session:test",
            "configId": "fast",
            "type": "boolean",
            "value": true
        })
    );
}

#[test]
fn preserves_protocol_v1_select_and_boolean_request_shapes() {
    let select = json!({
        "id": "model",
        "category": "model",
        "type": "select",
        "currentValue": "model-a",
        "options": [{ "value": "model-a", "name": "Model A" }]
    });
    assert_eq!(
        acp_config_request_params(
            "session:test",
            &select,
            Value::String("model-a".to_string())
        )
        .unwrap(),
        json!({
            "sessionId": "session:test",
            "configId": "model",
            "value": "model-a"
        })
    );

    let malformed = json!({
        "id": "future",
        "category": "model_config",
        "type": "custom",
        "options": [{ "value": "enabled", "name": "Enabled" }]
    });
    assert!(
        acp_config_request_params(
            "session:test",
            &malformed,
            Value::String("enabled".to_string())
        )
        .expect_err("unknown config type must fail closed")
        .as_error()
        .to_string()
        .contains("unsupported type custom")
    );
}
