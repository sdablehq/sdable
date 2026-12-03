#![cfg(test)]
use super::*;

#[test]
fn typed_catalog_preserves_wire_identity_and_duplicate_rejection() {
    let tool = agents::DynamicTool {
        name: agents::SdableTool::RequestForm.into(),
        effects: agents::ToolEffects::read_only(None),
        description: "fixture".into(),
        input_schema: json!({"type":"object"}),
        action_execution_id: None,
        handler: agents::tool_handler(|_| Ok(json!({}))),
    };
    let mut tools = vec![tool.clone()];
    attach_catalog(&mut tools).unwrap();
    assert_eq!(tools[1].name.as_str(), "sdable_list_capabilities");
    let result = (tools[1].handler)(json!({})).unwrap().data.unwrap();
    assert_eq!(result["capabilities"][0]["id"], "sdable_request_form");
    assert!(result["capabilities"][0].get("inputSchema").is_none());
    let detail = (tools[1].handler)(json!({"names":["sdable_request_form"]}))
        .unwrap()
        .data
        .unwrap();
    assert_eq!(detail["capabilities"][0]["inputSchema"], tool.input_schema);
    assert_eq!(
        detail["capabilities"][0]["annotations"],
        result["capabilities"][0]["annotations"]
    );
    for names in [
        json!([]),
        json!(["missing"]),
        json!(["sdable_request_form", "sdable_request_form"]),
        json!(vec!["x"; 17]),
    ] {
        assert!((tools[1].handler)(json!({"names":names})).unwrap().is_error);
    }
    assert!((tools[1].handler)(json!({"unexpected":true})).unwrap().is_error);
    assert!(attach_catalog(&mut vec![tool.clone(), tool]).is_err());
}

#[test]
fn exhaustive_interaction_decisions_preserve_validation() {
    let form = InteractionPayload::Form(
        serde_json::from_value(json!({
            "message":"Workers", "requestedSchema":{"type":"object","required":["workers"],
            "properties":{"workers":{"type":"integer","title":"Workers","minimum":1,"maximum":8}}}
        }))
        .unwrap(),
    );
    assert!(
        form.validate_response(&json!({"action":"accept","content":{"workers":3}}))
            .is_ok()
    );
    assert!(
        form.validate_response(&json!({"action":"accept","content":{"workers":0}}))
            .is_err()
    );
    assert!(
        form.validate_response(&json!({"action":"accept","content":null}))
            .is_err()
    );
    for payload in [
        form,
        InteractionPayload::Url(UrlArgs {
            message: "Review".into(),
            url: "https://example.com".into(),
        }),
    ] {
        for action in ["decline", "cancel"] {
            assert!(
                payload
                    .validate_response(&json!({"action":action,"content":null}))
                    .is_ok()
            );
            assert!(
                payload
                    .validate_response(&json!({"action":action,"content":{"workers":3}}))
                    .is_err()
            );
        }
        assert!(
            payload
                .validate_response(&json!({"action":"unknown","content":null}))
                .is_err()
        );
    }
}
