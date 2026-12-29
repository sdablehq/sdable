use super::*;
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

type Object = (String, String, String, String);

fn objects(db: &Connection) -> Result<Vec<Object>> {
    let mut statement = db.prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' AND type IN ('table','index','view','trigger') ORDER BY type,name").map_err(failure)?;
    statement
        .query_map([], |row| {
            let name: String = row.get(1)?;
            let table: String = row.get(2)?;
            let exact_work = crate::work_storage::project_owner::is_work_table(&table);
            let normalized = if exact_work
                || matches!(
                    table.as_str(),
                    "change_definitions" | "change_requirements" | "project_upgrade_archive"
                )
                || table == "turns"
                || table.starts_with("change_history_node")
                || table.starts_with("definition_plan")
                || table.starts_with("initiative_plan")
                || table == "definition_material_generations"
                || table == "definition_preparation_reservations"
                || table == "session_part_categories"
                || table.starts_with("session_history")
                || table.starts_with("idea_")
                || table.starts_with("exploration_")
                || table == "work_round_blockers"
                || name == "work_rounds_reviewer_session"
                || matches!(name.as_str(), "sessions_space" | "sessions_subject")
            {
                let sql: String = row.get(3)?;
                let definition = table_definition_body(&sql, &name);
                if exact_work {
                    normalize_work_definition(definition)
                } else {
                    definition.chars().filter(|c| !c.is_whitespace()).collect()
                }
            } else {
                String::new()
            };
            Ok((row.get(0)?, name, table, normalized))
        })
        .map_err(failure)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(failure)
}

pub(super) fn table_definition_body<'a>(sql: &'a str, name: &str) -> &'a str {
    if let Some((identifier, body)) = sql
        .strip_prefix("CREATE TABLE ")
        .and_then(|declaration| declaration.split_once('('))
    {
        let identifier = identifier.trim_end();
        let unquoted = identifier
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'));
        if identifier == name || unquoted == Some(name) {
            return body;
        }
    }
    sql
}

fn normalize_work_definition(sql: &str) -> String {
    let mut quote = None;
    sql.chars()
        .filter(|&character| {
            match quote {
                Some(mark) if mark == character => quote = None,
                None if matches!(character, '\'' | '"') => quote = Some(character),
                _ => {}
            }
            quote.is_some() || !character.is_whitespace()
        })
        .collect()
}

pub(super) fn initialize(db: &Connection) -> Result<()> {
    initialize_v23(db)?;
    db.execute_batch(super::upgrade::IDEA_REFERENCE_LAYOUT)
        .map_err(failure)
}

fn initialize_v23(db: &Connection) -> Result<()> {
    initialize_v22(db)?;
    db.execute_batch(super::upgrade::THREAD_LAYOUT)
        .map_err(failure)
}

fn initialize_v22(db: &Connection) -> Result<()> {
    initialize_v21(db)?;
    db.execute_batch(super::upgrade::IDEAS_LAYOUT)
        .map_err(failure)
}

fn initialize_v21(db: &Connection) -> Result<()> {
    initialize_v20(db)?;
    db.execute_batch(super::upgrade::DEFINITION_ONLY_LAYOUT)
        .map_err(failure)
}

fn initialize_v20(db: &Connection) -> Result<()> {
    initialize_v19(db)?;
    db.execute_batch(super::upgrade::WORK_OWNERSHIP_LAYOUT)
        .map_err(failure)
}

fn initialize_v19(db: &Connection) -> Result<()> {
    initialize_v18(db)?;
    db.execute_batch(super::upgrade::DRAFT_ORIGINALS_LAYOUT)
        .map_err(failure)
}

fn initialize_v18(db: &Connection) -> Result<()> {
    initialize_v17(db)?;
    db.execute_batch(super::upgrade::WORK_LINKS_LAYOUT)
        .map_err(failure)
}

fn initialize_v17(db: &Connection) -> Result<()> {
    initialize_v16(db)?;
    db.execute_batch(super::upgrade::BLOB_SIZE_LAYOUT)
        .map_err(failure)
}

fn initialize_v16(db: &Connection) -> Result<()> {
    initialize_v15(db)?;
    db.execute_batch(super::upgrade::WORKSPACE_LAYOUT)
        .map_err(failure)
}

fn initialize_v15(db: &Connection) -> Result<()> {
    initialize_v14(db)?;
    db.execute_batch(super::upgrade::DELIVERY_LAYOUT)
        .map_err(failure)
}

fn initialize_v14(db: &Connection) -> Result<()> {
    initialize_v13(db)?;
    db.execute_batch(super::upgrade::EXPERIMENT_LAYOUT)
        .map_err(failure)
}

fn initialize_v13(db: &Connection) -> Result<()> {
    initialize_v12(db)?;
    db.execute_batch(super::upgrade::EXPLORATION_LAYOUT)
        .map_err(failure)
}

fn initialize_v12(db: &Connection) -> Result<()> {
    initialize_v11(db)?;
    db.execute_batch(super::upgrade::SESSION_HISTORY_LAYOUT)
        .map_err(failure)
}

fn initialize_v11(db: &Connection) -> Result<()> {
    initialize_v9(db)?;
    db.execute_batch(super::upgrade::INITIATIVE_STATUS_LAYOUT)
        .map_err(failure)
}

fn initialize_v9(db: &Connection) -> Result<()> {
    initialize_v8(db)?;
    db.execute_batch(super::upgrade::TERMINAL_CAPTURE_LAYOUT)
        .map_err(failure)
}

fn initialize_v8(db: &Connection) -> Result<()> {
    initialize_v7(db)?;
    db.execute_batch(crate::orchestration::QUEUE_SCHEMA)
        .map_err(failure)
}

fn initialize_v7(db: &Connection) -> Result<()> {
    initialize_v5(db)?;
    db.execute_batch(super::upgrade::PLAN_RAW_REQUEST_COLUMN)
        .map_err(failure)
}

fn initialize_v5(db: &Connection) -> Result<()> {
    initialize_v4(db)?;
    db.execute_batch(super::upgrade::PLAN_REQUEST_SCOPE_COLUMN)
        .map_err(failure)
}

fn initialize_v4(db: &Connection) -> Result<()> {
    for schema in [
        include_str!("schema/authority.sql"),
        include_str!("schema/session.sql"),
        include_str!("schema/definition_plan.sql"),
        super::upgrade::INITIATIVE_DRAFTS,
        super::upgrade::INITIATIVE_CONFIRMATION,
        super::upgrade::INITIATIVE_VIEW_SOURCES,
        include_str!("schema/work.sql"),
    ] {
        db.execute_batch(schema).map_err(failure)?;
    }
    db.execute("INSERT INTO authority_storage_meta VALUES (1,'',0,1,1)", [])
        .map_err(failure)?;
    crate::change_history::initialize_schema(db).map_err(failure)?;
    crate::configuration_storage::initialize_schema(db).map_err(failure)?;
    db.execute_batch(crate::orchestration::SCHEMA)
        .map_err(failure)?;
    db.execute_batch(crate::acceptance::preparation_requests::SCHEMA)
        .map_err(failure)?;
    Ok(())
}

fn canonical_database(initialize: fn(&Connection) -> Result<()>) -> Result<Connection> {
    let mut db = Connection::open_in_memory().map_err(failure)?;
    bind_new_database_owner(&mut db, &ProjectId::from("canonical-project".to_string()))?;
    initialize(&db)?;
    Ok(db)
}

fn expected() -> Result<Vec<Object>> {
    static EXPECTED: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    EXPECTED
        .get_or_init(|| objects(&canonical_database(initialize)?))
        .clone()
}

pub(super) fn verify_v4(db: &Connection) -> Result<()> {
    static EXPECTED_V4: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V4
        .get_or_init(|| objects(&canonical_database(initialize_v4)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)
}

pub(super) fn verify_v5(db: &Connection) -> Result<()> {
    static EXPECTED_V5: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V5
        .get_or_init(|| objects(&canonical_database(initialize_v5)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)
}

pub(super) fn verify_v7(db: &Connection) -> Result<()> {
    static EXPECTED_V7: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V7
        .get_or_init(|| objects(&canonical_database(initialize_v7)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)
}

pub(super) fn verify_v8(db: &Connection) -> Result<()> {
    static EXPECTED_V8: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V8
        .get_or_init(|| objects(&canonical_database(initialize_v8)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)
}

pub(super) fn verify_v9(db: &Connection) -> Result<()> {
    static EXPECTED_V9: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V9
        .get_or_init(|| objects(&canonical_database(initialize_v9)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)
}

pub(super) fn verify_v11(db: &Connection) -> Result<()> {
    static EXPECTED_V11: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V11
        .get_or_init(|| objects(&canonical_database(initialize_v11)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v12(db: &Connection) -> Result<()> {
    static EXPECTED_V12: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = EXPECTED_V12
        .get_or_init(|| objects(&canonical_database(initialize_v12)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v13(db: &Connection) -> Result<()> {
    static V13: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V13
        .get_or_init(|| objects(&canonical_database(initialize_v13)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v14(db: &Connection) -> Result<()> {
    static V14: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V14
        .get_or_init(|| objects(&canonical_database(initialize_v14)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v15(db: &Connection) -> Result<()> {
    static V15: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V15
        .get_or_init(|| objects(&canonical_database(initialize_v15)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v16(db: &Connection) -> Result<()> {
    static V16: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V16
        .get_or_init(|| objects(&canonical_database(initialize_v16)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v17(db: &Connection) -> Result<()> {
    static V17: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V17
        .get_or_init(|| objects(&canonical_database(initialize_v17)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v18(db: &Connection) -> Result<()> {
    static V18: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V18
        .get_or_init(|| objects(&canonical_database(initialize_v18)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v19(db: &Connection) -> Result<()> {
    static V19: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V19
        .get_or_init(|| objects(&canonical_database(initialize_v19)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v20(db: &Connection) -> Result<()> {
    static V20: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V20
        .get_or_init(|| objects(&canonical_database(initialize_v20)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v21(db: &Connection) -> Result<()> {
    static V21: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V21
        .get_or_init(|| objects(&canonical_database(initialize_v21)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v22(db: &Connection) -> Result<()> {
    static V22: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V22
        .get_or_init(|| objects(&canonical_database(initialize_v22)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify_v23(db: &Connection) -> Result<()> {
    static V23: OnceLock<Result<Vec<Object>>> = OnceLock::new();
    let expected = V23
        .get_or_init(|| objects(&canonical_database(initialize_v23)?))
        .as_ref()
        .map_err(Clone::clone)?;
    verify_against(db, expected)?;
    verify_initiative_status(db)
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    verify_against(db, &expected()?)?;
    verify_initiative_status(db)
}

fn verify_initiative_status(db: &Connection) -> Result<()> {
    let status = db
        .prepare("PRAGMA table_info(initiatives)")
        .map_err(failure)?
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })
        .map_err(failure)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(failure)?
        .into_iter()
        .find(|(name, _, _)| name == "status");
    if status.is_none_or(|(_, kind, not_null)| kind != "TEXT" || not_null != 1) {
        return Err(ProjectStorageError::Invalid(
            "Initiative status column differs from the registered layout".into(),
        ));
    }
    let abandoned: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('initiatives') WHERE name='abandoned')",
            [],
            |row| row.get(0),
        )
        .map_err(failure)?;
    if abandoned {
        return Err(ProjectStorageError::Invalid(
            "Initiative layout still keeps the replaced abandonment flag".into(),
        ));
    }
    Ok(())
}

fn verify_against(db: &Connection, expected: &[Object]) -> Result<()> {
    let closing: Option<(String, String)> = db
        .prepare("PRAGMA table_info(change_accept_progress)")
        .map_err(failure)?
        .query_map([], |row| {
            Ok((row.get::<_, String>(1)?, row.get::<_, String>(2)?))
        })
        .map_err(failure)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(failure)?
        .into_iter()
        .find(|(name, _)| name == "closing_json");
    if closing.is_none_or(|(_, kind)| kind != "TEXT") {
        return Err(ProjectStorageError::Invalid(
            "Accept closing column differs from the registered layout".into(),
        ));
    }
    let draft_basis: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('turns') WHERE name='definition_draft_basis' AND type='TEXT')", [], |row| row.get(0)).map_err(failure)?;
    if !draft_basis {
        return Err(ProjectStorageError::Invalid(
            "Turn draft basis column differs from the registered layout".into(),
        ));
    }
    let definition_edit_revision: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('changes') WHERE name='definition_edit_revision' AND type='INTEGER' AND [notnull]=1)", [], |row| row.get(0)).map_err(failure)?;
    if !definition_edit_revision {
        return Err(ProjectStorageError::Invalid(
            "Definition edit revision column differs from the registered layout".into(),
        ));
    }
    let preparation_binding: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('definition_preparations') WHERE name='preparation_json' AND type='TEXT')", [], |row| row.get(0)).map_err(failure)?;
    if !preparation_binding {
        return Err(ProjectStorageError::Invalid(
            "Definition preparation column differs from the registered layout".into(),
        ));
    }
    let has_project_column: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_xinfo('sessions') WHERE lower(name)='project_id')",
            [],
            |row| row.get(0),
        )
        .map_err(failure)?;
    if has_project_column {
        return Err(ProjectStorageError::Invalid(
            "Session rows must use the Project owner".into(),
        ));
    }
    let (project_columns, review_revision): (i64, bool) = db
        .query_row(
            "SELECT count(*) FILTER (WHERE name='project_id'),
                    count(*) FILTER (WHERE name='review_revision' AND type='INTEGER' AND [notnull]=1)
             FROM pragma_table_info('changes')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(failure)?;
    if !review_revision {
        return Err(ProjectStorageError::Invalid(
            "Review revision column is missing from the registered layout".into(),
        ));
    }
    if project_columns != 0 {
        return Err(ProjectStorageError::Invalid(
            "Change rows must use the Project owner".into(),
        ));
    }
    let cleanup_basis: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('change_cleanup_progress') WHERE name='workspace_cleanup_json' AND type='TEXT')", [], |row| row.get(0)).map_err(failure)?;
    if !cleanup_basis {
        return Err(ProjectStorageError::Invalid(
            "Workspace cleanup column differs from the registered layout".into(),
        ));
    }
    let actual = objects(db)?;
    if actual != expected {
        let differences = actual
            .iter()
            .filter(|object| !expected.contains(object))
            .map(|object| format!("unexpected or changed {} {}", object.0, object.1))
            .chain(
                expected
                    .iter()
                    .filter(|object| !actual.contains(object))
                    .map(|object| format!("missing or changed {} {}", object.0, object.1)),
            )
            .collect::<Vec<_>>();
        return Err(ProjectStorageError::Invalid(format!(
            "Project schema differs from the registered layout: {}",
            differences.join(", ")
        )));
    }
    Ok(())
}
