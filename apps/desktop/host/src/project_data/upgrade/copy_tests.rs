#![cfg(test)]
use super::*;

#[test]
#[ignore = "requires an isolated, consistent copy of a Project database"]
fn original_project_copy_reopens_through_host_preserving_every_source_table() {
    let source = std::path::PathBuf::from(std::env::var_os("SDABLE_PROJECT_UPGRADE_COPY").unwrap());
    let original = Connection::open_with_flags(&source, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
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
        let quoted = format!(r#""{}""#, table.replace('"', "\"\""));
        let previous = if table == "orchestration_projects"
            && source_version < upgrade::ORCHESTRATION_STEP.to
        {
            "SELECT project_id, json_remove(record_json, '$.paused', '$.pauseReason') FROM previous.orchestration_projects".to_owned()
        } else if table == "changes" && source_version < upgrade::CREATION_KEY_STEP.to {
            let columns = original
                .prepare("SELECT name FROM pragma_table_info('changes') WHERE name <> 'creation_key' ORDER BY cid")
                .unwrap()
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            format!("SELECT {} FROM previous.changes", columns.join(","))
        } else {
            format!("SELECT * FROM previous.{quoted}")
        };
        let sql = format!(
            "SELECT
            (SELECT count(*) FROM main.{quoted}) = (SELECT count(*) FROM previous.{quoted})
            AND NOT EXISTS(SELECT * FROM main.{quoted} EXCEPT {previous})
            AND NOT EXISTS({previous} EXCEPT SELECT * FROM main.{quoted})"
        );
        assert!(
            db.query_row(&sql, [], |r| r.get::<_, bool>(0)).unwrap(),
            "{table} changed"
        );
    }
    drop(db);
    open(&project).unwrap();
    sdable_core::session::SessionStore::load_project(&paths.database, &project.id).unwrap();
    sdable_core::authority_storage::AuthorityRepository::open_project(&paths.database, &project.id)
        .unwrap();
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
