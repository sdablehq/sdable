use sdable_core::authority::DefinitionDocuments;
use sdable_core::error::ErrorInput;

const RESERVED_PATHS: [&str; 3] = [
    ".openspec.yaml",
    "README.md",
    sdable_core::openspec::CHANGE_GOVERNANCE_FILE,
];

pub(super) fn validate_external_paths(documents: &DefinitionDocuments) -> Result<(), ErrorInput> {
    for file in &documents.files {
        let path = file.path.trim();
        if RESERVED_PATHS.contains(&path) {
            return Err(super::super::definition_validation::rejection_at(
                path,
                "This path is managed by the Change archive and cannot be supplied as a workflow file",
            ));
        }
        if DefinitionDocuments::has_spec_delta_shape(path)
            && DefinitionDocuments::spec_delta_capability(path).is_none()
        {
            return Err(super::super::definition_validation::rejection_at(
                path,
                "A Spec delta path must be specs/<capability>/spec.md; capability segments accept letters, digits, '-' and '_'",
            ));
        }
    }
    Ok(())
}
