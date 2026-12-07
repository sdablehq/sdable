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
        drop(intermediate);
        let mut reopened = ProjectDatabase::open(&path, &project).unwrap();
        assert_eq!(version(&reopened).unwrap(), INITIATIVE_VIEW_SOURCE_STEP.to);
        migrate(&mut reopened, &project, &INITIATIVE_VIEW_SOURCE_STEP).unwrap();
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

    let mut db = ProjectDatabase::open(&path, &project).unwrap();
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
