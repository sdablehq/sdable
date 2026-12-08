use super::*;
use std::sync::OnceLock;

mod orchestration;
mod plan_request_scope;

#[derive(Clone, Copy, serde::Serialize)]
pub struct ProjectLayoutStep {
    pub id: &'static str,
    pub from: u32,
    pub to: u32,
    #[serde(skip)]
    inspect_source: fn(&Connection, &ProjectId) -> Result<()>,
    #[serde(skip)]
    convert: fn(&Connection, &ProjectId) -> Result<()>,
}

pub const INITIATIVE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.1-to-2",
    from: 1,
    to: 2,
    inspect_source: |db, project| identify(db, project, 1).map(|_| ()),
    convert: add_initiatives,
};

pub const INITIATIVE_VIEW_SOURCE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.2-to-3",
    from: 2,
    to: 3,
    inspect_source: inspect_confirmation_layout,
    convert: add_view_sources,
};

pub const ORCHESTRATION_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.3-to-4",
    from: 3,
    to: 4,
    inspect_source: orchestration::inspect_v3,
    convert: orchestration::remove_pause_fields,
};

pub const PLAN_REQUEST_SCOPE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.4-to-5",
    from: 4,
    to: 5,
    inspect_source: plan_request_scope::inspect_v4,
    convert: plan_request_scope::add_request_scope,
};
pub(super) const PLAN_REQUEST_SCOPE_COLUMN: &str = include_str!("upgrade/plan_request_scope.sql");

pub const PLAN_RAW_REQUEST_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.5-to-6",
    from: 5,
    to: 6,
    inspect_source: inspect_plan_scope_layout,
    convert: add_plan_raw_request,
};
pub(super) const PLAN_RAW_REQUEST_COLUMN: &str = include_str!("upgrade/plan_raw_request.sql");

fn inspect_plan_scope_layout(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v5(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_plan_raw_request(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_plan_scope_layout(db, project)?;
    db.execute_batch(PLAN_RAW_REQUEST_COLUMN).map_err(failure)
}

pub const STEPS: &[ProjectLayoutStep] = &[
    INITIATIVE_STEP,
    INITIATIVE_VIEW_SOURCE_STEP,
    ORCHESTRATION_STEP,
    PLAN_REQUEST_SCOPE_STEP,
    PLAN_RAW_REQUEST_STEP,
];

pub fn step_from(version: i64) -> Option<&'static ProjectLayoutStep> {
    STEPS.iter().find(|step| i64::from(step.from) == version)
}

pub(super) const INITIATIVE_DRAFTS: &str = include_str!("upgrade/initiative_drafts.sql");
pub(super) const INITIATIVE_CONFIRMATION: &str =
    include_str!("upgrade/initiative_confirmation.sql");
pub(super) const INITIATIVE_VIEW_SOURCES: &str =
    include_str!("upgrade/initiative_view_sources.sql");
const PUBLISHED: &str = include_str!("upgrade/published_v1.sql");

#[derive(Clone, Copy)]
enum SourceLayout {
    Published,
    Drafts,
    Complete,
}

type Layout = Vec<(String, String, String, String)>;

fn layout(db: &Connection) -> Result<Layout> {
    let mut statement = db.prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY type,name").map_err(failure)?;
    statement
        .query_map([], |row| {
            let name: String = row.get(1)?;
            let sql: String = row.get(3)?;
            let definition = super::schema::table_definition_body(&sql, &name).to_owned();
            Ok((row.get(0)?, name, row.get(2)?, definition))
        })
        .map_err(failure)?
        .collect::<rusqlite::Result<_>>()
        .map_err(failure)
}

fn registered_layouts() -> Result<&'static [Layout; 4]> {
    static REGISTERED: OnceLock<Result<[Layout; 4]>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let db = Connection::open_in_memory().map_err(failure)?;
            db.execute_batch(PUBLISHED).map_err(failure)?;
            let published = layout(&db)?;
            db.execute_batch(INITIATIVE_DRAFTS).map_err(failure)?;
            let drafts = layout(&db)?;
            db.execute_batch(INITIATIVE_CONFIRMATION).map_err(failure)?;
            let confirmation = layout(&db)?;
            db.execute_batch(INITIATIVE_VIEW_SOURCES).map_err(failure)?;
            Ok([published, drafts, confirmation, layout(&db)?])
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn identify(db: &Connection, project: &ProjectId, version: u32) -> Result<SourceLayout> {
    validate_owner(db, project)?;
    let actual = layout(db)?;
    let [published, drafts, complete, _] = registered_layouts()?;
    let source = if &actual == published {
        SourceLayout::Published
    } else if &actual == drafts {
        SourceLayout::Drafts
    } else if &actual == complete {
        SourceLayout::Complete
    } else {
        return Err(ProjectStorageError::Unsupported(format!(
            "Unregistered Project layout at data version {version}"
        )));
    };
    validate_configurations(db, project)?;
    Ok(source)
}

fn validate_configurations(db: &Connection, project: &ProjectId) -> Result<()> {
    for kind in ["project.runtime", "project.principles", "project.guides"] {
        let identity =
            crate::configuration_storage::ConfigurationIdentity::project(kind, project.as_str());
        crate::configuration_storage::read_value(db, &identity)
            .map_err(ProjectStorageError::invalid_input)?;
    }
    Ok(())
}

pub fn version(db: &Connection) -> Result<u32> {
    db.pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(failure)
}

pub fn inspect(db: &Connection, project: &ProjectId, stored: u32) -> Result<()> {
    if let Some(step) = step_from(i64::from(stored)) {
        (step.inspect_source)(db, project)
    } else {
        ProjectDatabase::verify(db, project)?;
        orchestration::inspect_current(db, project)
    }
}

pub(crate) fn recovery_reader(path: &Path, project: &ProjectId) -> Result<Connection> {
    let db = ProjectDatabase::read_connection(path)?;
    inspect(&db, project, version(&db)?)?;
    Ok(db)
}

pub fn migrate(db: &mut Connection, project: &ProjectId, step: &ProjectLayoutStep) -> Result<()> {
    db.busy_timeout(Duration::from_secs(5)).map_err(failure)?;
    db.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")
        .map_err(failure)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failure)?;
    let stored = version(&tx)?;
    if stored == step.to {
        return inspect(&tx, project, stored);
    }
    if stored != step.from {
        return Err(ProjectStorageError::Conflict(format!(
            "{} requires database version {}, found {stored}",
            step.id, step.from
        )));
    }
    (step.convert)(&tx, project)?;
    tx.pragma_update(None, "user_version", step.to)
        .map_err(failure)?;
    inspect(&tx, project, step.to)?;
    let invalid: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |row| row.get(0),
        )
        .map_err(failure)?;
    if invalid {
        return Err(ProjectStorageError::Invalid(
            "Project upgrade found an invalid foreign key reference".into(),
        ));
    }
    tx.commit().map_err(failure)
}

fn add_initiatives(tx: &Connection, project: &ProjectId) -> Result<()> {
    let source = identify(tx, project, INITIATIVE_STEP.from)?;
    if matches!(source, SourceLayout::Published) {
        tx.execute_batch(INITIATIVE_DRAFTS).map_err(failure)?;
    }
    if !matches!(source, SourceLayout::Complete) {
        tx.execute_batch(INITIATIVE_CONFIRMATION).map_err(failure)?;
    }
    Ok(())
}

fn inspect_confirmation_layout(db: &Connection, project: &ProjectId) -> Result<()> {
    if matches!(
        identify(db, project, INITIATIVE_VIEW_SOURCE_STEP.from)?,
        SourceLayout::Complete
    ) {
        return Ok(());
    }
    Err(ProjectStorageError::Unsupported(
        "Unregistered Project layout at data version 2".into(),
    ))
}

fn add_view_sources(tx: &Connection, project: &ProjectId) -> Result<()> {
    inspect_confirmation_layout(tx, project)?;
    tx.execute_batch(INITIATIVE_VIEW_SOURCES).map_err(failure)
}

#[cfg(test)]
mod tests;
