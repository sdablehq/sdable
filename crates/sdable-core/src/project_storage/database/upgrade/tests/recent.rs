#![cfg(test)]
use super::*;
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
        let fixture = Connection::open(&path).unwrap();
        fixture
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
            fixture
                .execute(
                    "INSERT INTO initiative_membership(change_id,initiative_id) VALUES(?1,?2)",
                    (change, initiative),
                )
                .unwrap();
            fixture
                .execute(
                    "INSERT INTO initiative_members(initiative_id,change_id,depends_json)
                     VALUES(?1,?2,'[]')",
                    (initiative, change),
                )
                .unwrap();
        }
        fixture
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
         ALTER TABLE change_definitions DROP COLUMN draft_originals_json;
         DROP VIEW idea_sessions;
         DROP TABLE idea_batches; DROP TABLE idea_queue_state;
         DROP TABLE idea_receipts; DROP TABLE idea_fingerprints;
         DROP TABLE idea_threads; DROP TABLE idea_exclusions;
         DROP TABLE idea_links; DROP TABLE idea_members;
         DROP TABLE idea_provenance; DROP TABLE idea_topics;
         DROP TABLE idea_sources; DROP TABLE idea_points;
         DROP TABLE project_upgrade_archive;
         ALTER TABLE change_requirements RENAME TO latest_requirements;
         CREATE TABLE change_requirements (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id),
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    kind TEXT NOT NULL CHECK(kind IN ('openSpec','visualResult')),
    spec TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('added','modified','removed')),
    content TEXT NOT NULL,
    scenarios_json TEXT NOT NULL CHECK((json_valid(scenarios_json) AND json_type(scenarios_json)='array')),
    content_fingerprint TEXT NOT NULL,
    UNIQUE(change_id, ordinal)
) STRICT;
         INSERT INTO change_requirements SELECT * FROM latest_requirements;
         DROP TABLE latest_requirements;
         DROP TABLE exploration_dispatches;
         DROP TABLE exploration_workspace_files; DROP TABLE exploration_workspaces;
         DROP TABLE IF EXISTS exploration_change_origins;
         DROP TABLE IF EXISTS exploration_prior_changes;
         DROP TABLE IF EXISTS exploration_change_homes;
         DROP TABLE IF EXISTS exploration_experiment_homes;
         DROP VIEW IF EXISTS related_space_changes; DROP TABLE IF EXISTS experiment_changes; DROP TABLE IF EXISTS experiment_spaces; DROP TABLE IF EXISTS change_spaces;
         DROP TABLE exploration_steps; DROP TABLE exploration_files;
         DROP TABLE exploration_blobs; DROP TABLE exploration_holds;
         DROP TABLE exploration_editions; DROP TABLE exploration_works;
         DROP TABLE exploration_experiments;
         DROP TRIGGER exploration_before_rewrite; DROP TRIGGER exploration_before_remove;
         DROP TABLE exploration_receipts; DROP TABLE exploration_consultations;
         DROP TABLE exploration_activity; DROP TABLE exploration_notes;
         DROP TABLE exploration_prefix; DROP TABLE exploration_images;
         DROP TABLE exploration_versions; DROP TABLE exploration_sessions;
         DROP TABLE exploration_spaces; DROP TABLE exploration_profiles;
         DROP TABLE session_history_references;
        DROP TABLE session_history_images;
        DROP TABLE session_history;
        DROP TABLE session_history_gaps;
        PRAGMA user_version=7;",
    )
    .unwrap();
    let identity = crate::principle::PrincipleStore::storage_identity(&project);
    let mut snapshot = crate::configuration_storage::read_value(&db, &identity).unwrap();
    snapshot.value["nextId"] = serde_json::json!(0);
    crate::configuration_storage::write_snapshot(&db, &identity, &snapshot).unwrap();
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
    migrate(&mut reopened, &project, &PRINCIPLE_KEY_STEP).unwrap();
    migrate(&mut reopened, &project, &SESSION_HISTORY_STEP).unwrap();
    migrate(&mut reopened, &project, &EXPLORATION_STEP).unwrap();
    migrate(&mut reopened, &project, &EXPERIMENT_STEP).unwrap();
    migrate(&mut reopened, &project, &DELIVERY_STEP).unwrap();
    migrate(&mut reopened, &project, &WORKSPACE_STEP).unwrap();
    migrate(&mut reopened, &project, &BLOB_SIZE_STEP).unwrap();
    migrate(&mut reopened, &project, &WORK_LINKS_STEP).unwrap();
    migrate(&mut reopened, &project, &DRAFT_ORIGINALS_STEP).unwrap();
    migrate(&mut reopened, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut reopened, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut reopened, &project, &IDEAS_STEP).unwrap();
    migrate(&mut reopened, &project, &THREAD_STEP).unwrap();
    migrate(&mut reopened, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(reopened);
    let opened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&opened).unwrap(), IDEA_REFERENCE_STEP.to);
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
fn ownership_migration_preserves_ambiguous_links_without_guessing_a_home() {
    let temp = tempfile::tempdir().unwrap();
    let (path, project, mut db) = historical(temp.path(), &[]);
    for step in STEPS
        .iter()
        .take_while(|s| s.from < WORK_OWNERSHIP_STEP.from)
    {
        migrate(&mut db, &project, step).unwrap();
    }
    db.execute_batch("INSERT INTO exploration_profiles(id,name) VALUES('n','Nova');
        INSERT INTO exploration_spaces(id,owner,title,created,provisional) VALUES('a','n','A',1,0),('b','n','B',2,0);
        INSERT INTO exploration_experiments(id,origin_space,title,created,revision) VALUES('x','a','X',1,1),('y','b','Y',2,1);
        INSERT INTO experiment_spaces VALUES('x','a'),('x','b'),('y','b');
        INSERT INTO changes(id,title,description,stage,execution_state,revision,stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,workspace_revision)
        SELECT id,title,'','Ready','idle',1,'{\"Ready\":48}','[]','[]',id,'planned',0 FROM exploration_experiments;
        INSERT INTO change_spaces VALUES('x','a',1),('x','b',1),('y','a',0),('y','b',1);
        INSERT INTO experiment_changes VALUES('x','y');").unwrap();
    migrate(&mut db, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &THREAD_STEP).unwrap();
    migrate(&mut db, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(db);
    let db = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT group_concat(change_id||space) FROM exploration_change_homes",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "yb"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM exploration_prior_changes WHERE change_id='x'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM experiment_changes", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT group_concat(experiment||space) FROM exploration_experiment_homes",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "yb"
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM experiment_spaces", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        3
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
    migrate(&mut db, &project, &PRINCIPLE_KEY_STEP).unwrap();
    migrate(&mut db, &project, &SESSION_HISTORY_STEP).unwrap();
    migrate(&mut db, &project, &EXPLORATION_STEP).unwrap();
    migrate(&mut db, &project, &EXPERIMENT_STEP).unwrap();
    migrate(&mut db, &project, &DELIVERY_STEP).unwrap();
    migrate(&mut db, &project, &WORKSPACE_STEP).unwrap();
    migrate(&mut db, &project, &BLOB_SIZE_STEP).unwrap();
    migrate(&mut db, &project, &WORK_LINKS_STEP).unwrap();
    migrate(&mut db, &project, &DRAFT_ORIGINALS_STEP).unwrap();
    migrate(&mut db, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &THREAD_STEP).unwrap();
    migrate(&mut db, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(db);

    let reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), IDEA_REFERENCE_STEP.to);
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
        .query_row(
            "SELECT initiative_id FROM initiative_membership",
            [],
            |row| row.get(0),
        )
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
    migrate(&mut db, &project, &PRINCIPLE_KEY_STEP).unwrap();
    migrate(&mut db, &project, &SESSION_HISTORY_STEP).unwrap();
    migrate(&mut db, &project, &EXPLORATION_STEP).unwrap();
    migrate(&mut db, &project, &EXPERIMENT_STEP).unwrap();
    migrate(&mut db, &project, &DELIVERY_STEP).unwrap();
    migrate(&mut db, &project, &WORKSPACE_STEP).unwrap();
    migrate(&mut db, &project, &BLOB_SIZE_STEP).unwrap();
    migrate(&mut db, &project, &WORK_LINKS_STEP).unwrap();
    migrate(&mut db, &project, &DRAFT_ORIGINALS_STEP).unwrap();
    migrate(&mut db, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &THREAD_STEP).unwrap();
    migrate(&mut db, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(db);
    let reopened = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(version(&reopened).unwrap(), IDEA_REFERENCE_STEP.to);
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

#[test]
fn session_history_upgrade_marks_existing_sessions_without_inventing_messages() {
    let temp = tempfile::tempdir().unwrap();
    let (path, project, mut db) = historical(temp.path(), &[]);
    for step in STEPS
        .iter()
        .take_while(|step| step.from < SESSION_HISTORY_STEP.from)
    {
        migrate(&mut db, &project, step).unwrap();
    }
    db.execute_batch("INSERT INTO sessions(id,session_space,adapter,status,revision,provider_session_id,provider_workspace)
       VALUES('bound','changes','codex','disconnected',0,'provider','workspace'),
       ('fresh','changes','codex','disconnected',0,NULL,NULL),
       ('anchor','changes','codex','disconnected',0,NULL,NULL);
       INSERT INTO session_anchors(event_id,session_id,sequence,kind,interrupted,active)
       VALUES('prior','anchor',0,'userMessage',0,1);").unwrap();
    migrate(&mut db, &project, &SESSION_HISTORY_STEP).unwrap();
    migrate(&mut db, &project, &SESSION_HISTORY_STEP).unwrap();
    migrate(&mut db, &project, &EXPLORATION_STEP).unwrap();
    migrate(&mut db, &project, &EXPERIMENT_STEP).unwrap();
    migrate(&mut db, &project, &DELIVERY_STEP).unwrap();
    migrate(&mut db, &project, &WORKSPACE_STEP).unwrap();
    migrate(&mut db, &project, &BLOB_SIZE_STEP).unwrap();
    migrate(&mut db, &project, &WORK_LINKS_STEP).unwrap();
    migrate(&mut db, &project, &DRAFT_ORIGINALS_STEP).unwrap();
    migrate(&mut db, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &THREAD_STEP).unwrap();
    migrate(&mut db, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(db);
    let db = ProjectDatabase::open(&path, &project).unwrap();
    let gaps = db
        .prepare("SELECT session_id FROM session_history_gaps ORDER BY session_id")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(gaps, ["anchor", "bound"]);
    assert_eq!(
        db.query_row("SELECT count(*) FROM session_history", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT event_id FROM session_anchors", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "prior"
    );
}

#[test]
fn workspace_upgrade_seeds_only_open_experiments_without_rewriting_snapshots() {
    let temp = tempfile::tempdir().unwrap();
    let (path, project, mut db) = historical(temp.path(), &[]);
    for step in STEPS
        .iter()
        .take_while(|step| step.from < WORKSPACE_STEP.from)
    {
        migrate(&mut db, &project, step).unwrap();
    }
    db.execute_batch("INSERT INTO exploration_profiles(id,name) VALUES('n','Nova');
        INSERT INTO exploration_spaces(id,owner,title,created,provisional) VALUES('s','n','Space',1,0);
        INSERT INTO exploration_experiments(id,space,title,created,revision,finished) VALUES('x','s','Experiment',1,5,NULL),('y','s','Finished',2,3,8);
        INSERT INTO exploration_works VALUES('w','x','web'),('z','y','web');
        INSERT INTO exploration_editions(id,artifact,number,title,entry,created,manifest,finalized)
        VALUES ('v1','w',1,'First','index.html',2,'one',1),('v2','w',2,'Second','index.html',3,'two',0),('v3','z',1,'End','index.html',7,'three',1);
        INSERT INTO exploration_holds VALUES('v1','definition:old');
        INSERT INTO exploration_blobs VALUES('same',x'11'),('source',x'12');
        INSERT INTO exploration_files VALUES('v1',0,0,'index.html','utf8','same'),('v2',0,0,'index.html','utf8','same'),('v2',1,0,'main.ts','utf8','source');").unwrap();
    migrate(&mut db, &project, &WORKSPACE_STEP).unwrap();
    migrate(&mut db, &project, &BLOB_SIZE_STEP).unwrap();
    migrate(&mut db, &project, &WORK_LINKS_STEP).unwrap();
    migrate(&mut db, &project, &DRAFT_ORIGINALS_STEP).unwrap();
    migrate(&mut db, &project, &WORK_OWNERSHIP_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &THREAD_STEP).unwrap();
    migrate(&mut db, &project, &IDEA_REFERENCE_STEP).unwrap();
    drop(db);
    let db = ProjectDatabase::open(&path, &project).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM exploration_blobs WHERE original_bytes IS NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    assert_eq!(
        db.query_row(
            "SELECT group_concat(experiment||':'||manifest) FROM exploration_workspaces",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "x:two"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM exploration_experiments x
        JOIN experiment_spaces l ON x.id=l.experiment WHERE x.origin_space='s' AND l.space='s'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    for table in [
        "exploration_workspace_files",
        "exploration_files",
        "exploration_blobs",
    ] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
    assert_eq!(
        db.query_row(
            "SELECT version FROM exploration_holds WHERE owner='definition:old'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "v1"
    );
}
