#![cfg(test)]
use super::*;
use crate::{
    ProjectId,
    action::{ActionExecutionId, ActionStore},
    authority::{
        AttemptId, AuthorityStore, ChangeRecord, CommandId, RequirementId, RequirementKind,
        RequirementOperation, RequirementRecord,
    },
    candidate::CandidateStore,
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        review::{CodebaseVerdict, RequirementVerdict, ReviewResult},
    },
    session::{SessionId, SessionStore},
};

fn running(authority: &mut AuthorityStore, suffix: &str) -> ChangeRecord {
    let project = ProjectId::from("project:reads".to_string());
    let draft = authority
        .create_change_with_description(
            &project,
            CommandId::from(format!("create-{suffix}")),
            suffix.into(),
            "Read selected observations".into(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Some("main".into()),
        )
        .unwrap();
    let mut change = authority
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from(format!("start-{suffix}")),
            draft.revision,
            AttemptId::from(format!("attempt:{suffix}")),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            Vec::new(),
        )
        .unwrap();
    change.requirements = vec![RequirementRecord {
        id: RequirementId::from(format!("requirement:{suffix}")),
        change_id: change.id.clone(),
        kind: RequirementKind::OpenSpec,
        spec: "read-model".into(),
        operation: RequirementOperation::Added,
        content: "Observed behavior".into(),
        scenarios: vec!["Recorded basis".into()],
        content_fingerprint: "requirement-basis".into(),
    }];
    change
}

fn read(
    change: ChangeRecord,
    authority: &AuthorityStore,
    evidence: &EvidenceStore,
    current: Option<&ReviewInput>,
) -> ChangeReadProjection {
    let gates = CandidateGateStore::default();
    let runtime = ChangeRuntime::build(
        change,
        authority,
        &SessionStore::default(),
        &ActionStore::default(),
        evidence,
        &CandidateStore::default(),
        &gates,
    );
    crate::work_storage::FixtureDomains {
        evidence: evidence.clone(),
        gates,
        ..Default::default()
    }
    .read_projection(&runtime, current)
    .unwrap()
}

#[test]
fn no_authoritative_current_input_has_no_requirement_conclusion() {
    let mut authority = AuthorityStore::default();
    let change = running(&mut authority, "unknown");
    let view = read(change, &authority, &EvidenceStore::default(), None);
    assert!(view.recorded_basis.is_none());
    assert!(view.attempt.is_some());
    assert_eq!(
        view.requirement_evidence[0].status,
        RequirementReadStatus::Unverified
    );
    assert!(view.requirement_evidence[0].review_reason.is_none());
}

#[test]
fn selected_evidence_and_review_conclusion_are_separate_facts() {
    let mut authority = AuthorityStore::default();
    let change = running(&mut authority, "proof");
    let other = running(&mut authority, "other");
    let mut evidence = EvidenceStore::default();
    let submitted = evidence
        .submit_evidence(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "observed".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: change.requirements[0].id.as_str().into(),
                applicability_rationale: "exercises requirement".into(),
                limitations: vec![],
            }],
            "basis:a".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "submit".into(),
        )
        .unwrap();
    let input = evidence.review_input(
        &change.project_id,
        &change.id,
        change.attempt_id.as_ref().unwrap(),
        "basis:a",
        change.requirements.clone(),
        change.frozen_definition.as_ref().unwrap().revision,
    );
    let pending = read(change.clone(), &authority, &evidence, Some(&input));
    assert_eq!(
        pending.requirement_evidence[0].status,
        RequirementReadStatus::Unverified
    );
    assert_eq!(
        pending.requirement_evidence[0].binding_ids,
        vec![submitted.bindings[0].id.clone()]
    );
    assert_eq!(pending.bindings[0].stale, Some(false));
    assert!(read(other, &authority, &evidence, None).evidence.is_empty());

    let session = SessionId::from("reviewer".to_string());
    evidence
        .begin_review(
            session.clone(),
            ActionExecutionId::from("execution".to_string()),
            "ready:proof".into(),
            input.clone(),
        )
        .unwrap();
    evidence
        .finish_review_result(
            &session,
            &input,
            ReviewResult {
                codebase: CodebaseVerdict {
                    summary: Some("Codebase assessment".into()),
                    approved: true,
                    reason: "Codebase can proceed".into(),
                },
                verdicts: vec![RequirementVerdict {
                    summary: Some("Requirement assessment".into()),
                    requirement_key: change.requirements[0].id.as_str().into(),
                    approved: false,
                    reason: "Recovery evidence is missing".into(),
                    evidence_feedback: vec![],
                }],
            },
        )
        .unwrap();
    let reviewed = read(change.clone(), &authority, &evidence, Some(&input));
    assert_eq!(
        reviewed.requirement_evidence[0].status,
        RequirementReadStatus::NotApproved
    );
    assert_eq!(
        reviewed.requirement_evidence[0].review_reason.as_deref(),
        Some("Recovery evidence is missing")
    );

    let read_saved = |evidence: &EvidenceStore| {
        let work = crate::work_storage::FixtureDomains {
            evidence: evidence.clone(),
            ..Default::default()
        };
        let runtime = ChangeRuntime::build(
            change.clone(),
            &authority,
            &SessionStore::default(),
            &work.actions,
            &work.evidence,
            &work.candidates,
            &work.gates,
        );
        work.read_recorded_projection(&runtime, &authority)
    };
    let (recorded, diagnostic) = read_saved(&evidence);
    assert!(diagnostic.is_none());
    assert!(recorded.recorded_review);
    assert_eq!(
        recorded.requirement_evidence[0].status,
        RequirementReadStatus::NotApproved
    );
    assert_eq!(
        recorded.requirement_evidence[0].binding_ids,
        vec![submitted.bindings[0].id.clone()]
    );
    assert_eq!(
        recorded.bindings[0].stale, None,
        "a saved conclusion does not prove applicability to the live workspace"
    );

    let mut changed = input.clone();
    changed.material_basis = "basis:b".into();
    let stale = read(change.clone(), &authority, &evidence, Some(&changed));
    assert_eq!(
        stale.requirement_evidence[0].status,
        RequirementReadStatus::Unverified
    );
    assert_eq!(stale.bindings[0].stale, Some(true));
    let added = evidence
        .submit_evidence(
            &change.project_id,
            &change.id,
            change.attempt_id.as_ref().unwrap(),
            None,
            EvidenceInput {
                summary: "New evidence after review".into(),
                kind: EvidenceKind::Text,
                content: "new material".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: change.requirements[0].id.as_str().into(),
                applicability_rationale: "new binding".into(),
                limitations: vec![],
            }],
            "basis:b".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "add-after-review".into(),
        )
        .unwrap();
    let (changed_bindings, diagnostic) = read_saved(&evidence);
    assert!(diagnostic.is_none());
    let requirement = &changed_bindings.requirement_evidence[0];
    assert_eq!(requirement.status, RequirementReadStatus::Unverified);
    assert!(requirement.review_reason.is_none());
    assert!(requirement.binding_ids.contains(&added.bindings[0].id));
    assert!(requirement.binding_ids.contains(&submitted.bindings[0].id));
}

#[test]
fn current_material_set_keeps_multiple_uses_and_only_truly_unbound_current_observations() {
    let mut authority = AuthorityStore::default();
    let mut change = running(&mut authority, "sets");
    let mut second = change.requirements[0].clone();
    second.id = "requirement:second".to_owned().into();
    change.requirements.push(second);
    let mut evidence = EvidenceStore::default();
    let mut submit = |id: &str, basis: &str, keys: Vec<String>, attempt: AttemptId| {
        evidence
            .submit_evidence(
                &change.project_id,
                &change.id,
                &attempt,
                None,
                EvidenceInput {
                    kind: EvidenceKind::Text,
                    summary: format!("Observation {id}"),
                    content: format!("original {id}"),
                },
                keys.into_iter()
                    .map(|requirement_key| EvidenceBindingInput {
                        requirement_key,
                        applicability_rationale: "observed purpose".into(),
                        limitations: vec![],
                    })
                    .collect(),
                basis.into(),
                EvidenceProvenance {
                    source: EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                id.into(),
            )
            .unwrap()
    };
    let current = change.attempt_id.clone().unwrap();
    let first = submit(
        "first",
        "current",
        change
            .requirements
            .iter()
            .map(|requirement| requirement.id.as_str().into())
            .collect(),
        current.clone(),
    );
    let other = submit(
        "other",
        "current",
        vec![change.requirements[0].id.as_str().into()],
        current.clone(),
    );
    let stale = submit(
        "stale",
        "old",
        vec![change.requirements[0].id.as_str().into()],
        current.clone(),
    );
    let unbound = submit("unbound", "current", vec![], current);
    let old_unbound = submit(
        "old-unbound",
        "old",
        vec![],
        "attempt:old".to_owned().into(),
    );
    let input = evidence.review_input(
        &change.project_id,
        &change.id,
        change.attempt_id.as_ref().unwrap(),
        "current",
        change.requirements.clone(),
        change.frozen_definition.as_ref().unwrap().revision,
    );
    let view = read(change, &authority, &evidence, Some(&input));
    let ids: std::collections::BTreeSet<_> = view
        .evidence
        .iter()
        .map(|record| record.id.clone())
        .collect();
    assert_eq!(
        ids,
        [
            first.evidence.id.clone(),
            other.evidence.id,
            unbound.evidence.id
        ]
        .into_iter()
        .collect()
    );
    assert!(!ids.contains(&stale.evidence.id));
    assert!(!ids.contains(&old_unbound.evidence.id));
    assert_eq!(view.evidence_bindings, input.bindings);
    assert_eq!(view.requirement_evidence[0].binding_ids.len(), 2);
    assert_eq!(
        view.requirement_evidence[1].evidence_ids,
        vec![first.evidence.id]
    );
}

#[test]
fn shared_requirement_assessment_counts_each_current_requirement_once() {
    use crate::evidence::{EvidenceBinding, EvidenceBindingId, EvidenceId};
    use std::collections::BTreeMap;
    let requirements: Vec<RequirementRecord> = ["r1", "r2", "r3"]
        .into_iter()
        .enumerate()
        .map(|(index, id)| RequirementRecord {
            id: RequirementId::from(id.to_string()),
            change_id: crate::authority::ChangeId::from("change".to_string()),
            kind: RequirementKind::OpenSpec,
            spec: "read-model".into(),
            operation: RequirementOperation::Added,
            content: format!("Requirement {index}"),
            scenarios: vec![],
            content_fingerprint: format!("fp:{id}"),
        })
        .collect();
    let binding = |id: &str, requirement: &str, evidence: &str| EvidenceBinding {
        id: EvidenceBindingId::from(id.to_string()),
        evidence_id: EvidenceId::from(evidence.to_string()),
        requirement_key: requirement.to_string(),
        applicability_rationale: "Applies".into(),
        limitations: vec![],
        source: EvidenceSource::HostObservation,
        material_basis: "basis".into(),
        source_action_execution: None,
    };
    let bindings = vec![
        binding("b1", "r1", "shared"),
        binding("b2", "r1", "other"),
        binding("b3", "r2", "shared"),
    ];
    let mut reviewed: BTreeMap<&str, BTreeMap<&EvidenceBindingId, &EvidenceBinding>> = BTreeMap::new();
    for binding in &bindings {
        reviewed
            .entry(binding.requirement_key.as_str())
            .or_default()
            .insert(&binding.id, binding);
    }
    let result = ReviewResult {
        codebase: CodebaseVerdict {
            summary: None,
            approved: true,
            reason: "code".into(),
        },
        verdicts: vec![
            RequirementVerdict {
                summary: Some("approved".into()),
                requirement_key: "r1".into(),
                approved: true,
                reason: "approved".into(),
                evidence_feedback: vec![],
            },
            RequirementVerdict {
                summary: Some("not approved".into()),
                requirement_key: "r2".into(),
                approved: false,
                reason: "missing".into(),
                evidence_feedback: vec![],
            },
        ],
    };
    let projections = evaluate_requirements(
        &requirements,
        &bindings,
        &reviewed,
        Some("basis"),
        Some(&result),
        true,
        false,
    );
    assert_eq!(
        projections
            .iter()
            .map(|item| item.status.clone())
            .collect::<Vec<_>>(),
        vec![
            RequirementReadStatus::Approved,
            RequirementReadStatus::NotApproved,
            RequirementReadStatus::Unverified,
        ]
    );
    assert_eq!(projections[0].evidence_ids.len(), 2);
    assert_eq!(projections[1].evidence_ids.len(), 1);

    reviewed.remove("r2");
    let mismatched = evaluate_requirements(
        &requirements,
        &bindings,
        &reviewed,
        Some("basis"),
        Some(&result),
        true,
        false,
    );
    assert_eq!(mismatched[1].status, RequirementReadStatus::Unverified);
}
