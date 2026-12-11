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
        migrate(&mut intermediate, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap();
        migrate(&mut intermediate, &project, &PLAN_RAW_REQUEST_STEP).unwrap();
        migrate(&mut intermediate, &project, &CREATION_KEY_STEP).unwrap();
        migrate(&mut intermediate, &project, &PROJECT_QUEUE_STEP).unwrap();
        migrate(&mut intermediate, &project, &TERMINAL_CAPTURE_STEP).unwrap();
        migrate(&mut intermediate, &project, &INITIATIVE_STATUS_STEP).unwrap();
        drop(intermediate);
        let reopened = ProjectDatabase::open(&path, &project).unwrap();
        assert_eq!(version(&reopened).unwrap(), INITIATIVE_STATUS_STEP.to);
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
    let mut at_v4 = Connection::open(&path).unwrap();
    assert_eq!(version(&at_v4).unwrap(), ORCHESTRATION_STEP.to);
    migrate(&mut at_v4, &project, &ORCHESTRATION_STEP).unwrap();
    assert_eq!(orchestration_record(&at_v4), expected);
    migrate(&mut at_v4, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap();
    migrate(&mut at_v4, &project, &PLAN_RAW_REQUEST_STEP).unwrap();
    migrate(&mut at_v4, &project, &CREATION_KEY_STEP).unwrap();
    migrate(&mut at_v4, &project, &PROJECT_QUEUE_STEP).unwrap();
    migrate(&mut at_v4, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    migrate(&mut at_v4, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(at_v4);
    let mut reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), INITIATIVE_STATUS_STEP.to);
    assert_eq!(orchestration_record(&reopened), expected);
    let restored = crate::authority_storage::AuthorityRepository::open_project(&path, &project)
        .unwrap()
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .configuration;
    assert_eq!(restored.valid_authorization().unwrap().id, "human-play");
    assert_eq!(restored.revision, 11);

    migrate(&mut reopened, &project, &INITIATIVE_STATUS_STEP).unwrap();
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

#[test]
fn v4_plan_scope_upgrade_preserves_admitted_identity_and_pending_material_after_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v3(dir.path());
    migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap();
    db.execute_batch(
        "INSERT INTO definition_plan_projects VALUES ('plan-a',1,0,0,NULL),('plan-b',2,0,0,NULL);
         INSERT INTO definition_plan_project_versions VALUES
           ('version-a','plan-a',1,'{}','fingerprint-a','base','HEAD',1,'create',NULL),
           ('version-b','plan-b',1,'{}','fingerprint-b','base','HEAD',1,'create',NULL);
         INSERT INTO definition_plan_project_receipts VALUES
           ('a','digest-a','base','version-a'),('b','digest-b','base','version-b'),('pending','pending-digest','pending-base',NULL);
         INSERT INTO initiative_plan_drafts VALUES ('draft',1,0,'create',NULL,'main','base');
         INSERT INTO initiative_plan_versions VALUES ('draft-version','draft',1,'Title','Goal','draft-digest');
         INSERT INTO initiative_plan_members VALUES
           ('draft-version','plan-b','plan','plan-b','version-b',NULL,NULL,NULL,NULL,NULL,NULL,'[\"plan-a\"]');
         INSERT INTO initiative_plan_member_bases VALUES ('draft-version','plan-b','{\"directPredecessors\":[\"plan-a\"]}');
         CREATE TEMP TRIGGER reject_scope_update AFTER UPDATE ON main.definition_plan_project_receipts
         BEGIN SELECT RAISE(ABORT, 'scope update rejected'); END;",
    ).unwrap();
    let error = migrate(&mut db, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap_err();
    assert!(error.to_string().contains("scope update rejected"));
    assert_eq!(version(&db).unwrap(), PLAN_REQUEST_SCOPE_STEP.from);
    plan_request_scope::inspect_v4(&db, &project).unwrap();
    drop(db);

    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap();
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    inspect_plan_scope_layout(&db, &project).unwrap();
    let verify = |db: &Connection| {
        let rows = db
            .prepare(
                "SELECT payload_digest,material_commit,version_id,initiative_request
                               FROM definition_plan_project_receipts ORDER BY request_id",
            )
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                (
                    "digest-a".into(),
                    "base".into(),
                    Some("version-a".into()),
                    Some("null".into())
                ),
                (
                    "digest-b".into(),
                    "base".into(),
                    Some("version-b".into()),
                    Some("[\"draft\",[\"plan-a\"]]".into())
                ),
                ("pending-digest".into(), "pending-base".into(), None, None),
            ]
        );
        assert_eq!(version(db).unwrap(), PLAN_REQUEST_SCOPE_STEP.to);
    };
    verify(&db);
    migrate(&mut db, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap();
    verify(&db);
}

#[test]
fn v5_upgrade_preserves_legacy_receipts_and_rolls_back_the_column_on_failure() {
    use crate::session::{
        DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanReplayInput,
    };
    use sha2::{Digest, Sha256};

    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v3(dir.path());
    migrate(&mut db, &project, &ORCHESTRATION_STEP).unwrap();
    migrate(&mut db, &project, &PLAN_REQUEST_SCOPE_STEP).unwrap();
    let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
        "version":1,"locale":"en-US","title":"Legacy Plan","description":"Original review",
        "documents":{"proposal":"Proposal","design":"Design","tasks":"Tasks","specs":[]}
    }))
    .unwrap();
    let review_json = serde_json::to_string(&review).unwrap();
    let fingerprint = format!(
        "definition-review:{:x}",
        Sha256::digest(review_json.as_bytes())
    );
    let digest = format!(
        "{:x}",
        Sha256::digest(format!("[null,{review_json}]").as_bytes())
    );
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
         INSERT INTO definition_plan_projects VALUES ('plan',1,0,0,NULL);",
    )
    .unwrap();
    db.execute(
        "INSERT INTO definition_plan_project_versions VALUES ('version','plan',1,?1,?2,'base','HEAD',1,'create',NULL)",
        (&review_json, &fingerprint),
    ).unwrap();
    db.execute(
        "INSERT INTO definition_plan_project_receipts VALUES
          ('accepted',?1,'base','version','null'),
          ('pending',?1,'base',NULL,'null'),
          ('invalid',?1,'base','missing','null')",
        [&digest],
    )
    .unwrap();
    let error = migrate(&mut db, &project, &PLAN_RAW_REQUEST_STEP).unwrap_err();
    assert!(error.to_string().contains("invalid foreign key"));
    assert_eq!(version(&db).unwrap(), PLAN_REQUEST_SCOPE_STEP.to);
    inspect_plan_scope_layout(&db, &project).unwrap();
    drop(db);

    let mut db = Connection::open(&path).unwrap();
    db.execute(
        "DELETE FROM definition_plan_project_receipts WHERE request_id='invalid'",
        [],
    )
    .unwrap();
    migrate(&mut db, &project, &PLAN_RAW_REQUEST_STEP).unwrap();
    migrate(&mut db, &project, &CREATION_KEY_STEP).unwrap();
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    let read_receipts = |db: &Connection| {
        db.prepare("SELECT request_id,payload_digest,material_commit,version_id,initiative_request,raw_payload_digest
                    FROM definition_plan_project_receipts ORDER BY request_id").unwrap()
            .query_map([], |row| Ok((
                row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get::<_,String>(2)?,
                row.get::<_,Option<String>>(3)?,row.get::<_,Option<String>>(4)?,row.get::<_,Option<String>>(5)?,
            ))).unwrap()
            .collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    let original = read_receipts(&db);
    assert_eq!(
        original,
        vec![
            (
                "accepted".into(),
                digest.clone(),
                "base".into(),
                Some("version".into()),
                Some("null".into()),
                None
            ),
            (
                "pending".into(),
                digest,
                "base".into(),
                None,
                Some("null".into()),
                None
            ),
        ]
    );
    assert_eq!(version(&db).unwrap(), PROJECT_QUEUE_STEP.to);
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    assert_eq!(read_receipts(&db), original);
    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    let repo = DefinitionPlanRepository::open(&path, &project).unwrap();
    let previous = repo
        .replay_project_tool_submission(
            "accepted",
            &"a".repeat(64),
            |_| panic!("historical receipts use the identity recorded before migration"),
            || {
                Ok(ProjectPlanReplayInput {
                    target: None,
                    review: review.clone(),
                    initiative: None,
                })
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(previous.version.review, review);
    assert_eq!(previous.version.fingerprint, fingerprint);
    assert_eq!(
        repo.project_submission_basis("pending", None, &review, None, Some(&"a".repeat(64)))
            .unwrap()
            .as_deref(),
        Some("base")
    );
}

fn source_v6(directory: &Path) -> (std::path::PathBuf, ProjectId, Connection) {
    let (path, project, mut db) = historical(directory, &[]);
    for step in [
        INITIATIVE_STEP,
        INITIATIVE_VIEW_SOURCE_STEP,
        ORCHESTRATION_STEP,
        PLAN_REQUEST_SCOPE_STEP,
        PLAN_RAW_REQUEST_STEP,
    ] {
        migrate(&mut db, &project, &step).unwrap();
    }
    (path, project, db)
}

fn insert_legacy_change(db: &Connection, id: &str, workspace: &str, creation_key: Option<&str>) {
    db.execute(
        "INSERT INTO changes(id,creation_key,title,description,stage,execution_state,revision,
            stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,
            workspace_revision)
         VALUES (?1,?2,'Legacy','Preserved','Draft','idle',3,'{\"Draft\":1}','[]','[]',?3,'planned',4)",
        (id, creation_key, workspace),
    )
    .unwrap();
}

fn change_rows(db: &Connection) -> Vec<(String, String, String, String, String, String, i64)> {
    db.prepare(
        "SELECT id,title,description,stage,execution_state,workspace_id,workspace_revision
         FROM changes ORDER BY id",
    )
    .unwrap()
    .query_map([], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
        ))
    })
    .unwrap()
    .collect::<rusqlite::Result<Vec<_>>>()
    .unwrap()
}

#[test]
fn creation_key_upgrade_preserves_receipts_objects_workspaces_and_relations() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v6(dir.path());
    insert_legacy_change(
        &db,
        "change:111111111111",
        "workspace-111111111111",
        Some("legacy-key-1"),
    );
    insert_legacy_change(&db, "change:222222222222", "workspace-222222222222", None);
    db.execute(
        "INSERT INTO change_definitions VALUES ('change:111111111111','fingerprint',NULL,'[]')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO change_definitions VALUES ('change:222222222222',NULL,NULL,'[]')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO change_requirements VALUES
          ('req:1','change:111111111111',0,'openSpec','change-lifecycle/commands',
           'added','Preserved','[]','fingerprint:1')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO change_context_links VALUES ('change:222222222222','change:111111111111',0)",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO authority_command_receipts VALUES
          ('authority','legacy-command','payload-basis','Change','{\"Change\":{\"id\":\"change:111111111111\"}}')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO attempts VALUES ('attempt:1','change:111111111111','main','Bound')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE changes SET current_attempt_id='attempt:1' WHERE id='change:111111111111'",
        [],
    )
    .unwrap();
    let before = change_rows(&db);
    let before_layout = layout(&db).unwrap();
    assert!(
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('changes') WHERE name='creation_key')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    );

    migrate(&mut db, &project, &CREATION_KEY_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), CREATION_KEY_STEP.to);
    assert!(
        !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('changes') WHERE name='creation_key')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    );
    assert_eq!(change_rows(&db), before);
    assert_eq!(
        db.query_row(
            "SELECT current_attempt_id FROM changes WHERE id='change:111111111111'",
            [],
            |row| row.get::<_, Option<String>>(0),
        )
        .unwrap()
        .as_deref(),
        Some("attempt:1")
    );
    assert_eq!(
        db.query_row(
            "SELECT change_id FROM attempts WHERE id='attempt:1'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap(),
        "change:111111111111"
    );
    assert_ne!(layout(&db).unwrap(), before_layout);
    migrate(&mut db, &project, &CREATION_KEY_STEP).unwrap();
    assert_eq!(change_rows(&db), before);
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(db);

    let repo =
        crate::authority_storage::AuthorityRepository::open_project(&path, &project).unwrap();
    for (id, workspace) in [
        ("change:111111111111", "workspace-111111111111"),
        ("change:222222222222", "workspace-222222222222"),
    ] {
        let change = repo
            .change(&project, &crate::authority::ChangeId::from(id.to_string()))
            .unwrap();
        assert_eq!(change.title, "Legacy");
        assert_eq!(change.description, "Preserved");
        assert_eq!(change.workspace.id.as_ref().unwrap().as_str(), workspace);
    }
    let reloaded = repo
        .change(
            &project,
            &crate::authority::ChangeId::from("change:111111111111".to_string()),
        )
        .unwrap();
    assert_eq!(
        reloaded.attempt_id.as_ref().map(|attempt| attempt.as_str()),
        Some("attempt:1")
    );
    assert_eq!(reloaded.requirements.len(), 1);
    assert_eq!(reloaded.requirements[0].content, "Preserved");
    assert_eq!(
        reloaded.context_change_ids,
        Vec::<crate::authority::ChangeId>::new()
    );
    let context = repo
        .change(
            &project,
            &crate::authority::ChangeId::from("change:222222222222".to_string()),
        )
        .unwrap();
    assert_eq!(
        context.context_change_ids,
        vec![crate::authority::ChangeId::from(
            "change:111111111111".to_string()
        )]
    );
    let receipt: String = repo
        .db
        .query_row(
            "SELECT outcome_json FROM authority_command_receipts WHERE command_id='legacy-command'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(receipt.contains("change:111111111111"));
}

#[test]
fn creation_key_upgrade_rolls_back_on_invalid_source_and_retries() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = source_v6(dir.path());
    insert_legacy_change(
        &db,
        "change:111111111111",
        "workspace-111111111111",
        Some("legacy-key"),
    );
    db.execute_batch("PRAGMA ignore_check_constraints=ON;")
        .unwrap();
    insert_legacy_change(&db, "change:222222222222", "workspace-222222222222", None);
    db.execute(
        "UPDATE changes SET stage='Invalid' WHERE id='change:222222222222'",
        [],
    )
    .unwrap();
    db.execute_batch("PRAGMA ignore_check_constraints=OFF;")
        .unwrap();
    let before_layout = layout(&db).unwrap();
    let before_rows = change_rows(&db);

    assert!(migrate(&mut db, &project, &CREATION_KEY_STEP).is_err());
    assert_eq!(version(&db).unwrap(), CREATION_KEY_STEP.from);
    assert_eq!(layout(&db).unwrap(), before_layout);
    assert_eq!(change_rows(&db), before_rows);
    assert!(
        db.pragma_query_value(None, "foreign_keys", |row| row.get::<_, bool>(0))
            .unwrap()
    );
    db.execute("DELETE FROM changes WHERE id='change:222222222222'", [])
        .unwrap();

    migrate(&mut db, &project, &CREATION_KEY_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), CREATION_KEY_STEP.to);
    assert_eq!(change_rows(&db).len(), 1);
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(db);
    ProjectDatabase::open(&path, &project).unwrap();
}

#[test]
fn creation_key_upgrade_rejects_altered_v6_layout_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, project, mut db) = source_v6(dir.path());
    db.execute_batch("ALTER TABLE changes ADD COLUMN unrelated TEXT")
        .unwrap();
    let before = layout(&db).unwrap();
    assert!(inspect(&db, &project, CREATION_KEY_STEP.from).is_err());
    assert!(migrate(&mut db, &project, &CREATION_KEY_STEP).is_err());
    assert_eq!(version(&db).unwrap(), CREATION_KEY_STEP.from);
    assert_eq!(layout(&db).unwrap(), before);
}

use crate::authority::ChangeId;

fn project_queue_source(
    name: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    ProjectId,
    ChangeId,
    ChangeId,
) {
    use crate::authority::{CommandId, CreateChangeInput};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from(name.to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let (independent, ready, done, pending) = {
        let mut repo =
            crate::authority_storage::AuthorityRepository::open_project(&path, &project).unwrap();
        let create = |repo: &mut crate::authority_storage::AuthorityRepository, command: &str| {
            repo.create_change(
                &project,
                CommandId::from(command.to_owned()),
                CreateChangeInput {
                    title: command.into(),
                    description: "saved content".into(),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let independent = create(&mut repo, "independent");
        let ready = create(&mut repo, "ready-member");
        let done = create(&mut repo, "running-member");
        let pending = create(&mut repo, "pending-member");
        repo.db
            .execute(
                "INSERT INTO initiatives
                   (initiative_id,creation_sequence,title,description,status,source_json)
                 VALUES('initiative:ready',1,'Ready','','Active','{}'),
                       ('initiative:not-ready',2,'Not ready','','Active','{}')",
                [],
            )
            .unwrap();
        for (change, initiative) in [
            (ready.id.as_str(), "initiative:ready"),
            (done.id.as_str(), "initiative:ready"),
            (pending.id.as_str(), "initiative:not-ready"),
        ] {
            repo.db
                .execute(
                    "INSERT INTO initiative_membership(change_id,initiative_id) VALUES(?1,?2)",
                    (change, initiative),
                )
                .unwrap();
            repo.db
                .execute(
                    "INSERT INTO initiative_members(initiative_id,change_id,depends_json)
                     VALUES(?1,?2,'[]')",
                    (initiative, change),
                )
                .unwrap();
        }
        repo.db
            .execute(
                "UPDATE changes SET stage='Running' WHERE id=?1",
                [done.id.as_str()],
            )
            .unwrap();
        repo.set_change_prepared(&project, &independent.id, 0, true, "mark-independent")
            .unwrap();
        repo.set_change_prepared(&project, &ready.id, 0, true, "mark-ready")
            .unwrap();
        (independent.id, ready.id, done.id, pending.id)
    };
    drop((done, pending));
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
         CREATE TABLE initiatives_v7 (
             initiative_id TEXT PRIMARY KEY NOT NULL,
             creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
             title TEXT NOT NULL,
             description TEXT NOT NULL,
             abandoned INTEGER NOT NULL CHECK(abandoned IN (0,1)),
             source_json TEXT NOT NULL CHECK(json_valid(source_json) AND json_type(source_json)='object')
         );
         INSERT INTO initiatives_v7
             (initiative_id,creation_sequence,title,description,abandoned,source_json)
         SELECT initiative_id,creation_sequence,title,description,
                CASE WHEN status='Abandoned' THEN 1 ELSE 0 END,source_json
         FROM initiatives;
         DROP TABLE initiatives;
         ALTER TABLE initiatives_v7 RENAME TO initiatives;
         DROP TABLE orchestration_queue_entries;
         DROP TABLE terminal_capture_registrations;
         PRAGMA user_version=7;",
    )
    .unwrap();
    drop(db);
    (directory, path, project, independent, ready)
}

fn project_queue_rows(db: &Connection, project: &ProjectId) -> Vec<(String, String, i64)> {
    db.prepare(
        "SELECT object_kind,object_id,position FROM orchestration_queue_entries
         WHERE project_id=?1 ORDER BY position",
    )
    .unwrap()
    .query_map([project.as_str()], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })
    .unwrap()
    .collect::<rusqlite::Result<Vec<_>>>()
    .unwrap()
}

#[test]
fn project_queue_step_seeds_the_original_order_and_reopens_without_reapplying() {
    let (_directory, path, project, independent, ready) = project_queue_source("queue-upgrade");
    let mut db = Connection::open(&path).unwrap();
    assert_eq!(version(&db).unwrap(), 7);
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), 8);
    assert_eq!(
        project_queue_rows(&db, &project),
        vec![
            ("change".into(), independent.as_str().into(), 1),
            ("initiative".into(), "initiative:ready".into(), 2),
        ],
        "independent Drafts precede the first ready Initiative position and unready Initiatives are omitted"
    );
    assert!(
        project_queue_rows(&db, &project)
            .iter()
            .all(|(_, id, _)| id != "initiative:not-ready"),
        "an Initiative with an unmarked Draft is not ready"
    );
    drop(db);

    let mut reopened = Connection::open(&path).unwrap();
    assert_eq!(version(&reopened).unwrap(), 8);
    assert_eq!(
        project_queue_rows(&reopened, &project),
        vec![
            ("change".into(), independent.as_str().into(), 1),
            ("initiative".into(), "initiative:ready".into(), 2),
        ]
    );
    migrate(&mut reopened, &project, &PROJECT_QUEUE_STEP).unwrap();
    assert_eq!(project_queue_rows(&reopened, &project).len(), 2);
    migrate(&mut reopened, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    migrate(&mut reopened, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(reopened);
    let opened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&opened).unwrap(), INITIATIVE_STATUS_STEP.to);
    assert_eq!(project_queue_rows(&opened, &project).len(), 2);
    let _ = ready;
}

#[test]
fn project_queue_step_rolls_back_the_table_and_entries_on_failure() {
    let (_directory, path, project, independent, _) = project_queue_source("queue-rollback");
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TEMP TABLE orchestration_queue_entries(x INTEGER);
         CREATE TEMP TRIGGER fail_queue BEFORE INSERT ON orchestration_queue_entries
         BEGIN SELECT RAISE(ABORT,'injected queue write failure'); END;",
    )
    .unwrap();
    assert!(migrate(&mut db, &project, &PROJECT_QUEUE_STEP).is_err());
    assert_eq!(version(&db).unwrap(), 7);
    let table_exists: bool = db
        .query_row(
            "SELECT EXISTS(
               SELECT 1 FROM sqlite_schema
               WHERE type='table' AND name='orchestration_queue_entries'
             )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        !table_exists,
        "the queue DDL must roll back with the entries"
    );
    drop(db);

    let mut retried = Connection::open(&path).unwrap();
    migrate(&mut retried, &project, &PROJECT_QUEUE_STEP).unwrap();
    assert_eq!(
        project_queue_rows(&retried, &project),
        vec![
            ("change".into(), independent.as_str().into(), 1),
            ("initiative".into(), "initiative:ready".into(), 2),
        ]
    );
}

#[test]
fn terminal_capture_step_registers_logs_without_changing_business_data() {
    let (_directory, path, project, independent, ready) =
        project_queue_source("terminal-capture-upgrade");
    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    let before_rows = project_queue_rows(&db, &project);
    let before_changes = change_rows(&db);

    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), 9);
    assert_eq!(project_queue_rows(&db, &project), before_rows);
    assert_eq!(change_rows(&db), before_changes);
    assert_eq!(
        crate::project_storage::terminal_capture::reserve(
            &db,
            &crate::authority::AttemptId::from("attempt-a".to_owned()),
            "request-key",
            "workspace-a",
            "capture-a",
        )
        .unwrap()
        .capture_id,
        "capture-a"
    );
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(db);

    let reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), 10);
    assert_eq!(project_queue_rows(&reopened, &project), before_rows);
    assert_eq!(change_rows(&reopened), before_changes);
    assert_eq!(
        crate::project_storage::terminal_capture::find_by_request(
            &reopened,
            &crate::authority::AttemptId::from("attempt-a".to_owned()),
            "request-key",
        )
        .unwrap()
        .unwrap()
        .workspace_id,
        "workspace-a"
    );
    let _ = (independent, ready);
}

#[test]
fn terminal_capture_step_rolls_back_on_ddl_failure_and_retries() {
    let (_directory, path, project, _, _) = project_queue_source("terminal-capture-rollback");
    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    db.execute_batch("CREATE TEMP TABLE terminal_capture_registrations(x INTEGER);")
        .unwrap();
    assert!(migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).is_err());
    assert_eq!(version(&db).unwrap(), 8);
    let table_exists: bool = db
        .query_row(
            "SELECT EXISTS(
               SELECT 1 FROM sqlite_schema
               WHERE type='table' AND name='terminal_capture_registrations'
             )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!table_exists, "a failed step must not publish its table");
    db.execute_batch("DROP TABLE terminal_capture_registrations;")
        .unwrap();
    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), 9);
}

#[test]
fn initiative_status_step_backfills_terminal_states_and_clears_active_references() {
    let (_directory, path, project, _, _) = project_queue_source("initiative-status");
    let mut db = Connection::open(&path).unwrap();
    migrate(&mut db, &project, &PROJECT_QUEUE_STEP).unwrap();
    migrate(&mut db, &project, &TERMINAL_CAPTURE_STEP).unwrap();
    db.execute(
        "UPDATE changes SET stage='Done'
         WHERE id IN (SELECT change_id FROM initiative_members WHERE initiative_id='initiative:ready')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO initiatives
           (initiative_id,creation_sequence,title,description,abandoned,source_json)
         VALUES('initiative:empty',3,'Empty','',0,
                '{\"initiativePlanId\":\"plan\",\"versionId\":\"version\",\"fingerprint\":\"fingerprint\"}'),
               ('initiative:abandoned',4,'Abandoned','',1,
                '{\"initiativePlanId\":\"plan\",\"versionId\":\"version\",\"fingerprint\":\"fingerprint\"}')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
         VALUES(?1,'initiative','initiative:abandoned',0,'removed')",
        [project.as_str()],
    )
    .unwrap();
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    assert_eq!(version(&db).unwrap(), 10);
    let status = |id: &str| {
        db.query_row(
            "SELECT status FROM initiatives WHERE initiative_id=?1",
            [id],
            |row| row.get::<_, String>(0),
        )
        .unwrap()
    };
    assert_eq!(status("initiative:ready"), "Done");
    assert_eq!(status("initiative:not-ready"), "Active");
    assert_eq!(status("initiative:empty"), "Active");
    assert_eq!(status("initiative:abandoned"), "Abandoned");
    let remaining_membership: Option<String> = db
        .query_row("SELECT initiative_id FROM initiative_membership", [], |row| {
            row.get(0)
        })
        .ok();
    assert_eq!(
        remaining_membership.as_deref(),
        Some("initiative:not-ready")
    );
    let graph = |id: &str| {
        db.query_row(
            "SELECT count(*) FROM initiative_members WHERE initiative_id=?1",
            [id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(graph("initiative:ready"), 2);
    assert_eq!(graph("initiative:not-ready"), 1);
    let queued: i64 = db
        .query_row(
            "SELECT count(*) FROM orchestration_queue_entries WHERE object_kind='initiative'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(queued, 0);
    migrate(&mut db, &project, &INITIATIVE_STATUS_STEP).unwrap();
    drop(db);
    let reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), 10);
    assert_eq!(
        reopened
            .query_row(
                "SELECT status FROM initiatives WHERE initiative_id='initiative:ready'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
        "Done"
    );
}
