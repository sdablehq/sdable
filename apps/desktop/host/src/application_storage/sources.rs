use super::*;
use sdable_core::managed_storage::{self, PublicationMode};
use serde_json::Value;

pub(super) fn require_first_use(root: &Path) -> Result<()> {
    let paths = ApplicationStore::ALL
        .into_iter()
        .map(|store| store.path(root))
        .chain(
            [
                "project-removals.sqlite3",
                "authority.sqlite3",
                "sessions.sqlite3",
                "runtime.json",
                "guide.json",
                "guides.json",
                "principles.json",
                "reachability.json",
                "global-principles.transfer.json",
                "preview-runtime/runtime-foundations.json",
            ]
            .map(|name| root.join(name)),
        );
    for path in paths {
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(error(e)),
            Ok(_) => {
                return Err(ApplicationStorageFailure::message(format!(
                    "Unsupported application source at {}; original data was preserved",
                    path.display()
                )));
            }
        }
    }
    let projects = root.join("projects");
    if projects.try_exists().map_err(error)?
        && fs::read_dir(projects)
            .map_err(error)?
            .next()
            .transpose()
            .map_err(error)?
            .is_some()
    {
        return Err(
            "Existing Projects have no application activation receipt; original data was preserved"
                .into(),
        );
    }
    Ok(())
}

pub(super) fn publish_barrier(lease: &WriterLease, request: &str) -> Result<()> {
    let identity = managed_storage::Identity::application("app.projects", u32::MAX);
    let value = serde_json::json!({"layout":"app.sqlite3","requiresApplicationPreparation":true,"requestId":request});
    let (_, bytes) =
        managed_storage::serialize_current(&identity, &value, |_| Ok(())).map_err(error)?;
    managed_storage::publish_bytes(lease, lease.target(), &bytes, PublicationMode::CreateNew)
        .map_err(error)
}

fn default_value(store: ApplicationStore) -> Result<Value> {
    match store {
        ApplicationStore::Projects => serde_json::to_value(sdable_core::ProjectRegistry::default()),
        ApplicationStore::Preferences => {
            serde_json::to_value(sdable_core::preferences::PreferenceStore::default())
        }
        ApplicationStore::NodeRuntime => {
            serde_json::to_value(sdable_core::node_runtime::NodeRuntimeConfiguration::default())
        }
        ApplicationStore::Principles => {
            let initial = sdable_core::principle::PrincipleStore::application_initial()
                .map_err(ApplicationStorageFailure::from)?;
            serde_json::to_value(initial)
        }
        ApplicationStore::Agents => {
            serde_json::to_value(crate::agents::AgentConfiguration::default())
        }
        ApplicationStore::AgentIntents => {
            serde_json::to_value(crate::agents::intents::AgentIntentConfiguration::default())
        }
        ApplicationStore::PreviewFoundations => {
            serde_json::to_value(serde_json::json!({"executablePaths":{}}))
        }
    }
    .map_err(error)
}
pub(super) fn initialize_schema(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE application_layout(singleton INTEGER PRIMARY KEY CHECK(singleton=1),owner TEXT NOT NULL CHECK(owner='application'),generation TEXT NOT NULL) STRICT;").map_err(error)?;
    db.pragma_update(None, "user_version", CURRENT_VERSION)
        .map_err(error)?;
    configuration::initialize_schema(db).map_err(error)?;
    sdable_core::project_storage::initialize_removal_schema(db).map_err(error)
}

pub(super) fn validate_schema(db: &Connection) -> Result<()> {
    fn shape(db: &Connection) -> Result<Vec<(String, String, String, Option<String>)>> {
        let mut statement = db
            .prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name")
            .map_err(error)?;
        statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(error)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(error)
    }
    let canonical = Connection::open_in_memory().map_err(error)?;
    initialize_schema(&canonical)?;
    if shape(db)? != shape(&canonical)? {
        return Err("Application schema contains unsupported or missing objects".into());
    }
    Ok(())
}

pub(super) fn create_database(path: &Path, request: &str) -> Result<()> {
    let mut db = Connection::open(path).map_err(error)?;
    db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")
        .map_err(error)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    initialize_schema(&tx)?;
    tx.execute(
        "INSERT INTO application_layout VALUES(1,'application',?1)",
        [request],
    )
    .map_err(error)?;
    for store in ApplicationStore::ALL {
        let value = default_value(store)?;
        configuration::insert_initial(&tx, &store.current_identity(), &value).map_err(error)?;
    }
    configuration::insert_initial(
        &tx,
        &crate::commands::agent_availability::RuntimeEntries::storage_identity(),
        &serde_json::to_value(crate::commands::agent_availability::RuntimeEntries::default())
            .map_err(error)?,
    )
    .map_err(error)?;
    tx.commit().map_err(error)?;
    db.close().map_err(|(_, e)| error(e))?;
    persistence::sync(path)?;
    Ok(())
}
pub(super) fn verify_barrier(root: &Path, request: &str) -> Result<()> {
    let value = managed_storage::read_current::<Value>(
        &ApplicationStore::Projects.path(root),
        &managed_storage::Identity::application("app.projects", u32::MAX),
        |_| Ok(()),
    )
    .map_err(error)?
    .value;
    if value
        != serde_json::json!({"layout":"app.sqlite3","requiresApplicationPreparation":true,"requestId":request})
    {
        return Err("Application refusal barrier belongs to another request".into());
    }
    Ok(())
}
