#![cfg(test)]
use super::*;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Count {
    count: i64,
}

impl StructuredReply for Count {
    fn schema() -> Value {
        json!({"type":"object","properties":{"count":{"type":"integer"}},"required":["count"],"additionalProperties":false})
    }
}

#[test]
fn every_provider_routes_only_opted_in_requests() {
    let prompt = StructuredPrompt::new::<Count>("Count", &json!({"text":"sample"})).unwrap();
    assert!("ordinary".output_schema().is_none());
    assert_eq!(prompt.output_schema(), Some(&Count::schema()));
    for (id, mode) in [
        (AcpProviderId::Codex, OutputMode::ManagedAcp),
        (AcpProviderId::Claude, OutputMode::ManagedAcp),
        (AcpProviderId::Cursor, OutputMode::CursorSdk),
        (AcpProviderId::OpenCode, OutputMode::Prompt),
        (AcpProviderId::Custom, OutputMode::Prompt),
    ] {
        assert_eq!(provider_definition(id).output, mode);
        let body = prompt.content_blocks(id, &[], &[]).unwrap();
        let text = body[0]["text"].as_str().unwrap();
        assert!(text.contains("sample"));
        assert_eq!(
            text.contains(&Count::schema().to_string()),
            mode == OutputMode::Prompt
        );
    }
    assert_eq!(decode::<Count>(r#"{"count":2}"#).unwrap().count, 2);
    assert!(decode::<Count>(r#"{"count":"2"}"#).is_err());
    assert!(decode::<Count>(r#"{"count":1,"count":2}"#).is_err());
    assert!(decode::<Count>("explanation {}").is_err());
}
