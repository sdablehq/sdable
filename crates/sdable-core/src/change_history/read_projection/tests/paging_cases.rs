#![cfg(test)]
use super::*;
#[test]
fn three_hundred_progress_facts_have_one_stable_node_and_independent_pages() {
    let mut db = materialize(&[started(1, ActionKey::DefineChange, Some(10))]);
    let initial = main(&db).remove(0);
    let (p, c) = ids();
    let mut events = Vec::new();
    for n in 0..160 {
        let mut active = step(2 + n * 2, ActionStepStatus::Active, Some(20 + n * 2), None);
        let mut done = step(
            3 + n * 2,
            ActionStepStatus::Completed,
            Some(20 + n * 2),
            Some(21 + n * 2),
        );
        if let HistoryData::ActionStepRecorded { key, .. } = &mut active.data {
            *key = format!("step-{n}");
        }
        if let HistoryData::ActionStepRecorded { key, .. } = &mut done.data {
            *key = format!("step-{n}");
        }
        events.extend([active, done]);
    }
    events.push(settled(
        322,
        ActionKey::DefineChange,
        ActionStatus::Completed,
        Some(400),
    ));
    write(&mut db, &events);
    for size in [1, 30, 100] {
        let page = nodes(
            &db,
            &p,
            &c,
            &HistoryNodeQuery {
                limit: size,
                cursor: None,
            },
        )
        .unwrap();
        assert_eq!(page.items.len(), 1);
        let n = &page.items[0];
        assert_eq!(n.id, initial.id);
        assert_eq!(n.order_sequence, 1);
        assert_eq!(n.member_count, 322);
        assert_eq!(n.step_count, 160);
        assert_eq!(n.duration_ms, Some(390));
        assert_eq!(n.result, HistoryResult::Succeeded);
        assert!(!n.fragment);
        assert!(page.next_cursor.is_none());
        assert!(page.end_cursor.is_some());
        let mut cursor = None;
        let mut lines = Vec::new();
        loop {
            let page = steps(
                &db,
                &p,
                &c,
                &HistoryStepQuery {
                    history_version: 1,
                    node_id: n.id.clone(),
                    limit: size,
                    cursor,
                },
            )
            .unwrap();
            lines.extend(page.items);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(lines.len(), 160);
        assert!(
            lines
                .iter()
                .all(|l| l.status == ActionStepStatus::Completed)
        );
        assert_eq!(
            lines
                .iter()
                .map(|l| &l.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            160
        );
        for target in [
            HistoryMemberTarget::Node {
                node_id: n.id.clone(),
            },
            HistoryMemberTarget::Execution {
                execution_id: "x".into(),
            },
        ] {
            let mut cursor = None;
            let mut all = Vec::new();
            loop {
                let page = members(
                    &db,
                    &p,
                    &c,
                    &HistoryMemberQuery {
                        history_version: 1,
                        target: target.clone(),
                        limit: size,
                        cursor,
                    },
                )
                .unwrap();
                all.extend(page.items);
                cursor = page.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
            assert_eq!(all.len(), 322);
            assert_eq!(
                all.iter().map(|s| s.sequence).collect::<Vec<_>>(),
                (1..=322).collect::<Vec<_>>()
            );
        }
        let mut cursor = None;
        let mut all = Vec::new();
        loop {
            let page = query(
                &db,
                &p,
                &c,
                &HistoryQuery {
                    limit: size,
                    cursor,
                },
            )
            .unwrap();
            all.extend(page.items);
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(all.len(), 322);
    }
    let refreshed = nodes_by_id(&db, &p, &c, 1, &[initial.id.clone()]).unwrap();
    assert_eq!(
        refreshed.items[0].anchor_event_id,
        main(&db)[0].anchor_event_id
    );
    db.execute("UPDATE change_history_events SET payload_json='{}'", [])
        .unwrap();
    assert_eq!(main(&db)[0].id, initial.id);
}
#[test]
fn tail_cursor_survives_empty_page_and_append_without_version_increment() {
    let mut db = materialize(&[started(1, ActionKey::DefineChange, Some(1))]);
    let (p, c) = ids();
    let first = nodes(&db, &p, &c, &HistoryNodeQuery::default()).unwrap();
    let tail = first.end_cursor.unwrap();
    let empty = nodes(
        &db,
        &p,
        &c,
        &HistoryNodeQuery {
            limit: 1,
            cursor: Some(tail.clone()),
        },
    )
    .unwrap();
    assert!(empty.items.is_empty());
    assert_eq!(empty.end_cursor.unwrap().node_id, tail.node_id);
    write(&mut db, &[human(2)]);
    let next = nodes(
        &db,
        &p,
        &c,
        &HistoryNodeQuery {
            limit: 1,
            cursor: Some(tail.clone()),
        },
    )
    .unwrap();
    assert_eq!(next.items.len(), 1);
    assert_eq!(next.metadata.history_version, 1);
    let mut wrong = tail;
    wrong.change_id = ChangeId::from("other".to_string());
    assert!(
        nodes(
            &db,
            &p,
            &c,
            &HistoryNodeQuery {
                limit: 1,
                cursor: Some(wrong)
            }
        )
        .is_err()
    );
}
#[test]
fn node_step_member_and_raw_cursors_reject_wrong_scope_or_deleted_version() {
    let mut db = materialize(&[
        started(1, ActionKey::DefineChange, Some(1)),
        step(2, ActionStepStatus::Completed, Some(1), Some(2)),
        human(3),
    ]);
    let (p, c) = ids();
    let page = nodes(
        &db,
        &p,
        &c,
        &HistoryNodeQuery {
            limit: 1,
            cursor: None,
        },
    )
    .unwrap();
    let id = page.items[0].id.clone();
    let step = steps(
        &db,
        &p,
        &c,
        &HistoryStepQuery {
            history_version: 1,
            node_id: id.clone(),
            limit: 1,
            cursor: None,
        },
    )
    .unwrap();
    let member = members(
        &db,
        &p,
        &c,
        &HistoryMemberQuery {
            history_version: 1,
            target: HistoryMemberTarget::Node {
                node_id: id.clone(),
            },
            limit: 1,
            cursor: None,
        },
    )
    .unwrap();
    let raw = query(
        &db,
        &p,
        &c,
        &HistoryQuery {
            limit: 1,
            cursor: None,
        },
    )
    .unwrap();
    let mut wrong = step.end_cursor.clone().unwrap();
    wrong.node_id = "other".into();
    assert!(
        steps(
            &db,
            &p,
            &c,
            &HistoryStepQuery {
                history_version: 1,
                node_id: id.clone(),
                limit: 1,
                cursor: Some(wrong)
            }
        )
        .is_err()
    );
    let mut wrong = member.end_cursor.clone().unwrap();
    wrong.target = HistoryMemberTarget::Execution {
        execution_id: "x".into(),
    };
    assert!(
        members(
            &db,
            &p,
            &c,
            &HistoryMemberQuery {
                history_version: 1,
                target: HistoryMemberTarget::Node {
                    node_id: id.clone()
                },
                limit: 1,
                cursor: Some(wrong)
            }
        )
        .is_err()
    );
    let tx = db.transaction().unwrap();
    tx.execute("UPDATE changes SET stage='Cancelled'", [])
        .unwrap();
    delete(&tx, &p, &c, "delete", Some(9)).unwrap();
    tx.commit().unwrap();
    assert!(
        nodes(
            &db,
            &p,
            &c,
            &HistoryNodeQuery {
                limit: 1,
                cursor: page.end_cursor
            }
        )
        .is_err()
    );
    assert!(nodes_by_id(&db, &p, &c, 1, &[id.clone()]).is_err());
    assert!(
        steps(
            &db,
            &p,
            &c,
            &HistoryStepQuery {
                history_version: 1,
                node_id: id.clone(),
                limit: 1,
                cursor: step.end_cursor
            }
        )
        .is_err()
    );
    assert!(
        members(
            &db,
            &p,
            &c,
            &HistoryMemberQuery {
                history_version: 1,
                target: HistoryMemberTarget::Node { node_id: id },
                limit: 1,
                cursor: member.end_cursor
            }
        )
        .is_err()
    );
    assert!(
        query(
            &db,
            &p,
            &c,
            &HistoryQuery {
                limit: 1,
                cursor: raw.end_cursor
            }
        )
        .is_err()
    );
    assert_eq!(main(&db).len(), 1);
    let tx = db.transaction().unwrap();
    remove(&tx, &p, &c).unwrap();
    tx.execute("DELETE FROM changes", []).unwrap();
    tx.commit().unwrap();
    assert!(nodes(&db, &p, &c, &HistoryNodeQuery::default()).is_err());
    for table in [
        "change_history_nodes",
        "change_history_node_events",
        "change_history_node_steps",
    ] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
