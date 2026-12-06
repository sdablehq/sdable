#![cfg(test)]
use super::*;

#[test]
fn proposed_description_preserves_identity_while_ordinary_generation_preserves_intent() {
    let review = DefinitionReviewBundle {
        version: 1,
        locale: "zh-CN".into(),
        title: None,
        destination_ref: None,
        description: "拟议目标".into(),
        documents: DefinitionDocuments {
            contexts: Vec::new(),
            proposal: "proposal".into(),
            design: "design".into(),
            tasks: "tasks".into(),
            specs: vec![],
        },
        schema_binding: None,
    };
    validate_definition_review(&review).unwrap();
    review.validate_existing_identity().unwrap();
    assert!(review.validate_existing_intent("当前目标").is_err());
    review.validate_existing_intent("拟议目标").unwrap();
    for field in ["title", "destinationRef"] {
        let mut input = serde_json::to_value(&review).unwrap();
        input[field] = "other".into();
        let input: DefinitionReviewBundle = serde_json::from_value(input).unwrap();
        assert!(input.validate_existing_identity().is_err());
        assert!(input.validate_existing_intent("拟议目标").is_err());
    }
    for field in ["story", "contract"] {
        let mut input = serde_json::to_value(&review).unwrap();
        input[field] = "legacy".into();
        assert!(serde_json::from_value::<DefinitionReviewBundle>(input).is_err());
    }
}
