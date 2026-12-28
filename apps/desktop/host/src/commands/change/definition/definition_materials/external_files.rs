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

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> sdable_core::authority::DefinitionFileDocument {
        sdable_core::authority::DefinitionFileDocument {
            path: path.into(),
            content: "content".into(),
        }
    }

    #[test]
    fn managed_paths_cannot_be_supplied_as_workflow_files() {
        for path in [
            ".openspec.yaml",
            "README.md",
            sdable_core::openspec::CHANGE_GOVERNANCE_FILE,
        ] {
            let documents = DefinitionDocuments {
                references: Vec::new(),
                proposal: String::new(),
                specs: Vec::new(),
                design: String::new(),
                tasks: String::new(),
                contexts: Vec::new(),
                files: vec![file(path)],
            };
            let error = validate_external_paths(&documents).unwrap_err();
            assert!(error.as_error().to_string().contains("managed"), "{path}");
        }
    }

    #[test]
    fn a_declared_spec_delta_with_an_invalid_capability_is_rejected() {
        let documents = DefinitionDocuments {
            references: Vec::new(),
            proposal: String::new(),
            specs: Vec::new(),
            design: String::new(),
            tasks: String::new(),
            contexts: Vec::new(),
            files: vec![file("specs/my reviews/spec.md")],
        };
        let error = validate_external_paths(&documents).unwrap_err();
        assert!(error.as_error().to_string().contains("Spec delta path"));
        let rejection = error
            .find_source::<sdable_core::error::OperationRejection>()
            .unwrap();
        assert_eq!(
            rejection.data.as_ref().unwrap()["issues"][0]["path"],
            "specs/my reviews/spec.md"
        );
        assert_eq!(
            DefinitionDocuments::spec_delta_capability("specs/admission/spec.md"),
            Some("admission")
        );
        assert_eq!(
            DefinitionDocuments::spec_delta_capability("specs/context/admission/spec.md"),
            Some("context/admission")
        );
        assert!(DefinitionDocuments::spec_delta_capability("specs/my reviews/spec.md").is_none());
        assert!(DefinitionDocuments::has_spec_delta_shape(
            "specs/my reviews/spec.md"
        ));
        assert!(!DefinitionDocuments::has_spec_delta_shape("review.md"));
    }
}
