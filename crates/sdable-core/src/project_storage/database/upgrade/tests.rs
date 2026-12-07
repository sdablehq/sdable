#![cfg(test)]
use super::*;

fn historical(directory: &Path, additions: &[&str]) -> (std::path::PathBuf, ProjectId, Connection) {
    let path = directory.join("project.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(PUBLISHED).unwrap();
    db.execute_batch(include_str!("published_v1_seed.sql"))
        .unwrap();
    db.execute_batch(
        "INSERT INTO session_command_receipts VALUES ('old-command','original-digest','{}');",
    )
    .unwrap();
    for sql in additions {
        db.execute_batch(sql).unwrap();
    }
    (path, ProjectId::from("layout-probe".to_owned()), db)
}

#[test]
fn each_real_source_preserves_business_data_and_reopens_without_reapplying() {
    for additions in [
        vec![],
        vec![INITIATIVE_DRAFTS],
        vec![INITIATIVE_DRAFTS, INITIATIVE_CONFIRMATION],
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (path, project, mut db) = historical(dir.path(), &additions);
        if !additions.is_empty() {
            db.execute_batch("INSERT INTO initiative_plan_drafts VALUES ('draft',1,0,'create',NULL,'main','base')").unwrap();
        }
        drop(recovery_reader(&path, &project).unwrap());
        assert_eq!(version(&db).unwrap(), INITIATIVE_STEP.from);
        migrate(&mut db, &project, &INITIATIVE_STEP).unwrap();
        drop(db);
        let mut intermediate = Connection::open(&path).unwrap();
        assert_eq!(version(&intermediate).unwrap(), INITIATIVE_STEP.to);
        migrate(&mut intermediate, &project, &INITIATIVE_STEP).unwrap();
        migrate(&mut intermediate, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
        assert_eq!(
            version(&intermediate).unwrap(),
            INITIATIVE_VIEW_SOURCE_STEP.to
        );
        migrate(&mut intermediate, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
        migrate(&mut intermediate, &project, &ORCHESTRATION_STEP).unwrap();
        drop(intermediate);
        let reopened = ProjectDatabase::open(&path, &project).unwrap();
        assert_eq!(version(&reopened).unwrap(), ORCHESTRATION_STEP.to);
        assert_eq!(
            reopened
                .query_row(
                    "SELECT payload_hash FROM session_command_receipts WHERE id='old-command'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "original-digest"
        );
        if !additions.is_empty() {
            assert_eq!(reopened.query_row("SELECT destination_ref FROM initiative_plan_drafts WHERE initiative_id='draft'", [], |r| r.get::<_,String>(0)).unwrap(), "main");
        }
    }
}

#[test]
fn view_source_step_rolls_back_to_version_two_and_preserves_existing_data_on_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) =
        historical(dir.path(), &[INITIATIVE_DRAFTS, INITIATIVE_CONFIRMATION]);
    migrate(&mut db, &project, &INITIATIVE_STEP).unwrap();
    db.execute_batch(
        "INSERT INTO initiative_plan_drafts VALUES ('draft',1,0,'create',NULL,'main','base');
         PRAGMA foreign_keys=OFF;
         INSERT INTO initiative_plan_session_links VALUES ('missing','missing');",
    )
    .unwrap();
    let before = layout(&db).unwrap();
    assert!(migrate(&mut db, &project, &INITIATIVE_VIEW_SOURCE_STEP).is_err());
    drop(db);

    let mut db = Connection::open(&path).unwrap();
    assert_eq!(version(&db).unwrap(), INITIATIVE_VIEW_SOURCE_STEP.from);
    assert_eq!(layout(&db).unwrap(), before);
    assert!(ProjectDatabase::open(&path, &project).is_err());
    db.execute_batch("DELETE FROM initiative_plan_session_links")
        .unwrap();
    migrate(&mut db, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
    drop(db);

    let mut db = Connection::open(&path).unwrap();
    assert_eq!(version(&db).unwrap(), INITIATIVE_VIEW_SOURCE_STEP.to);
    assert_eq!(
        db.query_row(
            "SELECT base_commit FROM initiative_plan_drafts WHERE initiative_id='draft'",
            [],
            |row| row.get::<_, String>(0)
        )
        .unwrap(),
        "base"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM initiative_plan_view_sources",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    migrate(&mut db, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
}

#[test]
fn constraint_failure_after_ddl_rolls_back_then_retry_commits() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = historical(dir.path(), &[INITIATIVE_DRAFTS]);
    db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO initiative_plan_session_links VALUES ('missing','missing')").unwrap();
    let before = layout(&db).unwrap();
    assert!(migrate(&mut db, &project, &INITIATIVE_STEP).is_err());
    drop(db);
    let mut db = Connection::open(path).unwrap();
    assert_eq!(version(&db).unwrap(), INITIATIVE_STEP.from);
    assert_eq!(layout(&db).unwrap(), before);
    db.execute_batch("DELETE FROM initiative_plan_session_links")
        .unwrap();
    migrate(&mut db, &project, &INITIATIVE_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), INITIATIVE_STEP.to);
}

#[test]
fn incomplete_or_altered_source_never_receives_target_version() {
    for mutation in [
        "DROP INDEX initiative_plan_members_change",
        "ALTER TABLE changes ADD COLUMN unrelated TEXT",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (_, project, mut db) = historical(dir.path(), &[INITIATIVE_DRAFTS]);
        db.execute_batch(mutation).unwrap();
        let before = layout(&db).unwrap();
        assert!(migrate(&mut db, &project, &INITIATIVE_STEP).is_err());
        assert_eq!(version(&db).unwrap(), INITIATIVE_STEP.from);
        assert_eq!(layout(&db).unwrap(), before);
    }
}

fn source_v3(directory: &Path) -> (std::path::PathBuf, ProjectId, Connection) {
    let (path, project, mut db) = historical(directory, &[]);
    migrate(&mut db, &project, &INITIATIVE_STEP).unwrap();
    migrate(&mut db, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
    (path, project, db)
}

fn v3_orchestration(project: &ProjectId) -> serde_json::Value {
    serde_json::json!({
        "projectId": project,
        "revision": 11,
        "paused": false,
        "pauseReason": "",
        "workLimit": 3,
        "blockedLimit": 0,
        "authorization": {
            "id": "human-play",
            "policy": crate::orchestration::POLICY,
            "grantedAtMs": 42
        }
    })
}

fn insert_orchestration(db: &Connection, project: &ProjectId, record: &serde_json::Value) {
    db.execute(
        "INSERT INTO orchestration_projects VALUES (?1, ?2)",
        (project.as_str(), record.to_string()),
    )
    .unwrap();
}

fn orchestration_record(db: &Connection) -> serde_json::Value {
    let json: String = db
        .query_row(
            "SELECT record_json FROM orchestration_projects",
            [],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

#[test]
fn v3_upgrade_keeps_delegation_and_revision_and_does_not_reapply_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v3(dir.path());
    let mut expected = v3_orchestration(&project);
    insert_orchestration(&db, &project, &expected);
    let fields = expected.as_object_mut().unwrap();
    fields.remove("paused");
    fields.remove("pauseReason");

    migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap();
    drop(db);
    let mut reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), ORCHESTRATION_STEP.to);
    assert_eq!(orchestration_record(&reopened), expected);
    let restored = crate::authority_storage::AuthorityRepository::open_project(&path, &project)
        .unwrap()
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .configuration;
    assert_eq!(restored.valid_authorization().unwrap().id, "human-play");
    assert_eq!(restored.revision, 11);

    migrate(&mut reopened, &project, &ORCHESTRATION_STEP).unwrap();
    assert_eq!(orchestration_record(&reopened), expected);
}

#[test]
fn v3_upgrade_without_configuration_only_changes_the_layout_version() {
    let dir = tempfile::tempdir().unwrap();
    let (_, project, mut db) = source_v3(dir.path());
    migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), ORCHESTRATION_STEP.to);
    let count: i64 = db
        .query_row("SELECT count(*) FROM orchestration_projects", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn v3_failed_update_keeps_data_and_version_and_can_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v3(dir.path());
    let original = v3_orchestration(&project);
    insert_orchestration(&db, &project, &original);
    db.execute_batch(
        "CREATE TEMP TRIGGER reject_upgrade AFTER UPDATE ON main.orchestration_projects
         BEGIN SELECT RAISE(ABORT, 'upgrade rejected'); END;",
    )
    .unwrap();
    let error = migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap_err();
    assert!(error.to_string().contains("upgrade rejected"));
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    assert_eq!(orchestration_record(&db), original);
    assert_eq!(version(&db).unwrap(), ORCHESTRATION_STEP.from);
    migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), ORCHESTRATION_STEP.to);
}

#[test]
fn v3_upgrade_rejects_unregistered_payload_before_write() {
    let dir = tempfile::tempdir().unwrap();
    let (_, project, mut db) = source_v3(dir.path());
    let mut original = v3_orchestration(&project);
    original.as_object_mut().unwrap().remove("pauseReason");
    insert_orchestration(&db, &project, &original);
    assert!(migrate(&mut db, &project, &ORCHESTRATION_STEP).is_err());
    assert_eq!(orchestration_record(&db), original);
    assert_eq!(version(&db).unwrap(), ORCHESTRATION_STEP.from);
}
