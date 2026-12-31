#![cfg(test)]
use super::*;

#[test]
#[ignore = "requires an isolated, consistent copy of a Project database"]
fn original_project_copy_reopens_through_host_preserving_every_source_table() {
    let source = std::path::PathBuf::from(std::env::var_os("SDABLE_PROJECT_UPGRADE_COPY").unwrap());
    verify_copy(&source);
}

#[test]
fn published_project_reopens_with_its_draft_definition_and_receipts() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("published.sqlite3");
    let db = Connection::open(&source).unwrap();
    db.execute_batch(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1.sql"
    )))
    .unwrap();
    db.execute_batch(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1_seed.sql"
    )))
    .unwrap();
    db.execute_batch(
        "INSERT INTO changes(id,creation_key,title,description,stage,execution_state,revision,
             stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,workspace_revision)
         VALUES ('draft','legacy','Draft title','Retain this description','Draft','idle',3,
             '{\"Draft\":1}','[]','[]','workspace','planned',4);
         INSERT INTO change_definitions VALUES ('draft','definition',NULL,'[]');
         INSERT INTO definition_plan_project_receipts VALUES ('request','digest','material',NULL);
         INSERT INTO session_command_receipts VALUES ('command','original-digest','{\"Sessions\":[]}');",
    ).unwrap();
    let project = sdable_core::ProjectId::from("layout-probe".to_owned());
    let identity = sdable_core::principle::PrincipleStore::storage_identity(&project);
    let mut old = sdable_core::configuration_storage::read_value(&db, &identity).unwrap();
    old.value = serde_json::json!({"nextId": 2, "principles": [{
        "key": "principle:1", "title": "Keep this", "content": "Original content",
        "revision": 1, "application": "optional",
        "scope": {"kind": "project", "projectId": project.as_str()}
    }]});
    sdable_core::configuration_storage::write_snapshot(&db, &identity, &old).unwrap();
    drop(db);
    verify_copy(&source);
}

#[test]
fn definition_comparison_rejects_unexpected_values_and_missing_rows() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "ATTACH ':memory:' AS previous;
         CREATE TABLE previous.change_definitions AS
            SELECT 'change' AS change_id, 'original' AS fingerprint, NULL AS documents_json, '[]' AS spec_impacts_json;
         CREATE TABLE main.change_definitions AS
            SELECT *, NULL AS draft_originals_json FROM previous.change_definitions;",
    ).unwrap();
    let (before, after) = projections(
        &db,
        "change_definitions",
        upgrade::DRAFT_ORIGINALS_STEP.from,
    );
    assert!(same_rows(&db, &before, &after).unwrap());
    for mutation in [
        "UPDATE main.change_definitions SET fingerprint='changed'",
        "UPDATE main.change_definitions SET draft_originals_json='[]'",
        "DELETE FROM main.change_definitions",
        "INSERT INTO main.change_definitions SELECT * FROM main.change_definitions",
    ] {
        db.execute_batch("SAVEPOINT changed").unwrap();
        db.execute(mutation, []).unwrap();
        assert!(!same_rows(&db, &before, &after).unwrap(), "{mutation}");
        db.execute_batch("ROLLBACK TO changed; RELEASE changed")
            .unwrap();
    }
}

fn verify_copy(source: &std::path::Path) {
    let original = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let root = tempfile::tempdir().unwrap();
    let source_version = upgrade::version(&original).unwrap();
    let (project, paths) = open_source_copy(root.path(), &original);
    let db = sdable_core::project_storage::ProjectDatabase::open_read(&paths.database, &project.id)
        .unwrap();
    assert_eq!(
        upgrade::version(&db).unwrap() as i64,
        sdable_core::project_storage::PROJECT_LAYOUT_VERSION
    );
    db.execute("ATTACH DATABASE ?1 AS previous", [source.to_str().unwrap()])
        .unwrap();
    let tables = db.prepare("SELECT name FROM previous.sqlite_schema WHERE type='table' AND name NOT GLOB 'sqlite_*'").unwrap()
        .query_map([], |r| r.get::<_,String>(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
    for table in tables {
        let (before, after) = projections(&original, &table, source_version);
        assert!(
            same_rows(&db, &before, &after).unwrap_or_else(|error| {
                panic!("Unable to compare {table} from layout {source_version}: {error}")
            }),
            "{table} changed unexpectedly from layout {source_version}"
        );
    }
    if source_version < upgrade::PRINCIPLE_KEY_STEP.to {
        verify_principles(&original, &db, &project.id);
    }
    let repo = sdable_core::authority_storage::AuthorityRepository::open_project(
        &paths.database,
        &project.id,
    )
    .unwrap();
    let mut receipts=db.prepare("SELECT record_id FROM project_upgrade_archive WHERE source='command'
        AND json_extract(payload_json,'$.Change.revision')=0 AND json_type(payload_json,'$.Change.delivery')='object'").unwrap();
    for row in receipts.query_map([], |r| r.get::<_, String>(0)).unwrap() {
        let command = sdable_core::authority::CommandId::from(row.unwrap());
        let created = repo
            .creation_command_receipt(&project.id, &command)
            .unwrap()
            .unwrap();
        assert_eq!(&created.project_id, &project.id);
    }
    drop(receipts);
    drop(repo);
    drop(db);
    open(&project).unwrap();
    sdable_core::session::SessionStore::load_project(&paths.database, &project.id).unwrap();
    sdable_core::authority_storage::AuthorityRepository::open_project(&paths.database, &project.id)
        .unwrap();
}

fn same_rows(db: &Connection, before: &str, after: &str) -> rusqlite::Result<bool> {
    let sql = format!(
        "WITH old_rows AS ({before}), new_rows AS ({after})
         SELECT (SELECT count(*) FROM old_rows) = (SELECT count(*) FROM new_rows)
           AND NOT EXISTS(SELECT * FROM old_rows EXCEPT SELECT * FROM new_rows)
           AND NOT EXISTS(SELECT * FROM new_rows EXCEPT SELECT * FROM old_rows)"
    );
    db.query_row(&sql, [], |row| row.get(0))
}

fn verify_principles(original: &Connection, db: &Connection, project: &sdable_core::ProjectId) {
    use sdable_core::configuration_storage::read_value;
    use sdable_core::principle::{PrincipleRecord, PrincipleStore};

    let identity = PrincipleStore::storage_identity(project);
    let old = read_value(original, &identity).unwrap();
    let new = read_value(db, &identity).unwrap();
    assert_eq!(old.revision, new.revision);
    let records: Vec<PrincipleRecord> =
        serde_json::from_value(old.value["principles"].clone()).unwrap();
    let current: PrincipleStore = serde_json::from_value(new.value).unwrap();
    current.validate_current().unwrap();
    assert_eq!(records.len(), current.records().len());
    for (mut expected, actual) in records.into_iter().zip(current.records()) {
        expected.legacy_key = Some(std::mem::replace(&mut expected.key, actual.key.clone()));
        assert!(&expected == actual, "Migrated project principle differs");
    }
}

fn projections(original: &Connection, table: &str, version: u32) -> (String, String) {
    let quoted = format!(r#""{}""#, table.replace('"', "\"\""));
    let mut current = format!("SELECT * FROM main.{quoted}");
    let previous = match table {
        "idea_sources" if version < upgrade::IDEA_REFERENCE_STEP.to =>
            "SELECT point, ordinal, event, revision, speaker FROM previous.idea_sources".into(),
        "idea_threads" if version < upgrade::IDEA_REFERENCE_STEP.to =>
            "SELECT *, NULL FROM previous.idea_threads".into(),
        "configuration_values" if version < upgrade::PRINCIPLE_KEY_STEP.to => {
            current.push_str(" WHERE kind <> 'project.principles'");
            "SELECT * FROM previous.configuration_values WHERE kind <> 'project.principles'".into()
        }
        "orchestration_projects" if version < upgrade::ORCHESTRATION_STEP.to =>
            "SELECT project_id, json_remove(record_json, '$.paused', '$.pauseReason')
             FROM previous.orchestration_projects".into(),
        "definition_plan_project_receipts" if version < upgrade::PLAN_REQUEST_SCOPE_STEP.to =>
            "SELECT r.*, CASE WHEN r.version_id IS NOT NULL THEN coalesce((
                SELECT json_array(v.initiative_id, json_extract(b.basis_json, '$.directPredecessors'))
                FROM main.initiative_plan_members m JOIN main.initiative_plan_versions v USING(version_id)
                JOIN main.initiative_plan_member_bases b USING(version_id, member_key)
                WHERE m.plan_version_id = r.version_id ORDER BY v.rowid LIMIT 1
             ), 'null') END, NULL FROM previous.definition_plan_project_receipts r".into(),
        "definition_plan_project_receipts" if version < upgrade::PLAN_RAW_REQUEST_STEP.to =>
            "SELECT *, NULL FROM previous.definition_plan_project_receipts".into(),
        "changes" if version < upgrade::CREATION_KEY_STEP.to => {
            let columns: String = original.query_row(
                "SELECT group_concat(name, ',') FROM
                 (SELECT name FROM pragma_table_info('changes') WHERE name <> 'creation_key' ORDER BY cid)",
                [], |row| row.get(0)
            ).unwrap();
            format!("SELECT {columns} FROM previous.changes")
        }
        "initiatives" if version < upgrade::INITIATIVE_STATUS_STEP.to =>
            "SELECT i.initiative_id, i.creation_sequence, i.title, i.description,
             CASE WHEN i.abandoned THEN 'Abandoned'
                  WHEN (SELECT min(coalesce(c.stage='Done',0)) FROM previous.initiative_members m
                        LEFT JOIN previous.changes c ON c.id=m.change_id
                        WHERE m.initiative_id=i.initiative_id) THEN 'Done' ELSE 'Active' END,
             i.source_json FROM previous.initiatives i".into(),
        "initiative_membership" if version < upgrade::INITIATIVE_STATUS_STEP.to =>
            "SELECT * FROM previous.initiative_membership
             WHERE initiative_id NOT IN (SELECT initiative_id FROM main.initiatives WHERE status <> 'Active')".into(),
        "orchestration_queue_entries" if version < upgrade::INITIATIVE_STATUS_STEP.to =>
            "SELECT * FROM previous.orchestration_queue_entries
             WHERE object_kind <> 'initiative' OR object_id NOT IN
             (SELECT initiative_id FROM main.initiatives WHERE status <> 'Active')".into(),
        "change_definitions" if version < upgrade::DRAFT_ORIGINALS_STEP.to =>
            "SELECT change_id,fingerprint,documents_json,spec_impacts_json,NULL FROM previous.change_definitions".into(),
        "change_definitions" if version < upgrade::DEFINITION_ONLY_STEP.to =>
            "SELECT change_id,fingerprint,documents_json,spec_impacts_json,draft_originals_json FROM previous.change_definitions".into(),
        "definition_plan_project_versions" if version < upgrade::DEFINITION_ONLY_STEP.to => {
            current = "SELECT version_id,plan_id,sequence,coalesce(a.payload_json,v.review_json),
                fingerprint,material_commit,source_ref,verified,intent,revision_json
                FROM main.definition_plan_project_versions v LEFT JOIN main.project_upgrade_archive a
                ON a.source='proposal' AND a.record_id=v.version_id".into();
            "SELECT version_id,plan_id,sequence,review_json,fingerprint,material_commit,source_ref,
                CASE WHEN json_type(review_json,'$.delivery') IS NOT NULL AND NOT EXISTS(
                    SELECT 1 FROM previous.definition_plan_project_confirmations c
                    WHERE c.version_id=v.version_id AND c.change_id IS NOT NULL) THEN 0 ELSE verified END,
                intent,revision_json FROM previous.definition_plan_project_versions v".into()
        },
        "authority_command_receipts" if version < upgrade::DEFINITION_ONLY_STEP.to => {
            current = "SELECT domain,command_id,coalesce(a.original_digest,r.payload_basis),outcome_kind,
                coalesce(a.payload_json,r.outcome_json) FROM main.authority_command_receipts r
                LEFT JOIN main.project_upgrade_archive a ON a.source='command' AND r.domain='authority'
                AND a.record_id=r.command_id".into();
            "SELECT * FROM previous.authority_command_receipts".into()
        },
        "change_history_streams" if version < upgrade::DEFINITION_ONLY_STEP.to => {
            current = "SELECT change_id,project_id,history_version,last_sequence-(
                SELECT count(*) FROM main.change_history_events e WHERE e.change_id=s.change_id AND e.kind='importedNote'),
                complete_from_sequence,has_earlier_gap FROM main.change_history_streams s
                WHERE last_sequence > (SELECT count(*) FROM main.change_history_events e
                WHERE e.change_id=s.change_id AND e.kind='importedNote') OR change_id IN
                    (SELECT change_id FROM previous.change_history_streams)".into();
            "SELECT * FROM previous.change_history_streams".into()
        }
        "change_history_events" | "change_history_nodes" | "change_history_node_events"
            if version < upgrade::DEFINITION_ONLY_STEP.to => {
            let key = if table=="change_history_nodes" { "first_event_id" } else { "event_id" };
            current.push_str(&format!(" WHERE {key} NOT IN (SELECT event_id FROM main.change_history_events WHERE kind='importedNote')"));
            format!("SELECT * FROM previous.{quoted}")
        }
        "exploration_files" if version < upgrade::WORKSPACE_STEP.to => {
            current.push_str(
                " UNION ALL SELECT (
                     SELECT e.id FROM previous.exploration_editions e
                     JOIN previous.exploration_works w ON e.artifact=w.id
                     WHERE w.experiment=f.experiment AND e.released IS NULL
                     ORDER BY e.created DESC, e.rowid DESC LIMIT 1
                 ), f.workspace, f.ordinal, f.path, f.encoding, f.digest
                 FROM main.exploration_workspace_files f WHERE f.workspace=1",
            );
            "SELECT * FROM previous.exploration_files".into()
        }
        "exploration_blobs" if version < upgrade::BLOB_SIZE_STEP.to =>
            "SELECT *, NULL FROM previous.exploration_blobs".into(),
        "exploration_experiments" if version < upgrade::WORK_LINKS_STEP.to =>
            "SELECT id,title,source,created,revision,finished,space FROM previous.exploration_experiments".into(),
        _ => format!("SELECT * FROM previous.{quoted}"),
    };
    (previous, current)
}

pub(crate) fn open_source_copy(
    root: &std::path::Path,
    original: &Connection,
) -> (Project, ProjectDataPaths) {
    let id: String = original
        .query_row(
            "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let project = Project {
        id: id.into(),
        name: "Upgrade verification".into(),
        source_path: root.join("source"),
        sdable_path: root.join("source/.sdable"),
        management_path: root.join("managed"),
        git_status: sdable_core::GitStatus::Existing,
    };
    std::fs::create_dir_all(&project.management_path).unwrap();
    std::fs::create_dir_all(&project.sdable_path).unwrap();
    prepare_new(&project).unwrap();
    let paths = ProjectDataPaths::for_project(&project).unwrap();
    original
        .backup(
            rusqlite::MAIN_DB,
            &paths.database,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .unwrap();
    sdable_core::storage_compatibility::observe_project_recovery(&project).unwrap();
    open(&project).unwrap();
    (project, paths)
}
