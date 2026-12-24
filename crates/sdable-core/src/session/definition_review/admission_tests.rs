#![cfg(test)]
use super::*;

#[test]
fn external_document_files_validate_as_a_complete_set() {
    fn file(path: &str) -> DefinitionFileDocument {
        DefinitionFileDocument {
            path: path.into(),
            content: "content".into(),
        }
    }
    let bundle = |files: Vec<DefinitionFileDocument>| DefinitionReviewBundle {
        legacy_scope: None,
        version: 1,
        locale: "zh-CN".into(),
        title: None,
        destination_ref: None,
        description: "外部目标".into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files,
            contexts: Vec::new(),
            proposal: String::new(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        },
        schema_binding: None,
    };

    validate_definition_review(&bundle(vec![
        file("review.md"),
        file("specs/admission/spec.md"),
    ]))
    .unwrap();
    validate_documents_for_workflow(
        &bundle(vec![file("review.md")]).documents,
        "project-workflow",
        false,
    )
    .unwrap();

    let duplicate = validate_definition_review(&bundle(vec![file("review.md"), file("review.md")]))
        .unwrap_err();
    assert!(duplicate.contains("duplicated"), "{duplicate}");
    let escaping = validate_definition_review(&bundle(vec![file("../outside.md")])).unwrap_err();
    assert!(
        escaping.contains("invalid Definition file path"),
        "{escaping}"
    );
    let mixed = validate_definition_review(&DefinitionReviewBundle {
        legacy_scope: None,
        version: 1,
        locale: "zh-CN".into(),
        title: None,
        destination_ref: None,
        description: "外部目标".into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files: vec![file("review.md")],
            contexts: Vec::new(),
            proposal: "proposal".into(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        },
        schema_binding: None,
    })
    .unwrap_err();
    assert!(mixed.contains("cannot be combined"), "{mixed}");
}

#[test]
fn workflows_reject_the_document_shape_they_do_not_use() {
    fn external() -> DefinitionDocuments {
        DefinitionDocuments {
            references: Vec::new(),
            files: vec![DefinitionFileDocument {
                path: "review.md".into(),
                content: "review".into(),
            }],
            contexts: Vec::new(),
            proposal: String::new(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        }
    }
    fn official() -> DefinitionDocuments {
        DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "proposal".into(),
            design: "design".into(),
            tasks: "tasks".into(),
            specs: Vec::new(),
        }
    }

    validate_documents_for_workflow(&external(), "project-workflow", false).unwrap();
    validate_documents_for_workflow(&official(), "spec-driven", false).unwrap();
    assert!(validate_documents_for_workflow(&official(), "project-workflow", false).is_err());
    assert!(validate_documents_for_workflow(&external(), "spec-driven", false).is_err());
}

#[test]
fn proposed_description_preserves_identity_while_ordinary_generation_preserves_intent() {
    let review = DefinitionReviewBundle {
        legacy_scope: None,
        version: 1,
        locale: "zh-CN".into(),
        title: None,
        destination_ref: None,
        description: "拟议目标".into(),
        documents: DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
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
