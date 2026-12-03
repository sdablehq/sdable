#![cfg(test)]
use super::*;
use serde_json::json;

fn valid() -> serde_json::Value {
    json!({"version":1,"locale":"zh-CN","description":"intent",
        "documents":{"proposal":"proposal","specs":[{"capability":"cap","content":"spec"}],
                     "design":"design","tasks":"tasks"}})
}

#[test]
fn review_rejects_unknown_nested_document_fields() {
    let mut document = valid();
    document["documents"]["unknown"] = json!(1);
    assert!(serde_json::from_value::<DefinitionReviewBundle>(document).is_err());
    let mut spec = valid();
    spec["documents"]["specs"][0]["unknown"] = json!(1);
    assert!(serde_json::from_value::<DefinitionReviewBundle>(spec).is_err());
    let mut top = valid();
    top["unknown"] = json!(1);
    assert!(serde_json::from_value::<DefinitionReviewBundle>(top).is_err());
}

#[test]
fn review_uses_shared_authority_document_structure() {
    let bundle: DefinitionReviewBundle = serde_json::from_value(valid()).unwrap();
    assert_eq!(bundle.documents.specs[0].capability, "cap");
}
