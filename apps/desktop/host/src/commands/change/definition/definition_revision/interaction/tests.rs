#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{AuthorityStore, DefinitionDocuments, DefinitionRevisionReview},
    session::{DefinitionPreparation, DefinitionRevisionBasis},
};

fn fixture() -> (
    AuthorityStore,
    ChangeRecord,
    agent_runtime::capabilities::DefinitionRevisionArgs,
    DefinitionRevisionReview,
) {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("review-projection".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            "create".to_owned().into(),
            "Review".into(),
            "Original description".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let running = store
        .begin_running_with_basis(
            &project,
            &draft.id,
            "run".to_owned().into(),
            draft.revision,
            "attempt".to_owned().into(),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let basis = DefinitionRevisionBasis::from_change(&running).unwrap();
    let proposal = sdable_core::authority::definition_revision::DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(DefinitionPreparation {
            turn_id: "turn".to_owned().into(),
            request_id: Some("request".into()),
            source_ref: Some("main".into()),
            material_commit: "fixed-material".into(),
            revision_basis: Some(basis.clone()),
        }),
        source_document_files: Some(Default::default()),
        source_documents_fingerprint: "source".into(),
        projection_metadata: Some("schema: spec-driven\n".into()),
        description: Some("Proposed description".into()),
        documents: Some(DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "Proposal".into(),
            design: "Design".into(),
            tasks: "Tasks".into(),
            specs: vec![],
        }),
        requirements: vec![],
        spec_impacts: vec![],
    };
    let proposed = store
        .propose_definition_revision(
            &project,
            &running.id,
            basis.frozen_revision,
            proposal,
            "propose".to_owned().into(),
        )
        .unwrap();
    let proposal = proposed
        .definition_revision
        .as_ref()
        .unwrap()
        .proposal
        .clone()
        .unwrap();
    let reference = agent_runtime::capabilities::DefinitionRevisionArgs {
        proposal_revision: proposed.definition_revision.as_ref().unwrap().revision,
        proposal_fingerprint: format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&proposal).unwrap())
        ),
        submission_fingerprint: "submission".into(),
        plan_id: None,
        version_id: None,
    };
    let review = DefinitionRevisionReview { proposal };
    (store, proposed, reference, review)
}

#[test]
fn draft_review_uses_saved_basis_and_the_same_confirmation_qualification() {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("draft-review".to_owned());
    let draft = store
        .create_change_with_description(
            &project,
            "create-draft".to_owned().into(),
            "Draft".into(),
            "Saved".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let basis = DefinitionRevisionBasis::from_change(&draft).unwrap();
    let proposal = sdable_core::authority::definition_revision::DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        description: Some("Proposed".into()),
        documents: None,
        review: None,
        source_directory_exists: None,
        source_document_files: None,
        source_documents_fingerprint: String::new(),
        projection_metadata: None,
        spec_impacts: vec![],
        requirements: vec![],
        preparation: Some(DefinitionPreparation {
            turn_id: "turn".to_owned().into(),
            request_id: Some("request".into()),
            source_ref: Some("main".into()),
            material_commit: "fixed".into(),
            revision_basis: Some(basis.clone()),
        }),
    };
    let proposed = store
        .propose_definition_revision(
            &project,
            &draft.id,
            basis.frozen_revision,
            proposal,
            "propose".to_owned().into(),
        )
        .unwrap();
    let pending = proposed.definition_revision.as_ref().unwrap();
    let proposal = pending.proposal.clone().unwrap();
    let reference = agent_runtime::capabilities::DefinitionRevisionArgs {
        proposal_revision: pending.revision,
        proposal_fingerprint: format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&proposal).unwrap())
        ),
        submission_fingerprint: "submission".into(),
        plan_id: None,
        version_id: None,
    };
    let review = DefinitionRevisionReview { proposal };
    let content = review_content(&proposed, &reference, false, review)
        .unwrap()
        .unwrap();
    assert_eq!(content["stage"], "Draft");
    assert_eq!(content["actionable"], true);
    assert_eq!(content["review"]["previousDescription"], "Saved");
    assert!(proposed.frozen_definition.is_none());
}

#[test]
fn exact_review_projects_current_eligibility_and_retains_approved_comparison() {
    let (mut store, current, reference, review) = fixture();
    let readable = review_content(&current, &reference, false, review.clone())
        .unwrap()
        .unwrap();
    assert_eq!(readable["actionable"], true);
    assert_eq!(readable["description"], "Proposed description");
    assert_eq!(
        readable["review"]["previousDescription"],
        "Original description"
    );
    assert_eq!(readable["review"]["impact"]["descriptionChanged"], true);
    assert!(readable["unavailableReason"].is_null());
    let approved = store
        .approve_definition_revision(
            &current.project_id,
            &current.id,
            reference.proposal_revision,
            "approve".to_owned().into(),
        )
        .unwrap();
    let historical = review_content(&approved, &reference, true, review.clone())
        .unwrap()
        .unwrap();
    assert_eq!(historical["actionable"], false);
    assert_eq!(historical["documents"], readable["documents"]);
    assert_eq!(historical["review"], readable["review"]);
    assert!(!historical["unavailableReason"].as_str().unwrap().is_empty());
}

#[test]
fn superseded_or_changed_basis_remains_readable_without_late_confirmation() {
    let (mut store, current, reference, review) = fixture();
    let mut wrong_reference = reference.clone();
    wrong_reference.proposal_fingerprint = "wrong-fingerprint".into();
    assert!(
        review_content(&current, &wrong_reference, false, review.clone())
            .unwrap()
            .is_none()
    );
    let mut changed_target = current.clone();
    changed_target.destination_ref = Some("other".into());
    let stale = review_content(&changed_target, &reference, false, review.clone())
        .unwrap()
        .unwrap();
    assert_eq!(stale["actionable"], false);
    assert_eq!(stale["description"], "Proposed description");
    let superseded = store
        .save_definition_description(
            &current.project_id,
            &current.id,
            current.revision,
            "Later effective description".into(),
            "later-edit".to_owned().into(),
        )
        .unwrap();
    let stale = review_content(&superseded, &reference, false, review)
        .unwrap()
        .unwrap();
    assert_eq!(stale["actionable"], false);
    assert!(
        store
            .approve_definition_revision(
                &current.project_id,
                &current.id,
                reference.proposal_revision,
                "late-approve".to_owned().into(),
            )
            .is_err()
    );
}
