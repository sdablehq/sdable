#![cfg(test)]
use super::*;

#[test]
fn new_project_has_one_verified_database_and_rejects_changed_retry() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    let path = root.path().join("project.sqlite3");
    ProjectDatabase::create(&path, &project).unwrap();
    ProjectDatabase::verify_empty_new_project(&path, &project).unwrap();
    assert!(ProjectDatabase::open(&path, &ProjectId::from("other".to_string())).is_err());
    let db = ProjectDatabase::open(&path, &project).unwrap();
    db.execute(
        "INSERT INTO session_command_receipts VALUES('x','hash','{}')",
        [],
    )
    .unwrap();
    assert!(ProjectDatabase::verify_empty_new_project(&path, &project).is_err());
}

#[test]
fn formal_v1_baseline_rejects_non_current_layouts_and_preserves_the_file() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    let path = root.path().join("project.sqlite3");
    ProjectDatabase::create(&path, &project).unwrap();
    assert_eq!(PROJECT_LAYOUT_VERSION, 1);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA user_version=63;").unwrap();
    drop(db);

    assert!(ProjectDatabase::open(&path, &project).is_err());
    assert!(ProjectDatabase::open_read(&path, &project).is_err());
    let stored: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored, 63);
}

#[test]
fn project_open_rejects_missing_required_schema_and_unregistered_trigger() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project".to_string());
    for (name, mutation) in [
        (
            "missing-table.sqlite3",
            "DROP TABLE session_command_receipts",
        ),
        (
            "missing-column.sqlite3",
            "ALTER TABLE configuration_values RENAME COLUMN envelope TO payload",
        ),
    ] {
        let path = root.path().join(name);
        ProjectDatabase::create(&path, &project).unwrap();
        let db = Connection::open(&path).unwrap();
        db.execute_batch(mutation).unwrap();
        drop(db);
        assert!(ProjectDatabase::open(&path, &project).is_err(), "{name}");
    }
    let path = root.path().join("extra-column.sqlite3");
    ProjectDatabase::create(&path, &project).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("ALTER TABLE changes ADD COLUMN injected TEXT")
        .unwrap();
    drop(db);
    ProjectDatabase::open(&path, &project).unwrap();

    let path = root.path().join("trigger.sqlite3");
    ProjectDatabase::create(&path, &project).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER injected AFTER INSERT ON changes BEGIN SELECT 1; END")
        .unwrap();
    drop(db);
    assert!(ProjectDatabase::open(&path, &project).is_err());
}
