#![cfg(test)]

use super::*;

#[test]
fn renamed_tables_reopen_with_their_data_but_missing_json_constraint_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("quoted-tables".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();

    let db = ProjectDatabase::open(&path, &project).unwrap();
    db.execute_batch(
        "INSERT INTO work_gate_sequence VALUES (1,7);
         ALTER TABLE work_gate_sequence RENAME TO next_sequence;
         ALTER TABLE next_sequence RENAME TO work_gate_sequence;
         DROP INDEX definition_plan_sources_turn;
         ALTER TABLE definition_plan_version_sources RENAME TO next_sources;
         ALTER TABLE next_sources RENAME TO definition_plan_version_sources;
         CREATE INDEX definition_plan_sources_turn ON definition_plan_version_sources(turn_id);",
    )
    .unwrap();
    drop(db);

    let reader = ProjectDatabase::open_read(&path, &project).unwrap();
    let ordinal: i64 = reader
        .query_row(
            "SELECT next_ordinal FROM work_gate_sequence WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ordinal, 7);
    drop(reader);

    let db = ProjectDatabase::open(&path, &project).unwrap();
    db.execute_batch(
        r#"DROP TABLE work_gate_results;
           CREATE TABLE "work_gate_results" (
               ordinal INTEGER NOT NULL CHECK(ordinal>=0),
               change_id TEXT NOT NULL,
               action_id TEXT NOT NULL,
               record_json TEXT NOT NULL,
               PRIMARY KEY(ordinal)
           ) STRICT;
           CREATE INDEX work_gate_results_change ON work_gate_results(change_id,ordinal);"#,
    )
    .unwrap();
    drop(db);
    assert!(matches!(
        ProjectDatabase::open(&path, &project),
        Err(ProjectStorageError::Invalid(detail)) if detail.contains("work_gate_results")
    ));
}
