use super::*;
#[cfg(test)]
use std::{fs::OpenOptions, time::Duration};

pub struct AuthorityRepository {
    pub(crate) db: Connection,
    pub(crate) project_owner: Option<crate::ProjectId>,
    pub(crate) owner_revision: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
    pub(crate) range_counts: std::cell::RefCell<std::collections::BTreeMap<String, (u64, u64)>>,
    pub(crate) database_identity: Option<crate::project_storage::DatabaseIdentity>,
}

#[cfg(test)]
struct OpenIdentityHook {
    path: std::path::PathBuf,
    run: Box<dyn FnOnce() + Send>,
}

#[cfg(test)]
fn open_identity_hooks() -> &'static std::sync::Mutex<Vec<OpenIdentityHook>> {
    static HOOKS: std::sync::OnceLock<std::sync::Mutex<Vec<OpenIdentityHook>>> =
        std::sync::OnceLock::new();
    HOOKS.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

#[cfg(test)]
pub(crate) fn before_next_authority_open_identity_check_for_test(
    path: &Path,
    run: impl FnOnce() + Send + 'static,
) -> Result<(), AuthorityError> {
    open_identity_hooks()
        .lock()
        .map_err(|_| error("Authority open identity hook lock poisoned"))?
        .push(OpenIdentityHook {
            path: path.to_path_buf(),
            run: Box::new(run),
        });
    Ok(())
}

impl AuthorityRepository {
    #[cfg(feature = "test-support")]
    pub fn observe_selects_for_test<T>(&self, read: impl FnOnce() -> T) -> (T, Vec<String>) {
        use rusqlite::trace::{TraceEvent, TraceEventCodes};
        thread_local! {
            static SELECTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        struct Trace<'a>(&'a Connection);
        impl Drop for Trace<'_> {
            fn drop(&mut self) {
                self.0.trace_v2(TraceEventCodes::empty(), None);
            }
        }
        SELECTS.with_borrow_mut(Vec::clear);
        self.db.trace_v2(
            TraceEventCodes::SQLITE_TRACE_PROFILE,
            Some(|event| {
                if let TraceEvent::Profile(statement, _) = event {
                    let sql = statement.sql();
                    if sql.trim_start().starts_with("SELECT ") {
                        SELECTS.with_borrow_mut(|selects| selects.push(sql.into_owned()));
                    }
                }
            }),
        );
        let trace = Trace(&self.db);
        let result = read();
        drop(trace);
        (result, SELECTS.with_borrow_mut(std::mem::take))
    }

    pub fn database_path(&self) -> Result<std::path::PathBuf, AuthorityError> {
        self.db
            .path()
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
            .ok_or_else(|| error("Authority repository has no persistent database path"))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn configure_test_writer(&self, sql: &str) -> Result<(), crate::error::ErrorInput> {
        crate::project_storage::service::configure_test_writer(&self.db, sql)
    }
    pub fn ensure_empty_new_project(&self) -> Result<(), AuthorityError> {
        let mut tables = self.db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT GLOB 'sqlite_*' AND name NOT IN ('authority_storage_meta','project_storage_owner','storage_format_history')")
            .map_err(error)?;
        let names = tables
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        for name in names {
            let quoted = name.replace('"', "\"\"");
            let occupied: bool = self
                .db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM \"{quoted}\" LIMIT 1)"),
                    [],
                    |row| row.get(0),
                )
                .map_err(error)?;
            if occupied {
                return Err(error(crate::error::ErrorInput::message(format!(
                    "New Project staging Authority has unexpected {name} records"
                ))));
            }
        }
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Self, AuthorityError> {
        #[cfg(test)]
        {
            if let Ok(probe) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
                let version: i64 = probe
                    .query_row("PRAGMA user_version", [], |row| row.get(0))
                    .map_err(error)?;
                if version == 6 {
                    return Self::open_legacy_fixture(path);
                }
            }
        }
        let probe =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
        let owner: String = probe
            .query_row(
                "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(error)?;
        drop(probe);
        Self::open_project(path, &crate::ProjectId::from(owner))
    }

    #[cfg(test)]
    fn open_legacy_fixture(path: &Path) -> Result<Self, AuthorityError> {
        let db =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(error)?;
        verify_connection(&db)?;
        let published: bool = db
            .query_row(
                "SELECT published FROM authority_storage_meta WHERE singleton=1",
                [],
                |r| r.get(0),
            )
            .map_err(error)?;
        if !published {
            return Err(error(
                "Authority is verified staging data; publish it before opening a writer",
            ));
        }
        db.busy_timeout(Duration::from_secs(5)).map_err(error)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )
        .map_err(error)?;
        db.execute_batch(include_str!("query_indexes.sql"))
            .map_err(error)?;
        Ok(Self {
            db,
            project_owner: None,
            owner_revision: None,
            range_counts: Default::default(),
            database_identity: None,
        })
    }

    pub(crate) fn from_read_connection(
        db: Connection,
        project: &crate::ProjectId,
        database_identity: crate::project_storage::DatabaseIdentity,
    ) -> Self {
        Self {
            db,
            project_owner: Some(project.clone()),
            owner_revision: None,
            range_counts: Default::default(),
            database_identity: Some(database_identity),
        }
    }

    pub fn open_project(path: &Path, project: &crate::ProjectId) -> Result<Self, AuthorityError> {
        let initial_identity = crate::project_storage::database_identity(path).map_err(error)?;
        #[cfg(test)]
        let db = crate::project_storage::ProjectDatabase::open(path, project).map_err(error)?;
        #[cfg(not(test))]
        let db =
            crate::project_storage::ProjectDatabase::open_read(path, project).map_err(error)?;
        #[cfg(test)]
        {
            let hook = open_identity_hooks().lock().ok().and_then(|mut hooks| {
                hooks
                    .iter()
                    .position(|hook| hook.path == path)
                    .map(|index| hooks.remove(index).run)
            });
            if let Some(hook) = hook {
                hook();
            }
        }
        let opened_identity = crate::project_storage::database_identity(path).map_err(error)?;
        if opened_identity != initial_identity {
            return Err(error(crate::error::ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project database identity changed while opening Authority".into(),
                ),
            )));
        }
        let published: bool = db
            .query_row(
                "SELECT published FROM authority_storage_meta WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .map_err(error)?;
        if !published {
            return Err(error("Authority staging data has not been published"));
        }
        let repository = Self {
            db,
            project_owner: Some(project.clone()),
            owner_revision: None,
            range_counts: Default::default(),
            database_identity: Some(initial_identity),
        };
        repository.validate_project_contents(project)?;
        Ok(repository)
    }

    pub(crate) fn begin_change_write(
        &mut self,
        project: &crate::ProjectId,
        change: &crate::authority::ChangeId,
    ) -> Result<crate::project_storage::WriteTransaction<'_>, crate::error::ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        crate::project_storage::require_writable_change(&tx, project, change.as_str())?;
        Ok(tx)
    }

    pub(crate) fn begin_project_write(
        &mut self,
        project: &crate::ProjectId,
        policy: crate::project_storage::BeginWritePolicy,
    ) -> Result<crate::project_storage::WriteTransaction<'_>, crate::error::ErrorInput> {
        #[cfg(test)]
        if self.database_identity.is_none() {
            crate::project_storage::begin_write(&mut self.db, policy)
        } else {
            let path = self
                .db
                .path()
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from)
                .ok_or_else(|| {
                    crate::error::ErrorInput::message(
                        "Identity-bound Authority repository has no database path",
                    )
                })?;
            crate::project_storage::begin_write_as_project_expected(
                &path,
                project,
                self.database_identity
                    .expect("checked identity-bound Authority repository"),
                policy,
            )
        }
        #[cfg(not(test))]
        {
            let path = self
                .db
                .path()
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from)
                .ok_or_else(|| {
                    crate::error::ErrorInput::message(
                        "Identity-bound Authority repository has no database path",
                    )
                })?;
            let database_identity = self.database_identity.ok_or_else(|| {
                crate::error::ErrorInput::message(
                    "Authority repository is missing its database incarnation",
                )
            })?;
            crate::project_storage::begin_write_as_project_expected(
                &path,
                project,
                database_identity,
                policy,
            )
        }
    }

    pub fn create_project(path: &Path, project: &crate::ProjectId) -> Result<Self, AuthorityError> {
        crate::project_storage::ProjectDatabase::create(path, project).map_err(error)?;
        Self::open_project(path, project)
    }

    pub fn validate_project_contents(
        &self,
        project: &crate::ProjectId,
    ) -> Result<(), AuthorityError> {
        crate::project_storage::validate_owner(&self.db, project).map_err(error)?;
        for table in [
            "project_effect_state",
            "effect_receipts",
            "change_cleanup_progress",
        ] {
            let foreign: bool = self
                .db
                .query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project_id<>?1)"),
                    [project.as_str()],
                    |row| row.get(0),
                )
                .map_err(error)?;
            if foreign {
                return Err(error(
                    "Project database contains another Project's Authority",
                ));
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn create_new(path: &Path) -> Result<Self, AuthorityError> {
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(error)?,
        );
        let initialized = (|| {
            let mut db = Connection::open(path).map_err(error)?;
            db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
                .map_err(error)?;
            let tx = db.transaction().map_err(error)?;
            tx.execute_batch(include_str!("schema.sql"))
                .map_err(error)?;
            tx.execute("INSERT INTO authority_storage_meta VALUES (1,'',0,1,1)", [])
                .map_err(error)?;
            crate::work_storage::initialize_schema(&tx).map_err(error)?;
            crate::change_history::initialize_schema(&tx)?;
            tx.commit().map_err(error)
        })();
        if let Err(failure) = initialized {
            let _ = std::fs::remove_file(path);
            return Err(failure);
        }
        Self::open_legacy_fixture(path)
    }
}

#[cfg(test)]
mod open_identity_tests;

#[cfg(test)]
mod source_tests {
    use super::*;

    #[test]
    fn failed_database_open_keeps_sqlite_source_through_authority_diagnostics() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.sqlite3");
        let error = match AuthorityRepository::open(&missing) {
            Ok(_) => panic!("missing database unexpectedly opened"),
            Err(error) => error,
        };
        assert!(matches!(
            error.root_failure(),
            AuthorityError::Persistence(_)
        ));
        assert_eq!(error, error.root_failure().clone());
        let scoped = crate::error::ScopedError::from(error);
        assert!(
            scoped.diagnostic_data()["sources"]
                .to_string()
                .contains("unable to open database file")
        );
    }
}
