#![cfg(test)]
use super::*;

pub(super) fn database() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    crate::project_storage::bind_new_database_owner(&mut db, &ProjectId::from("p".to_string()))
        .unwrap();
    db.execute_batch("PRAGMA foreign_keys=ON; CREATE TABLE changes(id TEXT PRIMARY KEY,stage TEXT,revision INTEGER,frozen_definition_json TEXT,candidate_basis TEXT); INSERT INTO changes VALUES('c','Draft',0,NULL,NULL);").unwrap();
    initialize_schema(&db).unwrap();
    db
}
pub(super) fn fact(text: &str) -> HistoryFact {
    HistoryFact {
        source: HistorySource::Change {
            revision: 0,
            command_id: None,
        },
        occurred_at_ms: None,
        data: HistoryData::DraftUpdated {
            fields: vec![DraftField::Description(text.into())],
        },
    }
}
fn ids() -> (ProjectId, ChangeId) {
    (
        ProjectId::from("p".to_string()),
        ChangeId::from("c".to_string()),
    )
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn evidence_fact(content: &str, hash: &str) -> HistoryFact {
    let record: crate::evidence::EvidenceRecord = serde_json::from_value(serde_json::json!({
        "id": "e-1", "projectId": "p", "changeId": "c", "attemptId": "a-1",
        "kind": "image", "content": content, "contentHash": hash,
        "summary": "Image original"
    }))
    .unwrap();
    HistoryFact {
        source: HistorySource::Evidence {
            evidence_id: record.id.clone(),
        },
        occurred_at_ms: Some(10),
        data: HistoryData::EvidenceRecorded { record },
    }
}

#[test]
fn history_detail_rejects_material_digest_mismatch_and_unreadable_reference() {
    let mut db = database();
    let (p, c) = ids();
    let images = tempfile::tempdir().unwrap();
    let original = "data:image/png;base64,AQID";
    let reference = crate::evidence::resources::retain(images.path(), original).unwrap();
    let digest =
        crate::evidence::resources::content_hash(crate::evidence::EvidenceKind::Image, &reference)
            .unwrap();
    let event = {
        let tx = db.transaction().unwrap();
        let event = append(&tx, &p, &c, &[evidence_fact(&reference, &digest)])
            .unwrap()
            .remove(0);
        tx.commit().unwrap();
        event
    };
    assert!(matches!(
        detail(&db, &p, &c, &event.event_id, 1).unwrap().data,
        HistoryData::EvidenceRecorded { .. }
    ));
    let original_payload: String = db
        .query_row(
            "SELECT payload_json FROM change_history_events WHERE event_id=?1",
            [&event.event_id],
            |row| row.get(0),
        )
        .unwrap();
    let mut payload: serde_json::Value = serde_json::from_str(&original_payload).unwrap();
    payload["record"]["contentHash"] = serde_json::json!("sha256:wrong");
    db.execute(
        "UPDATE change_history_events SET payload_json=?1 WHERE event_id=?2",
        (payload.to_string(), &event.event_id),
    )
    .unwrap();
    assert!(
        detail(&db, &p, &c, &event.event_id, 1)
            .unwrap_err()
            .to_string()
            .contains("digest mismatch")
    );
    payload["record"]["contentHash"] = serde_json::json!(digest);
    payload["record"]["content"] = serde_json::json!("sdable-image-v1:broken:/tmp/invalid.image");
    db.execute(
        "UPDATE change_history_events SET payload_json=?1 WHERE event_id=?2",
        (payload.to_string(), &event.event_id),
    )
    .unwrap();
    assert!(
        detail(&db, &p, &c, &event.event_id, 1)
            .unwrap_err()
            .to_string()
            .contains("Unreadable history material")
    );
    assert_eq!(
        query(&db, &p, &c, &HistoryQuery::default())
            .unwrap()
            .items
            .len(),
        1
    );
}

#[test]
fn action_history_records_identity_and_status_without_raw_diagnostics() {
    let action: crate::action::ActionExecution = serde_json::from_value(serde_json::json!({
        "id": "action-1", "projectId": "p", "changeId": "c", "domain": "change",
        "actor": {"kind": "human"}, "kind": "defineChange", "title": "Define Change",
        "presentation": "inline", "status": "failed", "startedAtMs": 1,
        "updatedAtMs": 2, "deadlineAtMs": 100, "revision": 1,
        "resultSourceTurnId": null,
        "steps": [{"key": "prepare", "status": "failed", "detail": "secret step token"}],
        "resultReason": "secret failure token", "resultSummary": {"raw": "secret result token"},
        "recoverable": true
    }))
    .unwrap();
    let facts = action_facts(None, &action);
    let serialized = serde_json::to_string(&facts).unwrap();
    assert!(serialized.contains("action-1"));
    assert!(serialized.contains("failed"));
    assert!(!serialized.contains("secret step token"));
    assert!(!serialized.contains("secret failure token"));
    assert!(!serialized.contains("secret result token"));
}

#[test]
fn event_and_object_failure_roll_back_sequence_and_content() {
    let mut db = database();
    let (p, c) = ids();
    assert!(append(&db, &p, &c, &[fact("outside transaction")]).is_err());
    db.execute_batch("CREATE TEMP TRIGGER reject_history BEFORE INSERT ON change_history_events BEGIN SELECT RAISE(ABORT,'injected disk failure'); END;").unwrap();
    {
        let tx = db.transaction().unwrap();
        tx.execute("UPDATE changes SET revision=1", []).unwrap();
        assert!(append(&tx, &p, &c, &[fact("secret draft")]).is_err());
    }
    assert_eq!(count(&db, "change_history_events"), 0);
    assert_eq!(count(&db, "change_history_streams"), 0);
    assert_eq!(
        db.query_row("SELECT revision FROM changes", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DROP TRIGGER reject_history;").unwrap();
    let tx = db.transaction().unwrap();
    let written = append(&tx, &p, &c, &[fact("kept")]).unwrap();
    tx.commit().unwrap();
    assert_eq!(written[0].sequence, 1);
}

#[test]
fn bounded_pages_are_stable_across_appends_and_old_versions_fail_after_delete() {
    let mut db = database();
    let (p, c) = ids();
    {
        let tx = db.transaction().unwrap();
        append(&tx, &p, &c, &[fact("one"), fact("two"), fact("three")]).unwrap();
        tx.commit().unwrap();
    }
    let first = query(
        &db,
        &p,
        &c,
        &HistoryQuery {
            limit: 2,
            cursor: None,
        },
    )
    .unwrap();
    assert_eq!(first.items.len(), 2);
    assert!(first.next_cursor.is_some());
    assert!(first.has_earlier_gap);
    assert!(!json(&first).unwrap().contains("three"));
    {
        let tx = db.transaction().unwrap();
        append(&tx, &p, &c, &[fact("four")]).unwrap();
        tx.commit().unwrap();
    }
    let next = query(
        &db,
        &p,
        &c,
        &HistoryQuery {
            limit: 2,
            cursor: first.next_cursor.clone(),
        },
    )
    .unwrap();
    assert_eq!(next.history_version, first.history_version);
    assert_eq!(
        next.items.iter().map(|i| i.sequence).collect::<Vec<_>>(),
        vec![3, 4]
    );
    assert!(
        query(
            &db,
            &p,
            &c,
            &HistoryQuery {
                limit: 101,
                cursor: None
            }
        )
        .is_err()
    );
    let deleted = {
        let tx = db.transaction().unwrap();
        tx.execute("UPDATE changes SET stage='Cancelled'", [])
            .unwrap();
        let d = delete(&tx, &p, &c, "cleanup:one", Some(42)).unwrap();
        tx.commit().unwrap();
        d
    };
    assert_eq!(deleted.sequence, 5);
    assert!(matches!(
        query(
            &db,
            &p,
            &c,
            &HistoryQuery {
                limit: 2,
                cursor: first.next_cursor
            }
        ),
        Err(AuthorityError::HistoryVersionChanged {
            expected: 1,
            actual: 2
        })
    ));
    assert!(detail(&db, &p, &c, &first.items[0].event_id, first.history_version).is_err());
    let final_page = query(&db, &p, &c, &HistoryQuery::default()).unwrap();
    assert_eq!(final_page.items.len(), 1);
    assert_eq!(final_page.history_version, 2);
    let raw: String = db
        .query_row("SELECT payload_json FROM change_history_events", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(!raw.contains("description"));
    assert!(!raw.contains("Description"));
    {
        let tx = db.transaction().unwrap();
        assert_eq!(
            delete(&tx, &p, &c, "cleanup:one", Some(999))
                .unwrap()
                .event_id,
            deleted.event_id
        );
        assert!(append(&tx, &p, &c, &[fact("late")]).is_err());
        tx.commit().unwrap();
    }
    assert_eq!(count(&db, "change_history_events"), 1);
}

#[test]
fn import_is_idempotent_owned_and_does_not_invent_coverage() {
    let mut db = database();
    let (p, c) = ids();
    let tx = db.transaction().unwrap();
    let event = import_fact(&tx, &p, &c, "legacy-review:command", &fact("original")).unwrap();
    assert_eq!(
        import_fact(&tx, &p, &c, "legacy-review:command", &fact("original"))
            .unwrap()
            .event_id,
        event.event_id
    );
    assert!(import_fact(&tx, &p, &c, "legacy-review:command", &fact("changed")).is_err());
    tx.commit().unwrap();
    let page = query(&db, &p, &c, &HistoryQuery::default()).unwrap();
    assert_eq!(page.complete_from_sequence, None);
    assert!(page.has_earlier_gap);
    assert!(page.items[0].occurred_at_ms.is_none());
    assert!(
        query(
            &db,
            &ProjectId::from("other".to_string()),
            &c,
            &HistoryQuery::default()
        )
        .is_err()
    );
    assert!(
        detail(
            &db,
            &ProjectId::from("other".to_string()),
            &c,
            &event.event_id,
            1
        )
        .is_err()
    );
    let tx = db.transaction().unwrap();
    append(&tx, &p, &c, &[fact("new")]).unwrap();
    tx.commit().unwrap();
    assert_eq!(
        query(&db, &p, &c, &HistoryQuery::default())
            .unwrap()
            .complete_from_sequence,
        Some(2)
    );
}

#[test]
fn unsupported_schema_is_not_an_empty_history_and_remove_leaves_no_body() {
    let mut db = database();
    let (p, c) = ids();
    let tx = db.transaction().unwrap();
    let event = import_fact(&tx, &p, &c, "legacy", &fact("private body")).unwrap();
    tx.commit().unwrap();
    db.execute("UPDATE change_history_events SET schema_version=99", [])
        .unwrap();
    assert!(query(&db, &p, &c, &HistoryQuery::default()).is_err());
    assert!(detail(&db, &p, &c, &event.event_id, 1).is_err());
    let tx = db.transaction().unwrap();
    remove(&tx, &p, &c).unwrap();
    tx.execute("DELETE FROM changes", []).unwrap();
    tx.commit().unwrap();
    for table in [
        "change_history_streams",
        "change_history_events",
        "change_history_imports",
    ] {
        assert_eq!(count(&db, table), 0);
    }
    assert!(query(&db, &p, &c, &HistoryQuery::default()).is_err());
    assert!(detail(&db, &p, &c, &event.event_id, 1).is_err());
    let tx = db.transaction().unwrap();
    assert!(append(&tx, &p, &c, &[fact("resurrect")]).is_err());
}
