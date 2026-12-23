#![cfg(test)]
use super::*;
use crate::project_storage::ProjectDatabase;
use rusqlite::Connection;

pub(super) fn event(id: &str, body: &str) -> HistoryEntry {
    HistoryEntry::new(SessionEvent {
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: vec![format!("data:image/png;base64,{}", "YQ==".repeat(9000))],
        image_offsets: vec![1],
        source: Some(SessionMessageSource::Composer),
        event_id: id.to_owned(),
        sequence: 0,
        kind: SessionEventKind::UserMessage,
        content: body.to_owned(),
        parts: Vec::new(),
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    })
}

pub(super) fn fixture() -> (tempfile::TempDir, ProjectId, SessionId, Connection) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("project.sqlite3");
    let project = ProjectId::from("project:local-history".to_owned());
    let mut store = SessionStore::default();
    let id = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let db = ProjectDatabase::open(&path, &project).unwrap();
    (temp, project, id, db)
}

#[test]
fn original_images_are_shared_and_released_at_last_reference_only() {
    let (_temp, _project, id, mut db) = fixture();
    let item = event("one", " 中😀\n ");
    let save = |row| HistoryEdit::Publish {
        session: id.clone(),
        entry: Box::new(row),
        streaming: false,
    };
    let tx = db.transaction().unwrap();
    storage::apply(&tx, &save(item.clone())).unwrap();
    storage::apply(&tx, &save(event("two", " 中😀\n "))).unwrap();
    storage::apply(&tx, &save(item.clone())).unwrap();
    tx.commit().unwrap();
    let counts = || {
        db.query_row("SELECT (SELECT COUNT(*) FROM session_history_images), COUNT(*), COUNT(used_at_ms), SUM(used_at_ms) FROM session_history_references",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,Option<i64>>(3)?))).unwrap()
    };
    let observed = counts();
    assert_eq!((observed.0, observed.1, observed.2), (1, 2, 2));
    let first = storage::read(&db, &id, None, 1).unwrap();
    assert_eq!(first.earlier, 1);
    assert_eq!(first.entries[0].entry.event.event_id, "two");
    let second = storage::read(&db, &id, Some(first.earlier), 1).unwrap();
    assert_eq!(second.entries[0].entry.event, item.event);
    assert_eq!(observed, counts());
    db.execute("DELETE FROM session_history WHERE event_id='one'", [])
        .unwrap();
    assert_eq!(counts().0, 1);
    db.execute("DELETE FROM sessions WHERE id=?1", [id.as_str()])
        .unwrap();
    assert_eq!(counts(), (0, 0, 0, None));
}

#[test]
fn old_pages_fill_gaps_without_overwriting_inputs_or_inflating_unrequested_bodies() {
    let (_temp, _project, id, db) = fixture();
    storage::apply(
        &db,
        &HistoryEdit::Publish {
            session: id.clone(),
            entry: Box::new(event("sent", "原话")),
            streaming: false,
        },
    )
    .unwrap();
    let backfill = HistoryEdit::Recover {
        session: id.clone(),
        entries: vec![event("past", "旧记录"), event("sent", "flattened")],
        more: true,
    };
    storage::apply(&db, &backfill).unwrap();
    storage::apply(&db, &backfill).unwrap();
    let window = storage::read(&db, &id, None, 10).unwrap();
    assert!(window.gap);
    assert_eq!(window.entries.len(), 2);
    assert_eq!(window.entries[0].entry.event.content, "旧记录");
    assert_eq!(window.entries[1].entry.event.content, "原话");
    db.execute(
        "UPDATE session_history SET payload=X'00' WHERE event_id='past'",
        [],
    )
    .unwrap();
    assert!(storage::read(&db, &id, None, 1).is_ok());
    assert!(storage::read(&db, &id, Some(1), 1).is_err());
}

#[test]
fn overlapping_recovery_fills_the_middle_and_keeps_the_order_across_duplicate_pages() {
    let (_temp, _project, id, db) = fixture();
    let replay = |names: &[&str]| {
        storage::apply(
            &db,
            &HistoryEdit::Recover {
                session: id.clone(),
                entries: names.iter().map(|name| event(name, name)).collect(),
                more: false,
            },
        )
        .unwrap();
    };
    replay(&["a", "c", "e"]);
    replay(&["c", "d", "e", "f"]);
    replay(&["a", "b", "c"]);
    replay(&["c", "d", "e", "f"]);
    replay(&["0", "a"]);
    let rows = storage::read(&db, &id, None, 10).unwrap();
    let ids: Vec<_> = rows
        .entries
        .iter()
        .map(|item| item.entry.event.event_id.as_str())
        .collect();
    assert_eq!(ids, ["0", "a", "b", "c", "d", "e", "f"]);
    assert!(rows.entries.iter().all(|item| item.revision == 0));
}

#[test]
fn an_image_only_revision_replaces_the_old_reference_without_touching_the_prose() {
    let (_temp, _project, id, db) = fixture();
    let mut item = event("answer", "截图");
    for source in ["data:image/png;base64,YQ==", "data:image/png;base64,Yg=="] {
        item.event.images[0] = source.to_owned();
        storage::apply(
            &db,
            &HistoryEdit::Recover {
                session: id.clone(),
                entries: vec![item.clone()],
                more: false,
            },
        )
        .unwrap();
    }
    let saved = storage::read(&db, &id, None, 1).unwrap();
    assert_eq!(saved.entries[0].entry.event, item.event);
    assert_eq!(saved.entries[0].revision, 1);
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM session_history_images", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn transaction_failure_rolls_back_an_admitted_message_and_its_attachments() {
    let (_temp, _project, id, mut db) = fixture();
    let tx = db.transaction().unwrap();
    storage::apply(
        &tx,
        &HistoryEdit::Publish {
            session: id.clone(),
            entry: Box::new(event("sent", "secret")),
            streaming: false,
        },
    )
    .unwrap();
    tx.rollback().unwrap();
    assert!(
        storage::read(&db, &id, None, 50)
            .unwrap()
            .entries
            .is_empty()
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM session_history_images", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn shared_image_inside_resource_and_tool_is_restored_losslessly_without_counting_replay_as_use() {
    let (_temp, _project, id, db) = fixture();
    let mut row = event("provider", "图");
    let image = row.event.images[0].clone();
    row.event.parts.push(SessionMessagePart {
        id: "tool".into(),
        provider_turn_id: None,
        provider_item_id: None,
        activity_kind: None,
        message_phase: None,
        kind: SessionMessagePartKind::ToolCall,
        text: "保留诊断".into(),
        content: Some(SessionContentBlock::Resource {
            uri: "file:///example".into(),
            mime_type: None,
            text: None,
            image: Some(image.clone()),
        }),
        tool_name: Some("read".into()),
        tool_data: Some(SessionToolData {
            content: Some(vec![SessionToolContent::Image { source: image }]),
            ..Default::default()
        }),
        arguments: None,
        arguments_truncated: false,
        result: Some("error".into()),
        result_truncated: true,
        action_execution_id: None,
        status: SessionMessagePartStatus::Failed,
    });
    storage::apply(
        &db,
        &HistoryEdit::Recover {
            session: id.clone(),
            entries: vec![row.clone()],
            more: false,
        },
    )
    .unwrap();
    let saved = storage::read(&db, &id, None, 50).unwrap();
    assert_eq!(saved.entries[0].entry.event, row.event);
    let refs=db.query_row("SELECT COUNT(*),COUNT(DISTINCT digest),COUNT(used_at_ms) FROM session_history_references",[],|r|
        Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))).unwrap();
    assert_eq!(refs, (3, 1, 0));
}
