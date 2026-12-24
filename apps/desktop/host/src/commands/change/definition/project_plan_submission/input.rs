use super::{DocumentsWorkflow, ProjectPlanVersion};

pub(super) fn replay_workflow(version: &ProjectPlanVersion) -> DocumentsWorkflow {
    match &version.schema_binding {
        Some(binding) => DocumentsWorkflow::from_schema(&binding.schema),
        None if version.review.documents.uses_files() => DocumentsWorkflow::External,
        None => DocumentsWorkflow::Sdable,
    }
}

#[test]
fn original_identity_does_not_require_a_space() {
    let input = serde_json::json!({"version":"v", "manifest":"digest"});
    let original: sdable_core::authority::references::Original =
        serde_json::from_value(input.clone()).unwrap();
    assert_eq!(serde_json::to_value(original).unwrap(), input);
}
