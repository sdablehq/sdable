use sdable_core::authority::DefinitionDocuments;
use sdable_core::error::ErrorInput;
use sdable_core::openspec::SchemaArtifact;

const RESERVED_PATHS: [&str; 3] = [
    ".openspec.yaml",
    "README.md",
    sdable_core::openspec::CHANGE_GOVERNANCE_FILE,
];

fn has_pattern_meta(value: &str) -> bool {
    value.contains(['*', '?', '[', ']', '{', '}'])
}

fn required_pattern(artifact: &SchemaArtifact) -> Option<&str> {
    let generates = artifact.generates.trim();
    (!has_pattern_meta(generates) && !generates.ends_with('/')).then_some(generates)
}

fn expand_braces(pattern: &str) -> Vec<String> {
    let Some(open) = pattern.find('{') else {
        return vec![pattern.to_owned()];
    };
    let Some(close_offset) = pattern[open + 1..].find('}') else {
        return vec![pattern.to_owned()];
    };
    let close = open + 1 + close_offset;
    let body = &pattern[open + 1..close];
    if body.contains(['{', '}']) {
        return vec![pattern.to_owned()];
    }
    let prefix = &pattern[..open];
    let suffix = &pattern[close + 1..];
    body.split(',')
        .flat_map(|option| expand_braces(&format!("{prefix}{option}{suffix}")))
        .collect()
}

fn segment_matches(pattern: &str, value: &str) -> bool {
    let pattern = pattern.as_bytes();
    let value = value.as_bytes();
    let (mut pattern_index, mut value_index) = (0, 0);
    let (mut star, mut star_value) = (None, 0);
    while value_index < value.len() {
        if pattern_index < pattern.len()
            && (pattern[pattern_index] == value[value_index] || pattern[pattern_index] == b'?')
        {
            pattern_index += 1;
            value_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
            star = Some(pattern_index);
            star_value = value_index;
            pattern_index += 1;
        } else if let Some(star) = star {
            pattern_index = star + 1;
            star_value += 1;
            value_index = star_value;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

fn pattern_matches(pattern: &str, path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.split('/').any(|part| part == "..") {
        return false;
    }
    expand_braces(pattern.trim())
        .iter()
        .any(|pattern| match_segments(pattern, path))
}

fn match_segments(pattern: &str, path: &str) -> bool {
    fn walk(pattern: &[&str], path: &[&str]) -> bool {
        match pattern.split_first() {
            None => path.is_empty(),
            Some((&"**", rest)) => {
                walk(rest, path) || (!path.is_empty() && walk(pattern, &path[1..]))
            }
            Some((segment, rest)) => path.split_first().is_some_and(|(value, remaining)| {
                segment_matches(segment, value) && walk(rest, remaining)
            }),
        }
    }
    let pattern = pattern.split('/').collect::<Vec<_>>();
    let path = path.split('/').collect::<Vec<_>>();
    walk(&pattern, &path)
}

fn declared(path: &str, artifacts: &[SchemaArtifact]) -> bool {
    artifacts
        .iter()
        .any(|artifact| pattern_matches(&artifact.generates, path))
}

pub(super) fn validate_external_files(
    documents: &DefinitionDocuments,
    artifacts: &[SchemaArtifact],
) -> Result<(), ErrorInput> {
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
        if !declared(path, artifacts) {
            return Err(super::super::definition_validation::rejection_at(
                path,
                format!(
                    "The workflow does not declare this path; declared artifacts: {}",
                    artifacts
                        .iter()
                        .map(|artifact| artifact.generates.trim())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
    for artifact in artifacts {
        let Some(required) = required_pattern(artifact) else {
            continue;
        };
        if !documents
            .files
            .iter()
            .any(|file| file.path.trim() == required)
        {
            return Err(super::super::definition_validation::rejection_at(
                required,
                format!(
                    "The workflow requires its {} artifact at {required}",
                    artifact.id.trim()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(id: &str, generates: &str) -> SchemaArtifact {
        SchemaArtifact {
            id: id.into(),
            generates: generates.into(),
            requires: Vec::new(),
        }
    }

    fn file(path: &str) -> sdable_core::authority::DefinitionFileDocument {
        sdable_core::authority::DefinitionFileDocument {
            path: path.into(),
            content: "content".into(),
        }
    }

    #[test]
    fn declared_globs_accept_native_spec_deltas() {
        let artifacts = vec![
            artifact("proposal", "review.md"),
            artifact("specs", "specs/**/*.md"),
        ];
        let documents = DefinitionDocuments {
            proposal: String::new(),
            specs: Vec::new(),
            design: String::new(),
            tasks: String::new(),
            contexts: Vec::new(),
            files: vec![file("review.md"), file("specs/reviews/spec.md")],
        };
        validate_external_files(&documents, &artifacts).unwrap();
        assert_eq!(documents.file_spec_documents()[0].capability, "reviews");
    }

    #[test]
    fn required_artifact_is_enforced_and_omitted_artifacts_are_not_invented() {
        let artifacts = vec![
            artifact("proposal", "review.md"),
            artifact("specs", "specs/**/*.md"),
        ];
        let mut documents = DefinitionDocuments {
            proposal: String::new(),
            specs: Vec::new(),
            design: String::new(),
            tasks: String::new(),
            contexts: Vec::new(),
            files: vec![file("review.md")],
        };
        validate_external_files(&documents, &artifacts).unwrap();
        documents.files = vec![file("specs/admission/spec.md")];
        let error = validate_external_files(&documents, &artifacts).unwrap_err();
        assert!(error.as_error().to_string().contains("review.md"));
        documents.files = vec![file("review.md"), file("design.md")];
        let error = validate_external_files(&documents, &artifacts).unwrap_err();
        assert!(error.as_error().to_string().contains("does not declare"));
        let rejection = error
            .find_source::<sdable_core::error::OperationRejection>()
            .unwrap();
        assert_eq!(
            rejection.data.as_ref().unwrap()["issues"][0]["path"],
            "design.md"
        );
    }

    #[test]
    fn managed_paths_cannot_be_supplied_as_workflow_files() {
        let artifacts = vec![artifact("anything", "**")];
        for path in [
            ".openspec.yaml",
            "README.md",
            sdable_core::openspec::CHANGE_GOVERNANCE_FILE,
        ] {
            let documents = DefinitionDocuments {
                proposal: String::new(),
                specs: Vec::new(),
                design: String::new(),
                tasks: String::new(),
                contexts: Vec::new(),
                files: vec![file(path)],
            };
            let error = validate_external_files(&documents, &artifacts).unwrap_err();
            assert!(error.as_error().to_string().contains("managed"), "{path}");
        }
    }

    #[test]
    fn brace_patterns_expand() {
        assert!(pattern_matches("docs/{a,b}.md", "docs/a.md"));
        assert!(pattern_matches("docs/{a,b}.md", "docs/b.md"));
        assert!(!pattern_matches("docs/{a,b}.md", "docs/c.md"));
    }

    #[test]
    fn a_declared_spec_delta_with_an_invalid_capability_is_rejected() {
        let artifacts = vec![artifact("specs", "specs/**/*.md")];
        let documents = DefinitionDocuments {
            proposal: String::new(),
            specs: Vec::new(),
            design: String::new(),
            tasks: String::new(),
            contexts: Vec::new(),
            files: vec![file("specs/my reviews/spec.md")],
        };
        let error = validate_external_files(&documents, &artifacts).unwrap_err();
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
