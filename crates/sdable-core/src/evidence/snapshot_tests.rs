#![cfg(test)]
use super::*;

fn project() -> ProjectId {
    "project".to_string().into()
}
fn change() -> ChangeId {
    "change".to_string().into()
}
fn attempt() -> AttemptId {
    "attempt".to_string().into()
}

#[test]
fn snapshot_without_origin_keeps_the_published_command_identity() {
    let mut legacy = EvidenceStore::default();
    let original = legacy
        .submit_evidence(
            &project(),
            &change(),
            &attempt(),
            None,
            EvidenceInput {
                kind: EvidenceKind::Text,
                summary: "Observed".into(),
                content: "same bytes".into(),
            },
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "command".into(),
        )
        .unwrap();

    let mut snapshot = EvidenceStore::default();
    let current = snapshot
        .submit_snapshot(
            &project(),
            &change(),
            &attempt(),
            None,
            EvidenceSnapshot {
                kind: EvidenceKind::Text,
                summary: "Observed".into(),
                content: "same bytes".into(),
                origin: None,
            },
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "command".into(),
        )
        .unwrap();

    assert_eq!(original.evidence.id, current.evidence.id);
    assert_eq!(current.evidence.origin, None);
}

#[test]
fn origin_is_persisted_and_changes_the_snapshot_identity() {
    let range = EvidenceRange {
        start_line: 2,
        end_line: 3,
    };
    let origin = EvidenceOrigin::CommitFile {
        path: "src/lib.rs".into(),
        commit: "a".repeat(40),
        range,
        requested_range: Some(range),
    };
    let mut store = EvidenceStore::default();
    let without = store
        .submit_snapshot(
            &project(),
            &change(),
            &attempt(),
            None,
            EvidenceSnapshot {
                kind: EvidenceKind::Code,
                summary: "Diff".into(),
                content: "line two\n".into(),
                origin: None,
            },
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "first".into(),
        )
        .unwrap();
    let with = store
        .submit_snapshot(
            &project(),
            &change(),
            &attempt(),
            None,
            EvidenceSnapshot {
                kind: EvidenceKind::Code,
                summary: "Diff".into(),
                content: "line two\n".into(),
                origin: Some(origin.clone()),
            },
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "second".into(),
        )
        .unwrap();
    assert_ne!(without.evidence.id, with.evidence.id);
    assert_eq!(with.evidence.origin.as_ref(), Some(&origin));
    let restored: EvidenceStore =
        serde_json::from_value(serde_json::to_value(&store).unwrap()).unwrap();
    assert_eq!(
        restored
            .evidence
            .get(&with.evidence.id)
            .unwrap()
            .origin
            .as_ref(),
        Some(&origin)
    );
    assert!(
        EvidenceReference::CommitFile {
            path: "src/lib.rs".into(),
            commit: "a".repeat(40),
            range: Some(range),
        }
        .matches(&origin)
    );
    assert!(
        !EvidenceReference::CommitFile {
            path: "src/lib.rs".into(),
            commit: "a".repeat(40),
            range: Some(EvidenceRange {
                start_line: 1,
                end_line: 1
            }),
        }
        .matches(&origin)
    );
    assert!(
        !EvidenceReference::CommitFile {
            path: "src/lib.rs".into(),
            commit: "a".repeat(40),
            range: None,
        }
        .matches(&origin),
        "omitting the range means the full source, not any saved interval"
    );
}

#[test]
fn historical_store_without_origin_still_loads_and_replays_its_receipt() {
    let content = "historical bytes";
    let content_hash = resources::content_hash(EvidenceKind::Text, content).unwrap();
    let record = serde_json::json!({
        "id": "old-evidence",
        "projectId": "project",
        "changeId": "change",
        "attemptId": "attempt",
        "observerSession": null,
        "source": "agentReport",
        "kind": "text",
        "contentHash": content_hash,
        "summary": "Historical observation",
        "content": content
    });
    let store: EvidenceStore = serde_json::from_value(serde_json::json!({
        "reviews": {},
        "evidence": { "old-evidence": record.clone() },
        "bindings": {},
        "command_payloads": { "old-command": "published-payload-hash" },
        "command_outcomes": { "old-command": { "Submission": { "evidence": record, "bindings": [] } } },
        "command_scopes": { "old-command": ["project", "change"] }
    }))
    .unwrap();
    let receipt = store.submission_receipt("old-command").unwrap();
    assert_eq!(receipt.evidence.origin, None);
    assert_eq!(receipt.evidence.content, content);
    assert_eq!(receipt.evidence.content_hash, content_hash);
}
