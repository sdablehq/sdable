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

#[test]
fn review_accepts_and_round_trips_context_declarations() {
    let mut review = valid();
    review["documents"]["contexts"] = json!([{
        "context": "change-definition",
        "content": "name: 变更方案\nowns: plans\nboundary: reviewed here\n"
    }]);
    let bundle: DefinitionReviewBundle = serde_json::from_value(review).unwrap();
    assert_eq!(bundle.documents.contexts.len(), 1);
    assert_eq!(bundle.documents.contexts[0].context, "change-definition");
    validate_definition_review(&bundle).unwrap();
    let round_trip: DefinitionReviewBundle =
        serde_json::from_value(serde_json::to_value(&bundle).unwrap()).unwrap();
    assert_eq!(round_trip, bundle);
}

#[test]
fn legacy_documents_omit_contexts_and_keep_their_fingerprint() {
    let legacy: DefinitionDocuments = serde_json::from_value(json!({
        "proposal":"proposal","specs":[{"capability":"cap","content":"spec"}],
        "design":"design","tasks":"tasks"
    }))
    .unwrap();
    let encoded = serde_json::to_value(&legacy).unwrap();
    assert!(encoded.get("contexts").is_none(), "{encoded}");
    let mut explicit = legacy.clone();
    explicit.contexts = Vec::new();
    assert_eq!(
        crate::authority::definition_documents_fingerprint(&legacy),
        crate::authority::definition_documents_fingerprint(&explicit)
    );
    explicit.contexts.push(crate::authority::DefinitionContextDocument {
        context: "one".into(),
        content: "name: One\n".into(),
    });
    assert_ne!(
        crate::authority::definition_documents_fingerprint(&legacy),
        crate::authority::definition_documents_fingerprint(&explicit)
    );
}

#[test]
fn review_rejects_duplicate_or_invalid_context_ids() {
    let mut duplicate = valid();
    duplicate["documents"]["contexts"] = json!([
        {"context":"one","content":"name: One\n"},
        {"context":"one","content":"name: One\n"}
    ]);
    let bundle: DefinitionReviewBundle = serde_json::from_value(duplicate).unwrap();
    assert!(validate_definition_review(&bundle).is_err());

    for invalid in ["Upper", "with/slash", "", "-leading"] {
        let mut review = valid();
        review["documents"]["contexts"] =
            json!([{"context": invalid, "content": "name: X\n"}]);
        let bundle: DefinitionReviewBundle = serde_json::from_value(review).unwrap();
        assert!(validate_definition_review(&bundle).is_err(), "{invalid}");
    }
}

