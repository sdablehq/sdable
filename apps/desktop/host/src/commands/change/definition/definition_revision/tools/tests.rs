#![cfg(test)]
use super::*;

#[test]
fn project_create_edit_and_change_revision_expose_the_same_specs_guidance() {
    let revision = input_schema(DocumentsWorkflow::Sdable);
    let guidance = &revision["properties"]["documents"]["properties"]["specs"]["description"];
    assert!(guidance.as_str().is_some_and(|text| !text.is_empty()));
    for edit in [false, true] {
        let project = crate::commands::project_plan_submission::input_schema(
            edit,
            &sdable_core::openspec::PlanMaterialContract::Sdable,
        );
        let documents = &project["properties"]["review"]["properties"]["documents"];
        assert_eq!(&documents["properties"]["specs"]["description"], guidance);
    }
}

#[test]
fn revision_documents_follow_the_change_fixed_workflow() {
    let sdable = input_schema(DocumentsWorkflow::Sdable);
    assert!(sdable.to_string().contains("\"contexts\""));
    let official = input_schema(DocumentsWorkflow::Official);
    assert!(!official.to_string().contains("\"contexts\""));
    assert!(official.to_string().contains("\"documents\""));
    let external = input_schema(DocumentsWorkflow::External);
    assert!(external.to_string().contains("\"files\""));
    assert!(!external.to_string().contains("\"proposal\""));
}

#[test]
fn revision_submission_accepts_all_field_combinations_and_keeps_omissions() {
    let documents =
        serde_json::json!({"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]});
    for mask in 1..8 {
        let mut arguments = serde_json::json!({"version":1,"locale":"zh-CN"});
        for (bit, field, value) in [
            (1, "title", serde_json::json!("Proposed title")),
            (2, "description", serde_json::json!("Proposed description")),
            (4, "documents", documents.clone()),
        ] {
            if mask & bit != 0 {
                arguments[field] = value;
            }
        }
        let input = revision_input(arguments, DocumentsWorkflow::Sdable).unwrap();
        assert_eq!(input.title.is_some(), mask & 1 != 0);
        assert_eq!(input.description.is_some(), mask & 2 != 0);
        assert_eq!(input.documents.is_some(), mask & 4 != 0);
    }
}

#[test]
fn invalid_revision_fields_return_their_original_paths_without_registering() {
    for (field, value) in [
        ("title", serde_json::json!(null)),
        ("title", serde_json::json!(" ")),
        ("description", serde_json::json!(null)),
        ("description", serde_json::json!(false)),
        ("documents", serde_json::json!(null)),
        (
            "documents",
            serde_json::json!({"proposal":"Missing design/tasks/specs"}),
        ),
        ("locale", serde_json::json!("unsupported")),
        ("version", serde_json::json!(2)),
    ] {
        let mut arguments = serde_json::json!({"version":1,"locale":"en-US","title":"Valid title"});
        arguments[field] = value;
        let outcome = agents::tool_handler(|arguments| {
            let input = revision_input(arguments, DocumentsWorkflow::Sdable)?;
            Ok(serde_json::json!({"title":input.title}))
        })(arguments)
        .unwrap();
        assert!(outcome.is_error);
        let path = if field == "documents" && outcome.message == "Required material is missing" {
            "documents.specs"
        } else {
            field
        };
        assert_eq!(outcome.data.unwrap()["issues"][0]["path"], path);
    }
    let error = revision_input(
        serde_json::json!({"version":1,"locale":"en-US"}),
        DocumentsWorkflow::Sdable,
    )
    .unwrap_err();
    let issues = error
        .find_source::<sdable_core::error::OperationRejection>()
        .unwrap();
    assert_eq!(
        issues.data.as_ref().unwrap()["issues"][0]["path"],
        "title,description,documents"
    );
    assert!(
        revision_input(
            serde_json::json!({
                "version": 1,
                "locale": "en-US",
                "description": "Corrected description"
            }),
            DocumentsWorkflow::Sdable
        )
        .is_ok(),
        "a corrected submission after a field rejection is accepted"
    );
}

#[test]
fn notice_read_failure_retains_a_normal_refusal_but_reports_the_read_fault() {
    let handler = agents::tool_handler(|_| {
        Err::<serde_json::Value, _>(agents::tool_rejection("Proposal basis is stale"))
    });
    let refusal = handler(serde_json::json!({}));
    assert!(refusal.as_ref().unwrap().is_error);
    let expected = serde_json::to_value(refusal.as_ref().unwrap()).unwrap();
    let error = notice_read_failure(
        refusal,
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "notice read denied").into(),
    )
    .unwrap_err();
    assert!(!error.is_rejection());
    let error = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("agentToolFailed"),
        error,
    );
    assert_eq!(error.context["completedToolOutcome"], expected);
    assert!(error.error_id().is_some());
}
