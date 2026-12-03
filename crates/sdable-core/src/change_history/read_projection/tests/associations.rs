#![cfg(test)]
use super::*;
use crate::authority::Stage;
fn event(sequence: u64, source: HistorySource, data: HistoryData) -> ReadEvent {
    ReadEvent {
        summary: summary(sequence, data.kind(), source, Some(sequence * 10)),
        data,
    }
}
#[test]
fn existing_process_identities_group_without_inventing_starts() {
    use crate::acceptance::{AcceptStep, AcceptStepState};
    use crate::authority::cleanup::CleanupStep;
    use crate::authority::{AttemptId, AttemptRecord, AttemptState, ReceiptId, ReceiptState};
    let attempt = AttemptRecord {
        id: AttemptId::from("a".to_string()),
        project_id: ids().0,
        change_id: ids().1,
        target_ref: "main".into(),
        workspace_id: None,
        legacy_worktree_path: None,
        legacy_allocation_receipt_id: None,
        state: AttemptState::Allocating,
    };
    let source = HistorySource::Attempt {
        attempt_id: attempt.id.clone(),
    };
    let mut bound = attempt.clone();
    bound.state = AttemptState::Bound;
    let effect = HistorySource::Effect {
        receipt_id: ReceiptId::from("r".to_string()),
    };
    let accept = HistorySource::Accept {
        command_id: "accept".into(),
    };
    let cleanup = HistorySource::Cleanup {
        request_key: "cleanup".into(),
    };
    for (source, first, last, has_start) in [
        (
            source,
            HistoryData::AttemptAllocated { attempt },
            HistoryData::AttemptBound { attempt: bound },
            true,
        ),
        (
            effect,
            HistoryData::EffectPrepared {
                state: ReceiptState::Prepared,
            },
            HistoryData::EffectSettled {
                state: ReceiptState::Failed,
            },
            true,
        ),
        (
            accept,
            HistoryData::AcceptStepRecorded {
                step: AcceptStep::ArchiveOpenSpec,
                state: AcceptStepState::Active,
                receipt_id: None,
            },
            HistoryData::AcceptSettled {
                done: true,
                failed: false,
            },
            false,
        ),
        (
            cleanup,
            HistoryData::CleanupStepRecorded {
                step: CleanupStep::SessionsStopped,
            },
            HistoryData::CleanupFailed {
                failure_digest: Some("recorded failure".into()),
            },
            false,
        ),
    ] {
        let db = materialize(&[event(1, source.clone(), first), event(2, source, last)]);
        let nodes = main(&db);
        assert_eq!(nodes.len(), 1);
        let node = &nodes[0];
        assert!(matches!(node.content, HistoryNodeContent::Process { .. }));
        assert_eq!(node.member_count, 2);
        assert!(node.end_recorded);
        assert_eq!(node.duration_ms, has_start.then_some(10));
        assert_eq!(node.fragment, !has_start);
        let members = members(
            &db,
            &ids().0,
            &ids().1,
            &HistoryMemberQuery {
                history_version: 1,
                target: HistoryMemberTarget::Node {
                    node_id: node.id.clone(),
                },
                limit: 30,
                cursor: None,
            },
        )
        .unwrap();
        assert_eq!(members.items.len(), 2);
    }
}
fn evidence(sequence: u64, execution: Option<&str>) -> ReadEvent {
    let record=serde_json::from_value(serde_json::json!({"id":format!("evidence-{sequence}"),"projectId":"p","changeId":"c","attemptId":"a","observerSession":null,"source":"agentReport","sourceActionExecution":execution,"kind":"text","contentHash":"test-hash","summary":"Recorded result","content":"Original result"})).unwrap();
    event(
        sequence,
        HistorySource::Evidence {
            evidence_id: crate::evidence::EvidenceId::from(format!("evidence-{sequence}")),
        },
        HistoryData::EvidenceRecorded { record },
    )
}
#[test]
fn exact_result_association_joins_only_an_open_action() {
    let db = materialize(&[
        started(1, ActionKey::DefineChange, Some(10)),
        evidence(2, Some("x")),
        human(3),
        evidence(4, Some("x")),
        evidence(5, None),
    ]);
    let nodes = main(&db);
    assert_eq!(nodes.len(), 4);
    assert_eq!(nodes[0].member_count, 2);
    assert_eq!(
        nodes[0].anchor_event_id,
        query(&db, &ids().0, &ids().1, &HistoryQuery::default())
            .unwrap()
            .items[1]
            .event_id
    );
    assert!(matches!(nodes[2].content, HistoryNodeContent::Event { .. }));
    assert_eq!(nodes[2].member_count, 1);
    assert_eq!(nodes[3].member_count, 1);
    let related = members(
        &db,
        &ids().0,
        &ids().1,
        &HistoryMemberQuery {
            history_version: 1,
            target: HistoryMemberTarget::Execution {
                execution_id: "x".into(),
            },
            limit: 30,
            cursor: None,
        },
    )
    .unwrap();
    assert_eq!(
        related.items.iter().map(|s| s.sequence).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
}
#[test]
fn main_pages_over_a_hundred_nodes_keep_order_and_no_duplicates() {
    let events = (1..=205)
        .map(|n| {
            event(
                n,
                HistorySource::Change {
                    revision: n,
                    command_id: None,
                },
                HistoryData::ChangeStageChanged {
                    from: Stage::Draft,
                    to: Stage::Running,
                },
            )
        })
        .collect::<Vec<_>>();
    let db = materialize(&events);
    for limit in [1, 30, 100] {
        let mut cursor = None;
        let mut sequences = Vec::new();
        loop {
            let page = nodes(&db, &ids().0, &ids().1, &HistoryNodeQuery { limit, cursor }).unwrap();
            sequences.extend(page.items.iter().map(|n| n.order_sequence));
            cursor = page.next_cursor;
            if cursor.is_none() {
                assert!(page.end_cursor.is_some());
                break;
            }
        }
        assert_eq!(sequences, (1..=205).collect::<Vec<_>>());
    }
}
#[test]
fn retained_baseline_sequence_does_not_claim_raw_events_exist() {
    let db = crate::change_history::tests::database();
    db.execute(
        "INSERT INTO change_history_streams VALUES ('c','p',2,55,56,1)",
        [],
    )
    .unwrap();
    let page = nodes(&db, &ids().0, &ids().1, &HistoryNodeQuery::default()).unwrap();
    assert_eq!(page.metadata.observed_last_sequence, 55);
    assert!(!page.metadata.has_raw_events);
    assert!(page.items.is_empty());
}
#[test]
fn bounded_reason_preview_keeps_full_original_at_its_anchor() {
    let mut original = human(1);
    let reason = "完整原因".repeat(100);
    if let HistoryData::HumanDecisionRecorded { resolution, .. } = &mut original.data {
        *resolution = reason.clone();
    }
    let db = materialize(&[original]);
    let node = main(&db).remove(0);
    assert!(node.summaries_truncated);
    assert!(node.summaries.len() <= 3);
    assert!(
        node.summaries
            .iter()
            .all(|line| line.zh_cn.chars().count() <= 240 && line.en_us.chars().count() <= 240)
    );
    let full = detail(&db, &ids().0, &ids().1, &node.anchor_event_id, 1).unwrap();
    assert!(
        matches!(full.data,HistoryData::HumanDecisionRecorded{resolution,..} if resolution==reason)
    );
}
