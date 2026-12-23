#![cfg(test)]

use super::*;

#[test]
fn catalog_follows_live_work_and_unanswered_questions_without_loading_content() {
    let (_temp, _, session, db) = setup();
    let catalog = || read::query(&db, ExplorationQuery::Catalog).unwrap();
    let id = session.as_str();
    db.execute(
        r#"INSERT INTO turns (id, session_id, event_id, status, phase, started_at_ms, revision)
           VALUES ('turn', ?1, 'event', '"running"', '"streaming"', 12, 1)"#,
        [id],
    )
    .unwrap();
    let initial = catalog();
    assert_eq!(initial["conversations"][0]["id"], id);
    assert_eq!(initial["conversations"][0]["running"], true);
    assert_eq!(initial["conversations"][0]["pending"], false);

    db.execute(
        "INSERT INTO changes(id,title,description,stage,execution_state,revision,
         stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,workspace_revision)
         VALUES ('one','Title','not in the catalog','Running','idle',1,'{}','[]','[]','one','planned',0)",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE sessions SET subject_kind='change',subject_key='one' WHERE id=?1",
        [id],
    )
    .unwrap();
    db.execute(
        r#"INSERT INTO session_interactions (id, session_id, change_id, record_json)
           VALUES ('q', ?1, 'one', '{"kind":"questions","payload":"private question","result":null}')"#,
        [id],
    )
    .unwrap();
    let waiting = catalog();
    assert_eq!(waiting["conversations"], json!([]));
    assert_eq!(waiting["changes"][0]["stage"], "Running");
    assert_eq!(waiting["changes"][0]["pending"], true);
    assert_eq!(waiting["changes"][0]["running"], true);
    assert!(!waiting.to_string().contains("private question"));
    assert!(!waiting.to_string().contains("not in the catalog"));

    db.execute(
        "UPDATE session_interactions SET record_json=json_set(record_json,'$.result','answered') WHERE id='q'",
        [],
    )
    .unwrap();
    assert_eq!(catalog()["changes"][0]["pending"], false);
    db.execute(
        r#"UPDATE turns SET status='"completed"',outcome='"completed"',finished_at_ms=19 WHERE id='turn'"#,
        [],
    )
    .unwrap();
    db.execute("UPDATE changes SET stage='Ready' WHERE id='one'", [])
        .unwrap();
    let ready = catalog();
    assert_eq!(ready["changes"][0]["stage"], "Ready");
    assert_eq!(ready["changes"][0]["running"], false);
}
