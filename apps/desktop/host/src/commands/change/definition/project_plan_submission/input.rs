use super::{DocumentsWorkflow, ProjectPlanVersion};

pub(super) fn replay_workflow(version: &ProjectPlanVersion) -> DocumentsWorkflow {
    match &version.schema_binding {
        Some(binding) => DocumentsWorkflow::from_schema(&binding.schema),
        None if version.review.documents.uses_files() => DocumentsWorkflow::External,
        None => DocumentsWorkflow::Sdable,
    }
}
