#![cfg(test)]
use super::*;
#[test]
fn missing_image_resource_keeps_io_cause_through_scope_capture() {
    let root = tempfile::tempdir().expect("resource root");
    let digest = "0".repeat(64);
    let path = root.path().join(format!("{digest}.image"));
    let reference = format!("sdable-image-v1:{digest}:{}", path.display());

    let failure = resources::read_from(root.path(), &reference).expect_err("missing image");
    assert!(failure.find_source::<std::io::Error>().is_some());
    let captured = crate::error::ErrorScope::named("get_evidence_original").capture(failure);
    assert!(
        crate::error::ErrorInput::from(captured)
            .find_source::<std::io::Error>()
            .is_some()
    );
}

fn p() -> ProjectId {
    ProjectId::from("p".to_string())
}
fn c() -> ChangeId {
    ChangeId::from("c".to_string())
}
fn a() -> AttemptId {
    AttemptId::from("a".to_string())
}
fn agent() -> EvidenceProvenance {
    EvidenceProvenance {
        source: EvidenceSource::AgentReport,
        source_action_execution: None,
    }
}
fn host() -> EvidenceProvenance {
    EvidenceProvenance {
        source: EvidenceSource::HostObservation,
        source_action_execution: Some(ActionExecutionId::from("op".to_string())),
    }
}
#[test]
fn identical_content_submissions_keep_distinct_identity() {
    let mut s = EvidenceStore::default();
    let input = EvidenceInput {
        summary: "Evidence observation".into(),
        kind: EvidenceKind::Text,
        content: "same bytes".into(),
    };
    let x = s
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            input.clone(),
            vec![],
            "basis".into(),
            agent(),
            "one".into(),
        )
        .unwrap();
    let y = s
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            input,
            vec![],
            "basis".into(),
            agent(),
            "two".into(),
        )
        .unwrap();
    assert_ne!(x.evidence.id, y.evidence.id);
    assert_eq!(x.evidence.content_hash, y.evidence.content_hash);
    assert!(x.bindings.is_empty())
}

#[test]
fn deleting_a_change_removes_evidence_and_its_replay_receipts() {
    let mut store = EvidenceStore::default();
    store
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "observation".into(),
            },
            Vec::new(),
            "basis".into(),
            agent(),
            "submit-delete".into(),
        )
        .unwrap();
    assert_eq!(store.delete_for_change(&p(), &c()), 1);
    assert!(store.evidence_for_change(&p(), &c()).is_empty());
    assert!(!store.command_payloads.contains_key("submit-delete"));
    assert!(!store.command_outcomes.contains_key("submit-delete"));
}

#[test]
fn startup_prunes_replay_receipts_left_by_a_legacy_partial_deletion() {
    let mut store = EvidenceStore::default();
    store
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "orphan".into(),
            },
            Vec::new(),
            "basis".into(),
            agent(),
            "submit-orphan".into(),
        )
        .unwrap();
    store.evidence.clear();
    store.bindings.clear();
    assert_eq!(store.prune_orphaned_changes(&BTreeSet::new()), 1);
    assert!(!store.command_payloads.contains_key("submit-orphan"));
    assert!(!store.command_outcomes.contains_key("submit-orphan"));
}
#[test]
fn one_observation_has_independent_trusted_bindings() {
    let mut s = EvidenceStore::default();
    let x = s
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Image,
                content: "png".into(),
            },
            vec![
                EvidenceBindingInput {
                    requirement_key: "r1".into(),
                    applicability_rationale: "shows first state".into(),
                    limitations: vec![],
                },
                EvidenceBindingInput {
                    requirement_key: "r2".into(),
                    applicability_rationale: "shows second state".into(),
                    limitations: vec!["visual only".into()],
                },
            ],
            "basis".into(),
            host(),
            "multi".into(),
        )
        .unwrap();
    assert_eq!(x.bindings.len(), 2);
    assert_eq!(s.evidence_for_change(&p(), &c()).len(), 1);
    assert!(x.bindings.iter().all(|binding| {
        binding.source == EvidenceSource::HostObservation
            && serde_json::to_value(binding)
                .unwrap()
                .get("admission")
                .is_none()
    }));
}
#[test]
fn invalid_composite_is_atomic_and_agent_binding_is_a_gap() {
    let mut s = EvidenceStore::default();
    let bad = s.submit_evidence(
        &p(),
        &c(),
        &a(),
        None,
        EvidenceInput {
            summary: "Evidence observation".into(),
            kind: EvidenceKind::Text,
            content: "claim".into(),
        },
        vec![EvidenceBindingInput {
            requirement_key: "r".into(),
            applicability_rationale: " ".into(),
            limitations: vec![],
        }],
        "basis".into(),
        agent(),
        "bad".into(),
    );
    assert_eq!(bad, Err(EvidenceError::EmptyRationale));
    assert!(s.evidence_for_change(&p(), &c()).is_empty());
    s.submit_evidence(
        &p(),
        &c(),
        &a(),
        None,
        EvidenceInput {
            summary: "Evidence observation".into(),
            kind: EvidenceKind::Text,
            content: "claim".into(),
        },
        vec![EvidenceBindingInput {
            requirement_key: "r".into(),
            applicability_rationale: "agent rationale".into(),
            limitations: vec![],
        }],
        "basis".into(),
        agent(),
        "agent".into(),
    )
    .unwrap();
    let binding = s.bindings.values().next().unwrap();
    assert_eq!(binding.source, EvidenceSource::AgentReport);
    assert!(
        serde_json::to_value(binding)
            .unwrap()
            .get("admission")
            .is_none()
    );
}

#[test]
fn later_binding_preserves_identity_and_rejects_cross_authority_access() {
    let mut s = EvidenceStore::default();
    let submitted = s
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "observation".into(),
            },
            vec![],
            "basis".into(),
            agent(),
            "submit".into(),
        )
        .unwrap();
    let made = s
        .bind_evidence(
            &p(),
            &c(),
            &a(),
            &submitted.evidence.id,
            vec![EvidenceBindingInput {
                requirement_key: "r".into(),
                applicability_rationale: "applies to r".into(),
                limitations: vec![],
            }],
            "basis".into(),
            agent(),
            "bind".into(),
        )
        .unwrap();
    assert_eq!(made[0].evidence_id, submitted.evidence.id);
    assert_eq!(s.evidence_for_change(&p(), &c()).len(), 1);
    assert_eq!(
        s.bind_evidence(
            &ProjectId::from("other".to_string()),
            &c(),
            &a(),
            &submitted.evidence.id,
            vec![EvidenceBindingInput {
                requirement_key: "r2".into(),
                applicability_rationale: "wrong authority".into(),
                limitations: vec![],
            }],
            "basis".into(),
            agent(),
            "cross-authority".into(),
        ),
        Err(EvidenceError::EvidenceAuthorityMismatch)
    );
}

#[test]
fn human_multi_select_admits_only_explicit_bindings() {
    let mut s = EvidenceStore::default();
    let submitted = s
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Image,
                content: "capture".into(),
            },
            vec![
                EvidenceBindingInput {
                    requirement_key: "selected-one".into(),
                    applicability_rationale: "shows the Evidence card".into(),
                    limitations: vec!["visual observation".into()],
                },
                EvidenceBindingInput {
                    requirement_key: "selected-two".into(),
                    applicability_rationale: "shows Requirement references".into(),
                    limitations: vec![],
                },
            ],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::HumanAdmission,
                source_action_execution: Some(ActionExecutionId::from("human-op".to_string())),
            },
            "human-multi".into(),
        )
        .unwrap();
    assert_eq!(submitted.bindings.len(), 2);
    assert!(submitted.bindings.iter().all(|binding| {
        serde_json::to_value(binding)
            .unwrap()
            .get("admission")
            .is_none()
            && binding.source == EvidenceSource::HumanAdmission
    }));
    assert_eq!(s.bindings.len(), 2);
    assert!(s.bindings.values().all(|binding| {
        binding.material_basis == "basis"
            && binding
                .source_action_execution
                .as_ref()
                .is_some_and(|id| id.as_str() == "human-op")
    }));
}

#[test]
fn author_summary_is_validated_atomically_and_part_of_retry_identity() {
    let mut store = EvidenceStore::default();
    for invalid in ["".to_owned(), " ".into(), "a\nb".into(), "x".repeat(161)] {
        let before = serde_json::to_value(&store).unwrap();
        assert_eq!(
            store.submit_evidence(
                &p(),
                &c(),
                &a(),
                None,
                EvidenceInput {
                    kind: EvidenceKind::Text,
                    summary: invalid,
                    content: "original".into()
                },
                vec![],
                "basis".into(),
                agent(),
                "summary".into()
            ),
            Err(EvidenceError::InvalidSummary)
        );
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
    let input = EvidenceInput {
        kind: EvidenceKind::Text,
        summary: "  测试通过；原生待验。  ".into(),
        content: "long original".into(),
    };
    let result = store
        .submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            input.clone(),
            vec![],
            "basis".into(),
            agent(),
            "summary".into(),
        )
        .unwrap();
    assert_eq!(
        result.evidence.summary.as_deref(),
        Some("测试通过；原生待验。")
    );
    assert_eq!(
        store
            .submit_evidence(
                &p(),
                &c(),
                &a(),
                None,
                input.clone(),
                vec![],
                "basis".into(),
                agent(),
                "summary".into()
            )
            .unwrap(),
        result
    );
    let mut changed = input;
    changed.summary = "新的观察".into();
    assert_eq!(
        store.submit_evidence(
            &p(),
            &c(),
            &a(),
            None,
            changed,
            vec![],
            "basis".into(),
            agent(),
            "summary".into()
        ),
        Err(EvidenceError::CommandPayloadMismatch("summary".into()))
    );
    assert_eq!(
        normalize_summary(&"汉".repeat(160))
            .unwrap()
            .chars()
            .count(),
        160
    );
}
