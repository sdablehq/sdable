#![cfg(test)]
use super::*;
#[test]
fn human_same_sequence_promotion_paginates_before_decision_and_seals() {
    let db = materialize(&[
        started(1, ActionKey::AgentTurn, Some(10)),
        human(2),
        settled(3, ActionKey::AgentTurn, ActionStatus::Failed, Some(30)),
    ]);
    let (p, c) = ids();
    let mut cursor = None;
    let mut all = Vec::new();
    loop {
        let page = nodes(&db, &p, &c, &HistoryNodeQuery { limit: 1, cursor }).unwrap();
        all.extend(page.items);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(all.len(), 3);
    assert_eq!((all[0].order_sequence, all[0].order_slot), (2, 0));
    assert_eq!((all[1].order_sequence, all[1].order_slot), (2, 1));
    assert!(!all[0].end_recorded);
    assert_eq!(all[0].member_count, 1);
    assert_eq!(all[1].lane, HistoryLane::Human);
    assert_eq!(all[2].result, HistoryResult::Failed);
    assert!(all[2].fragment);
    assert_eq!(all[2].duration_ms, None);
    assert_ne!(all[0].id, all[2].id);
}
#[test]
fn interleaved_main_and_failure_keep_prior_members_and_result() {
    let mut other = started(2, ActionKey::DefineChange, Some(20));
    other.summary.source = HistorySource::Action {
        execution_id: crate::action::ActionExecutionId::from("other".to_string()),
        revision: 1,
    };
    let db = materialize(&[
        started(1, ActionKey::DefineChange, Some(10)),
        other,
        step(3, ActionStepStatus::Failed, Some(10), Some(30)),
        settled(
            4,
            ActionKey::DefineChange,
            ActionStatus::Completed,
            Some(40),
        ),
    ]);
    let all = main(&db);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].order_sequence, 1);
    assert!(!all[0].end_recorded);
    assert_eq!(all[0].member_count, 1);
    assert_eq!(all[2].result, HistoryResult::Failed);
    assert_eq!(all[3].result, HistoryResult::Succeeded);
    assert_eq!(all[3].duration_ms, None);
    assert!(all[3].fragment);
}
#[test]
fn baseline_orphan_has_type_without_borrowing_actor_or_start() {
    let db = materialize(&[step(1, ActionStepStatus::Failed, Some(10), Some(11))]);
    let all = main(&db);
    assert_eq!(all.len(), 1);
    assert!(matches!(
        all[0].content,
        HistoryNodeContent::Action {
            key: ActionKey::DefineChange,
            ..
        }
    ));
    assert_eq!(all[0].actor, None);
    assert!(all[0].fragment);
    assert_eq!(all[0].duration_ms, None);
    assert!(!all[0].end_recorded);
}
#[test]
fn delayed_hidden_promotion_uses_trigger_without_inserting_before_read_tail() {
    let db = materialize(&[
        started(1, ActionKey::DefineChange, Some(1)),
        settled(2, ActionKey::DefineChange, ActionStatus::Completed, Some(2)),
    ]);
    let (p, c) = ids();
    let first = nodes(&db, &p, &c, &HistoryNodeQuery::default()).unwrap();
    let old = first.items[0].id.clone();
    let mut db = db;
    let mut hidden = started(3, ActionKey::AgentTurn, Some(3));
    hidden.summary.source = HistorySource::Action {
        execution_id: crate::action::ActionExecutionId::from("hidden".to_string()),
        revision: 1,
    };
    let mut fail = settled(4, ActionKey::AgentTurn, ActionStatus::Failed, Some(4));
    fail.summary.source = hidden.summary.source.clone();
    if let HistoryData::ActionSettled { receipt } = &mut fail.data {
        receipt.action_execution_id = crate::action::ActionExecutionId::from("hidden".to_string());
    }
    write(&mut db, &[hidden, fail]);
    let page = nodes(
        &db,
        &p,
        &c,
        &HistoryNodeQuery {
            limit: 30,
            cursor: first.end_cursor,
        },
    )
    .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].order_sequence, 4);
    assert_eq!(page.items[0].first_sequence, 3);
    assert_eq!(main(&db)[0].id, old);
}
#[test]
fn action_type_conflict_rolls_back_raw_sequence_and_projection() {
    let mut db = materialize(&[started(1, ActionKey::DefineChange, Some(1))]);
    let (p, c) = ids();
    let tx = db.transaction().unwrap();
    let bad = HistoryFact {
        source: action_source(),
        occurred_at_ms: Some(2),
        data: HistoryData::ActionStepRecorded {
            action_key: ActionKey::AgentTurn,
            key: "p".into(),
            status: ActionStepStatus::Active,
            started_at_ms: Some(2),
            finished_at_ms: None,
        },
    };
    let error = append(&tx, &p, &c, &[bad]).unwrap_err();
    let failure = crate::error::ScopedError::from(error);
    assert_eq!(
        failure.code,
        crate::error::ErrorScope::named("historyActionTypeConflict")
            .message("test")
            .code
    );
    assert_eq!(failure.context["expected"], "defineChange");
    assert_eq!(failure.context["actual"], "agentTurn");
    drop(tx);
    assert_eq!(main(&db)[0].member_count, 1);
    assert_eq!(
        query(&db, &p, &c, &HistoryQuery::default())
            .unwrap()
            .observed_last_sequence,
        1
    );
}
#[test]
fn projection_faults_rollback_business_raw_sequence_and_receipt_together() {
    for table in [
        "change_history_nodes",
        "change_history_node_events",
        "change_history_node_steps",
    ] {
        let mut db = crate::change_history::tests::database();
        db.execute_batch(&format!("CREATE TABLE receipts(id TEXT); CREATE TRIGGER fault BEFORE INSERT ON {table} BEGIN SELECT RAISE(ABORT,'projection fault'); END;")).unwrap();
        let (p, c) = ids();
        let tx = db.transaction().unwrap();
        tx.execute("UPDATE changes SET revision=9", []).unwrap();
        tx.execute("INSERT INTO receipts VALUES ('new')", [])
            .unwrap();
        let mut event = step(1, ActionStepStatus::Active, Some(1), None);
        event.summary.source = action_source();
        assert!(
            append(
                &tx,
                &p,
                &c,
                &[HistoryFact {
                    source: event.summary.source,
                    data: event.data,
                    occurred_at_ms: Some(1)
                }]
            )
            .is_err()
        );
        drop(tx);
        let revision: i64 = db
            .query_row("SELECT revision FROM changes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(revision, 0);
        for t in [
            "receipts",
            "change_history_events",
            "change_history_streams",
            "change_history_nodes",
            "change_history_node_events",
            "change_history_node_steps",
        ] {
            let count: i64 = db
                .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 0, "{table} rollback {t}");
        }
    }
}
#[test]
fn unreadable_projection_fails_without_rebuilding_from_raw() {
    let db = materialize(&[started(1, ActionKey::DefineChange, Some(1))]);
    db.execute("UPDATE change_history_nodes SET summary_json='{}'", [])
        .unwrap();
    let (p, c) = ids();
    assert!(nodes(&db, &p, &c, &HistoryNodeQuery::default()).is_err());
    let count: i64 = db
        .query_row("SELECT count(*) FROM change_history_events", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);
}
