#![cfg(test)]
use super::*;
use sdable_core::evidence::{
    EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
    EvidenceStore,
};

#[test]
fn image_attachments_match_current_bindings_without_mutating_originals() {
    let project = ProjectId::from("project".to_string());
    let change = sdable_core::authority::ChangeId::from("change".to_string());
    let attempt = sdable_core::authority::AttemptId::from("attempt".to_string());
    let mut store = EvidenceStore::default();
    for (command, kind, content, basis, bound) in [
        (
            "first",
            EvidenceKind::Image,
            "data:image/png;base64,Zmlyc3Q=",
            "current",
            true,
        ),
        (
            "second",
            EvidenceKind::Image,
            "data:image/png;base64,c2Vjb25k",
            "current",
            true,
        ),
        (
            "facts",
            EvidenceKind::Text,
            "original native window state",
            "current",
            true,
        ),
        (
            "old",
            EvidenceKind::Image,
            "data:image/png;base64,b2xk",
            "old",
            true,
        ),
        (
            "unbound",
            EvidenceKind::Image,
            "data:image/png;base64,dW5ib3VuZA==",
            "current",
            false,
        ),
    ] {
        store
            .submit_evidence(
                &project,
                &change,
                &attempt,
                None,
                EvidenceInput {
                    summary: "Observed result; native and live Agent scope remains explicit".into(),
                    kind,
                    content: content.into(),
                },
                if bound {
                    vec![EvidenceBindingInput {
                        requirement_key: "r".into(),
                        applicability_rationale: "observation".into(),
                        limitations: vec![],
                    }]
                } else {
                    vec![]
                },
                basis.into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                command.into(),
            )
            .unwrap();
    }
    let mut input = store.review_input(
        &project,
        &change,
        &attempt,
        "current",
        vec![
            serde_json::from_value(serde_json::json!({
                "id":"r", "changeId":change, "spec":"proof", "operation":"added",
                "content":"visible behavior", "scenarios":[], "contentFingerprint":"r"
            }))
            .unwrap(),
        ],
        1,
    );
    let message = "feat!: complete delivery\n\nPreserve the full body.\n\nBREAKING CHANGE: old behavior is removed.\n";
    input.commit_message = Some(message.into());
    let directory = tempfile::tempdir().unwrap();
    for record in &mut input.evidence {
        if record.kind == EvidenceKind::Image {
            record.content =
                sdable_core::evidence::resources::retain(directory.path(), &record.content)
                    .unwrap();
        }
    }
    let before = serde_json::to_value(&input).unwrap();
    let (text, images) = review_materials(&input, directory.path()).unwrap();
    assert_eq!(text["commitMessage"], message);
    assert_eq!(images.len(), 2);
    assert_eq!(text["evidence"].as_array().unwrap().len(), 3);
    assert!(!text.to_string().contains("base64"));
    assert!(text.to_string().contains("original native window state"));
    for record in text["evidence"].as_array().unwrap() {
        if let Some(ordinal) = record["imageAttachmentOrdinal"].as_u64() {
            let original = input
                .evidence
                .iter()
                .find(|e| Some(e.id.as_str()) == record["id"].as_str())
                .unwrap();
            assert_eq!(
                images[ordinal as usize - 1],
                sdable_core::evidence::resources::read(&original.content).unwrap()
            );
            assert_eq!(record["contentHash"], original.content_hash);
            assert_eq!(
                record["summary"],
                serde_json::to_value(&original.summary).unwrap()
            );
            assert!(record.get("contentSummary").is_none());
        }
    }
    assert_eq!(serde_json::to_value(&input).unwrap(), before);
}
