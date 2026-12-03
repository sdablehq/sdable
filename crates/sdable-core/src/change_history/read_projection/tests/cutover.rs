#![cfg(test)]
use super::*;

#[test]
fn retained_facts_expire_before_the_first_write_and_a_retry_starts_a_new_segment() {
    let (p, c) = ids();
    let fixture = materialize(&[
        human(1),
        started(2, ActionKey::DefineChange, Some(20)),
        step(3, ActionStepStatus::Active, Some(30), None),
    ]);
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("change.sqlite3");
    fixture
        .execute("VACUUM INTO ?1", [file.to_str().unwrap()])
        .unwrap();
    let mut db = Connection::open(&file).unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    let old = query(&db, &p, &c, &HistoryQuery::default()).unwrap();
    let decision = &old.items[0].event_id;
    let old_main = nodes(&db, &p, &c, &HistoryNodeQuery::default()).unwrap();
    let old_node = old_main.items.last().unwrap().id.clone();
    let original: String = db
        .query_row(
            "SELECT payload_json FROM change_history_events WHERE event_id=?1",
            [decision],
            |r| r.get(0),
        )
        .unwrap();
    db.execute_batch(
        "UPDATE change_history_events SET schema_version=sequence+1;
         UPDATE change_history_events SET payload_json='{}' WHERE sequence=3;",
    )
    .unwrap();

    let fresh = query(&db, &p, &c, &HistoryQuery::default()).unwrap();
    let version = fresh.history_version;
    assert_eq!(version, old.history_version + 1);
    assert_eq!(fresh.complete_from_sequence, Some(4));
    assert!(fresh.has_earlier_gap && !fresh.has_raw_events && fresh.items.is_empty());
    assert!(matches!(
        query(
            &db,
            &p,
            &c,
            &HistoryQuery {
                limit: 1,
                cursor: old.end_cursor
            }
        ),
        Err(AuthorityError::HistoryVersionChanged { .. })
    ));
    assert!(matches!(
        nodes(
            &db,
            &p,
            &c,
            &HistoryNodeQuery {
                limit: 1,
                cursor: old_main.end_cursor
            }
        ),
        Err(AuthorityError::HistoryVersionChanged { .. })
    ));
    let main = nodes(&db, &p, &c, &HistoryNodeQuery::default()).unwrap();
    assert!(main.items.is_empty() && !main.metadata.has_raw_events);
    assert!(nodes_by_id(&db, &p, &c, version, std::slice::from_ref(&old_node)).is_err());
    let step_query = HistoryStepQuery {
        history_version: version,
        node_id: old_node.clone(),
        limit: 1,
        cursor: None,
    };
    assert!(steps(&db, &p, &c, &step_query).is_err());
    let execution = HistoryMemberQuery {
        history_version: version,
        target: HistoryMemberTarget::Execution {
            execution_id: "x".into(),
        },
        limit: 20,
        cursor: None,
    };
    assert!(members(&db, &p, &c, &execution).unwrap().items.is_empty());
    assert!(
        members(
            &db,
            &p,
            &c,
            &HistoryMemberQuery {
                target: HistoryMemberTarget::Node { node_id: old_node },
                ..execution.clone()
            }
        )
        .is_err()
    );
    assert!(matches!(
        detail(&db, &p, &c, decision, old.history_version),
        Err(AuthorityError::HistoryVersionChanged { .. })
    ));
    assert!(detail(&db, &p, &c, decision, version).is_err());

    let done = step(4, ActionStepStatus::Completed, Some(30), Some(40));
    db.execute_batch(
        "CREATE TEMP TRIGGER fail_projection BEFORE INSERT ON change_history_nodes
         BEGIN SELECT RAISE(ABORT,'interrupted first v1 write'); END;",
    )
    .unwrap();
    {
        let tx = db.transaction().unwrap();
        let fact = HistoryFact {
            source: done.summary.source.clone(),
            occurred_at_ms: done.summary.occurred_at_ms,
            data: done.data.clone(),
        };
        assert!(append(&tx, &p, &c, &[fact]).is_err());
    }
    let durable: (i64, i64, i64) = db
        .query_row(
            "SELECT history_version,last_sequence,(SELECT count(*) FROM change_history_nodes)
         FROM change_history_streams WHERE change_id=?1",
            [c.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(durable, (1, 3, 2));
    drop(db);
    let mut db = Connection::open(file).unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    assert_eq!(
        query(&db, &p, &c, &HistoryQuery::default())
            .unwrap()
            .history_version,
        version
    );

    write(
        &mut db,
        &[
            done,
            settled(
                5,
                ActionKey::DefineChange,
                ActionStatus::Completed,
                Some(50),
            ),
        ],
    );
    let first = query(
        &db,
        &p,
        &c,
        &HistoryQuery {
            limit: 1,
            cursor: None,
        },
    )
    .unwrap();
    assert_eq!(first.history_version, version);
    assert_eq!(first.complete_from_sequence, Some(4));
    let second = query(
        &db,
        &p,
        &c,
        &HistoryQuery {
            limit: 1,
            cursor: first.next_cursor,
        },
    )
    .unwrap();
    assert_eq!((first.items[0].sequence, second.items[0].sequence), (4, 5));
    assert_eq!(second.items[0].schema_version, 1);
    assert!(matches!(
        detail(&db, &p, &c, &second.items[0].event_id, version)
            .unwrap()
            .data,
        HistoryData::ActionSettled { .. }
    ));
    assert!(detail(&db, &p, &c, decision, version).is_err());

    let new_nodes = nodes(&db, &p, &c, &HistoryNodeQuery::default())
        .unwrap()
        .items;
    assert_eq!(new_nodes.len(), 1);
    let fragment = &new_nodes[0];
    assert!(fragment.fragment && fragment.actor.is_none() && fragment.duration_ms.is_none());
    assert_eq!(
        (
            fragment.first_sequence,
            fragment.member_count,
            fragment.step_count
        ),
        (4, 2, 1)
    );
    let lines = steps(
        &db,
        &p,
        &c,
        &HistoryStepQuery {
            node_id: fragment.id.clone(),
            ..step_query
        },
    )
    .unwrap();
    assert_eq!(lines.items[0].first_sequence, 4);
    let visible = members(&db, &p, &c, &execution).unwrap();
    assert_eq!(
        visible.items.iter().map(|s| s.sequence).collect::<Vec<_>>(),
        [4, 5]
    );
    let retained: String = db.query_row(
        "SELECT payload_json FROM change_history_events WHERE event_id=?1 AND kind='humanDecisionRecorded'",
        [decision], |r| r.get(0)
    ).unwrap();
    assert_eq!(retained, original);
}
