use super::*;
use std::sync::OnceLock;

mod idea_threads;
mod orchestration;
mod plan_request_scope;
mod queue;
mod terminal_capture;

#[derive(Clone, Copy, serde::Serialize)]
pub struct ProjectLayoutStep {
    pub id: &'static str,
    pub from: u32,
    pub to: u32,
    #[serde(skip)]
    inspect_source: fn(&Connection, &ProjectId) -> Result<()>,
    #[serde(skip)]
    convert: fn(&Connection, &ProjectId) -> Result<()>,
    #[serde(skip)]
    rebuilds_tables: bool,
}

pub const INITIATIVE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.1-to-2",
    from: 1,
    to: 2,
    inspect_source: |db, project| identify(db, project, 1).map(|_| ()),
    convert: add_initiatives,
    rebuilds_tables: false,
};

pub const INITIATIVE_VIEW_SOURCE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.2-to-3",
    from: 2,
    to: 3,
    inspect_source: inspect_confirmation_layout,
    convert: add_view_sources,
    rebuilds_tables: false,
};

pub const ORCHESTRATION_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.3-to-4",
    from: 3,
    to: 4,
    inspect_source: orchestration::inspect_v3,
    convert: orchestration::remove_pause_fields,
    rebuilds_tables: false,
};

pub const PLAN_REQUEST_SCOPE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.4-to-5",
    from: 4,
    to: 5,
    inspect_source: plan_request_scope::inspect_v4,
    convert: plan_request_scope::add_request_scope,
    rebuilds_tables: false,
};
pub(super) const PLAN_REQUEST_SCOPE_COLUMN: &str = include_str!("upgrade/plan_request_scope.sql");

pub const PLAN_RAW_REQUEST_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.5-to-6",
    from: 5,
    to: 6,
    inspect_source: inspect_plan_scope_layout,
    convert: add_plan_raw_request,
    rebuilds_tables: false,
};
pub(super) const PLAN_RAW_REQUEST_COLUMN: &str = include_str!("upgrade/plan_raw_request.sql");

pub const CREATION_KEY_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.6-to-7",
    from: 6,
    to: 7,
    inspect_source: inspect_creation_key_layout,
    convert: remove_creation_key,
    rebuilds_tables: true,
};
pub(super) const REMOVE_CREATION_KEY: &str = include_str!("upgrade/remove_creation_key.sql");

pub const PROJECT_QUEUE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.7-to-8",
    from: 7,
    to: 8,
    inspect_source: queue::inspect_v7,
    convert: queue::add_prepared_queue,
    rebuilds_tables: false,
};

pub(super) const QUEUE_LAYOUT: &str = include_str!("upgrade/queue.sql");

pub const TERMINAL_CAPTURE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.8-to-9",
    from: 8,
    to: 9,
    inspect_source: terminal_capture::inspect_v8,
    convert: terminal_capture::add_registrations,
    rebuilds_tables: false,
};

pub(super) const TERMINAL_CAPTURE_LAYOUT: &str = include_str!("upgrade/terminal_captures.sql");

pub const INITIATIVE_STATUS_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.9-to-10",
    from: 9,
    to: 10,
    inspect_source: inspect_v9,
    convert: add_initiative_status,
    rebuilds_tables: true,
};

pub(super) const INITIATIVE_STATUS_LAYOUT: &str = include_str!("upgrade/initiative_status.sql");

fn inspect_v9(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v9(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_initiative_status(tx: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v9(tx, project)?;
    tx.execute_batch(INITIATIVE_STATUS_LAYOUT).map_err(failure)
}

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

fn inspect_creation_key_layout(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)?;
    let source = layout(db)?;
    let expected = v6_layout()?;
    if source == expected {
        return Ok(());
    }
    let differences = source
        .iter()
        .filter(|object| !expected.contains(object))
        .map(|object| format!("unexpected or changed {} {}", object.0, object.1))
        .chain(
            expected
                .iter()
                .filter(|object| !source.contains(object))
                .map(|object| format!("missing or changed {} {}", object.0, object.1)),
        )
        .collect::<Vec<_>>();
    Err(ProjectStorageError::Unsupported(format!(
        "Unregistered Project layout at data version 6: {}",
        differences.join(", ")
    )))
}

fn remove_creation_key(tx: &Connection, project: &ProjectId) -> Result<()> {
    inspect_creation_key_layout(tx, project)?;
    tx.execute_batch(REMOVE_CREATION_KEY).map_err(failure)
}

fn v6_layout() -> Result<Layout> {
    static V6: OnceLock<Result<Layout>> = OnceLock::new();
    V6.get_or_init(|| {
        let db = Connection::open_in_memory().map_err(failure)?;
        for sql in [
            PUBLISHED,
            INITIATIVE_DRAFTS,
            INITIATIVE_CONFIRMATION,
            INITIATIVE_VIEW_SOURCES,
            PLAN_REQUEST_SCOPE_COLUMN,
            PLAN_RAW_REQUEST_COLUMN,
        ] {
            db.execute_batch(sql).map_err(failure)?;
        }
        layout(&db)
    })
    .as_ref()
    .map_err(Clone::clone)
    .cloned()
}

pub const PRINCIPLE_KEY_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.10-to-11",
    from: 10,
    to: 11,
    inspect_source: inspect_v10,
    convert: migrate_principle_keys,
    rebuilds_tables: false,
};

fn inspect_v10(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v11(db)?;
    orchestration::inspect_current(db, project)?;
    for identity in crate::storage_compatibility::project_current::identities(project) {
        let value = crate::configuration_storage::read_value(db, &identity)
            .map_err(ProjectStorageError::invalid_input)?
            .value;
        if identity.kind == "project.principles" {
            crate::principle::migration::inspect(
                &value,
                &crate::principle::PrincipleScope::Project {
                    project_id: project.clone(),
                },
            )
            .map_err(ProjectStorageError::invalid_input)?;
        } else {
            crate::storage_compatibility::project_current::validate_value(
                &identity, &value, project,
            )?;
        }
    }
    Ok(())
}

fn migrate_principle_keys(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v10(db, project)?;
    crate::principle::migration::convert(
        db,
        &crate::principle::PrincipleScope::Project {
            project_id: project.clone(),
        },
    )
    .map_err(ProjectStorageError::invalid_input)
}

pub const SESSION_HISTORY_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.11-to-12",
    from: 11,
    to: 12,
    inspect_source: inspect_v11,
    convert: add_session_history,
    rebuilds_tables: false,
};

pub(super) const SESSION_HISTORY_LAYOUT: &str = include_str!("upgrade/session_history.sql");

fn inspect_v11(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v11(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_session_history(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v11(db, project)?;
    db.execute_batch(SESSION_HISTORY_LAYOUT).map_err(failure)
}

pub const EXPLORATION_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.12-to-13",
    from: 12,
    to: 13,
    inspect_source: inspect_v12,
    convert: add_exploration,
    rebuilds_tables: false,
};

pub(super) const EXPLORATION_LAYOUT: &str = include_str!("upgrade/exploration.sql");

fn inspect_v12(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v12(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_exploration(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v12(db, project)?;
    db.execute_batch(EXPLORATION_LAYOUT).map_err(failure)
}

pub const EXPERIMENT_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.13-to-14",
    from: 13,
    to: 14,
    inspect_source: inspect_v13,
    convert: add_experiments,
    rebuilds_tables: false,
};

pub(super) const EXPERIMENT_LAYOUT: &str = include_str!("upgrade/experiments.sql");

fn inspect_v13(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v13(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_experiments(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v13(db, project)?;
    db.execute_batch(EXPERIMENT_LAYOUT).map_err(failure)
}

pub const DELIVERY_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.14-to-15",
    from: 14,
    to: 15,
    inspect_source: inspect_v14,
    convert: add_delivery,
    rebuilds_tables: true,
};

pub(super) const DELIVERY_LAYOUT: &str = include_str!("upgrade/delivery.sql");

fn inspect_v14(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v14(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_delivery(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v14(db, project)?;
    db.execute_batch(DELIVERY_LAYOUT).map_err(failure)
}

pub const WORKSPACE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.15-to-16",
    from: 15,
    to: 16,
    inspect_source: inspect_v15,
    convert: add_workspaces,
    rebuilds_tables: false,
};

pub(super) const WORKSPACE_LAYOUT: &str = include_str!("upgrade/workspace.sql");

fn inspect_v15(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v15(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_workspaces(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v15(db, project)?;
    db.execute_batch(WORKSPACE_LAYOUT).map_err(failure)
}

pub const BLOB_SIZE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.16-to-17",
    from: 16,
    to: 17,
    inspect_source: inspect_v16,
    convert: add_blob_sizes,
    rebuilds_tables: false,
};

// Older blobs keep their original, bounded decoding path. Opening a project
// must not require decompressing or rewriting the entire material store.
pub(super) const BLOB_SIZE_LAYOUT: &str =
    "ALTER TABLE exploration_blobs ADD COLUMN original_bytes INTEGER CHECK(original_bytes >= 0);";

fn inspect_v16(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v16(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

fn add_blob_sizes(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v16(db, project)?;
    db.execute_batch(BLOB_SIZE_LAYOUT).map_err(failure)
}

pub const WORK_LINKS_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.17-to-18",
    from: 17,
    to: 18,
    inspect_source: inspect_v17,
    convert: |db, project| {
        inspect_v17(db, project)?;
        db.execute_batch(WORK_LINKS_LAYOUT).map_err(failure)
    },
    rebuilds_tables: false,
};

pub(super) const WORK_LINKS_LAYOUT: &str = include_str!("upgrade/work_links.sql");

fn inspect_v17(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v17(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const DRAFT_ORIGINALS_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.18-to-19",
    from: 18,
    to: 19,
    inspect_source: inspect_v18,
    convert: |db, project| {
        inspect_v18(db, project)?;
        db.execute_batch(DRAFT_ORIGINALS_LAYOUT).map_err(failure)
    },
    rebuilds_tables: false,
};

pub(super) const DRAFT_ORIGINALS_LAYOUT: &str = "ALTER TABLE change_definitions ADD COLUMN draft_originals_json TEXT CHECK(draft_originals_json IS NULL OR (json_valid(draft_originals_json) AND json_type(draft_originals_json)='array'));";

fn inspect_v18(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v18(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub(super) const WORK_OWNERSHIP_LAYOUT: &str = include_str!("upgrade/work_ownership.sql");

fn inspect_v19(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v19(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const WORK_OWNERSHIP_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.19-to-20",
    from: 19,
    to: 20,
    inspect_source: inspect_v19,
    convert: |db, project| {
        inspect_v19(db, project)?;
        db.execute_batch(WORK_OWNERSHIP_LAYOUT).map_err(failure)
    },
    rebuilds_tables: false,
};

pub(super) const DEFINITION_ONLY_LAYOUT: &str = include_str!("upgrade/definition_only.sql");

fn inspect_v20(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v20(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const DEFINITION_ONLY_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.20-to-21",
    from: 20,
    to: 21,
    inspect_source: inspect_v20,
    convert: |db, project| {
        inspect_v20(db, project)?;
        db.execute_batch(DEFINITION_ONLY_LAYOUT).map_err(failure)?;
        crate::authority_storage::upgrade_v21::convert(db, project)
    },
    rebuilds_tables: true,
};

pub(super) const IDEAS_LAYOUT: &str = include_str!("upgrade/ideas.sql");

fn inspect_v21(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v21(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const IDEAS_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.21-to-22",
    from: 21,
    to: 22,
    inspect_source: inspect_v21,
    convert: |db, project| {
        inspect_v21(db, project)?;
        db.execute_batch(IDEAS_LAYOUT).map_err(failure)
    },
    rebuilds_tables: false,
};

pub(super) const THREAD_LAYOUT: &str = include_str!("upgrade/idea_threads.sql");

fn inspect_v22(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v22(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const THREAD_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.22-to-23",
    from: 22,
    to: 23,
    inspect_source: inspect_v22,
    convert: |db, project| {
        inspect_v22(db, project)?;
        db.execute_batch(THREAD_LAYOUT).map_err(failure)?;
        idea_threads::backfill_offsets(db)
    },
    rebuilds_tables: false,
};

pub(super) const IDEA_REFERENCE_LAYOUT: &str = "
    ALTER TABLE idea_sources DROP COLUMN quote;
    ALTER TABLE idea_threads ADD COLUMN note_position INTEGER;
";

fn inspect_v23(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::schema::verify_v23(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

pub const IDEA_REFERENCE_STEP: ProjectLayoutStep = ProjectLayoutStep {
    id: "project.layout.23-to-24",
    from: 23,
    to: 24,
    inspect_source: inspect_v23,
    convert: |db, project| {
        inspect_v23(db, project)?;
        db.execute_batch(IDEA_REFERENCE_LAYOUT).map_err(failure)
    },
    rebuilds_tables: false,
};

pub const STEPS: &[ProjectLayoutStep] = &[
    INITIATIVE_STEP,
    INITIATIVE_VIEW_SOURCE_STEP,
    ORCHESTRATION_STEP,
    PLAN_REQUEST_SCOPE_STEP,
    PLAN_RAW_REQUEST_STEP,
    CREATION_KEY_STEP,
    PROJECT_QUEUE_STEP,
    TERMINAL_CAPTURE_STEP,
    INITIATIVE_STATUS_STEP,
    PRINCIPLE_KEY_STEP,
    SESSION_HISTORY_STEP,
    EXPLORATION_STEP,
    EXPERIMENT_STEP,
    DELIVERY_STEP,
    WORKSPACE_STEP,
    BLOB_SIZE_STEP,
    WORK_LINKS_STEP,
    DRAFT_ORIGINALS_STEP,
    WORK_OWNERSHIP_STEP,
    DEFINITION_ONLY_STEP,
    IDEAS_STEP,
    THREAD_STEP,
    IDEA_REFERENCE_STEP,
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
    db.execute_batch("PRAGMA synchronous=FULL;")
        .map_err(failure)?;
    db.pragma_update(None, "foreign_keys", !step.rebuilds_tables)
        .map_err(failure)?;
    let result = migrate_in(db, project, step);
    let restored = db
        .pragma_update(None, "foreign_keys", true)
        .map_err(failure);
    match result {
        Ok(()) => restored,
        Err(error) => {
            let _ = restored;
            Err(error)
        }
    }
}

fn migrate_in(db: &mut Connection, project: &ProjectId, step: &ProjectLayoutStep) -> Result<()> {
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
#[cfg(test)]
pub(crate) use tests::historical;
