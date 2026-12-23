use super::{DocumentsWorkflow, ProjectPlanVersion};

pub(super) fn replay_workflow(version: &ProjectPlanVersion) -> DocumentsWorkflow {
    match &version.schema_binding {
        Some(binding) => DocumentsWorkflow::from_schema(&binding.schema),
        None if version.review.documents.uses_files() => DocumentsWorkflow::External,
        None => DocumentsWorkflow::Sdable,
    }
}

pub(super) fn delivery_schema() -> serde_json::Value {
    use serde_json::json;
    let text = json!({"type":"string","minLength":1});
    let list = json!({"type":"array","items":text});
    let original = json!({"type":"object","additionalProperties":false,
        "required":["version","manifest"],"properties":{"space":text,"version":text,"manifest":text}});
    let requirement = json!({"type":"object","additionalProperties":false,"required":["key","content"],
        "properties":{"key":text,"content":text,"scenarios":list,"versions":list}});
    let revision = json!({"type":"object","additionalProperties":false,"required":["kind","text"],
        "properties":{"kind":{"type":"string","enum":["proposed","markdown"]},"text":text,"path":text,"original":text}});
    json!({"type":"object","additionalProperties":false,"required":["plan"],
        "description":"Describe the plan and the outcomes owned by this Change. Cover changed behaviour, state transitions, and important exceptions. Prefer reproducible checks. Keep experience requirements even when they need human Preview. Keep keys stable across edits. Reference each extracted original by version and manifest from the project catalog. Space is optional and does not grant adoption. Link each final original to its specific requirements via versions. A reference alone never makes an entire design a requirement. Include a copyable revision for product semantics. For markdown include the exact committed original text and relative path. Omit documents only for independent plans without a configured spec workflow.",
        "properties":{"plan":text,"requirements":{"type":"array","maxItems":256,"items":requirement},
        "materials":{"type":"array","maxItems":64,"items":original},"revision":revision}})
}

#[test]
fn delivery_material_identity_does_not_require_a_space() {
    let item = &delivery_schema()["properties"]["materials"]["items"];
    assert_eq!(item["required"], serde_json::json!(["version", "manifest"]));
    assert_eq!(item["properties"]["space"]["type"], "string");
    let input = serde_json::json!({"version":"v", "manifest":"digest"});
    let original: sdable_core::authority::delivery::Original =
        serde_json::from_value(input.clone()).unwrap();
    assert_eq!(serde_json::to_value(original).unwrap(), input);
}
