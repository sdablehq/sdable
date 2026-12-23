use super::*;
mod peer_context;
mod stop_candidates;

fn open_project(
    path: &Path,
    project: &ProjectId,
    writable: bool,
) -> Result<Connection, SessionError> {
    #[cfg(test)]
    let connection = if writable {
        crate::project_storage::ProjectDatabase::open(path, project)
    } else {
        crate::project_storage::ProjectDatabase::open_read(path, project)
    }
    .map_err(persistence)?;
    #[cfg(not(test))]
    let connection = {
        let _ = writable;
        crate::project_storage::ProjectDatabase::open_read(path, project).map_err(persistence)?
    };
    Ok(connection)
}

fn validate_snapshot(store: &SessionStore, project: &ProjectId) -> Result<(), SessionError> {
    let valid_session = |session: &AgentSession| &session.project_id == project;
    if !store
        .interactions
        .values()
        .all(|item| &item.project_id == project)
        || !store.sessions.values().all(valid_session)
        || !store
            .command_outcomes
            .values()
            .all(|outcome| match outcome {
                SessionCommandOutcome::Session(session) => valid_session(session),
                SessionCommandOutcome::DelegatedFollowup { session, .. } => valid_session(session),
                SessionCommandOutcome::Sessions(sessions) => sessions.iter().all(valid_session),
            })
    {
        return Err(persistence(
            "Session snapshot or command receipt belongs to another Project",
        ));
    }
    Ok(())
}

impl SessionStore {
    pub(crate) fn import_project_snapshot_in(
        &self,
        db: &mut Connection,
        project: &ProjectId,
    ) -> Result<(), SessionError> {
        validate_snapshot(self, project)?;
        if let Some(path) = db.path().filter(|path| !path.is_empty()) {
            crate::project_storage::fence_existing(Path::new(path)).map_err(persistence)?;
        }
        crate::project_storage::ProjectDatabase::verify(db, project).map_err(persistence)?;
        self.write_project_snapshot_in(db)
    }

    fn write_project_snapshot_in(&self, db: &mut Connection) -> Result<(), SessionError> {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(persistence)?;
        write::persist_delta_with_receipts(
            &tx,
            &SessionStore::default(),
            self,
            "session_command_receipts",
            false,
        )?;
        tx.commit().map_err(persistence)
    }

    pub fn read_project_snapshot(path: &Path, project: &ProjectId) -> Result<Self, SessionError> {
        let db = open_project(path, project, false)?;
        let snapshot = crate::project_storage::read_transaction(&db).map_err(persistence)?;
        let store = Self::read_active_project_snapshot_in(&snapshot, project)?;
        snapshot.commit().map_err(persistence)?;
        Ok(store)
    }

    pub fn read_project_scope(
        path: &Path,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<Self, SessionError> {
        let db = open_project(path, project, false)?;
        Self::read_owner_verified_scope_in(&db, project, scope)
    }

    pub fn read_project_scope_owned(
        path: &Path,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<Self, crate::error::ErrorInput> {
        crate::authority_storage::read_owned(
            path,
            project,
            crate::authority_storage::READ_DEADLINE,
            |repository| repository.read_session_scope(project, scope),
        )
    }

    pub fn read_project_scope_owned_with_identity(
        path: &Path,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<(Self, crate::project_storage::DatabaseIdentity), crate::error::ErrorInput> {
        let identity = crate::project_storage::database_identity(path)
            .map_err(crate::error::ErrorInput::from)?;
        let store = crate::authority_storage::read_owned_expected(
            path,
            project,
            identity,
            crate::authority_storage::READ_DEADLINE,
            |repository| repository.read_session_scope(project, scope),
        )?;
        if crate::project_storage::database_identity(path)
            .map_err(crate::error::ErrorInput::from)?
            != identity
        {
            return Err(crate::error::ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project database identity changed during a Session scope read".into(),
                ),
            ));
        }
        Ok((store, identity))
    }

    pub fn read_project_snapshot_owned(
        path: &Path,
        project: &ProjectId,
    ) -> Result<Self, crate::error::ErrorInput> {
        Self::read_project_snapshot_owned_with_identity(path, project).map(|(store, _)| store)
    }

    pub fn read_project_snapshot_owned_with_identity(
        path: &Path,
        project: &ProjectId,
    ) -> Result<(Self, crate::project_storage::DatabaseIdentity), crate::error::ErrorInput> {
        let identity = crate::project_storage::database_identity(path)
            .map_err(crate::error::ErrorInput::from)?;
        let store = crate::authority_storage::read_owned_expected(
            path,
            project,
            identity,
            crate::authority_storage::READ_DEADLINE,
            |repository| {
                let snapshot = crate::project_storage::read_transaction(&repository.db)
                    .map_err(crate::error::ErrorInput::from)?;
                let store = Self::read_active_project_snapshot_in(&snapshot, project)
                    .map_err(crate::error::ErrorInput::source)?;
                snapshot.commit().map_err(crate::error::ErrorInput::from)?;
                Ok(store)
            },
        )?;
        if crate::project_storage::database_identity(path)
            .map_err(crate::error::ErrorInput::from)?
            != identity
        {
            return Err(crate::error::ErrorInput::source(
                crate::project_storage::ProjectStorageError::Conflict(
                    "Project database identity changed during a Session snapshot read".into(),
                ),
            ));
        }
        Ok((store, identity))
    }

    pub(crate) fn read_owner_verified_scope_in(
        db: &Connection,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<Self, SessionError> {
        let snapshot = crate::project_storage::read_transaction(db).map_err(persistence)?;
        let store = Self::load_project_scope(&snapshot, project, scope)?;
        snapshot.commit().map_err(persistence)?;
        Ok(store)
    }

    fn load_project_scope(
        snapshot: &Connection,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<Self, SessionError> {
        let mut store = read::load_scoped(snapshot, scope, project)?;
        validate_snapshot(&store, project)?;
        if !scope.is_summary()
            && !matches!(
                scope,
                SessionReadScope::Queue(_) | SessionReadScope::LatestTurn(_)
            )
        {
            store.load_preparation_reservations(snapshot)?;
        }
        super::read_scope::record_read(scope, &store);
        Ok(store)
    }

    fn read_active_project_snapshot_in(
        db: &Connection,
        project: &ProjectId,
    ) -> Result<Self, SessionError> {
        let mut store = read::load_scoped(db, &SessionReadScope::Project, project)?;
        validate_snapshot(&store, project)?;
        store.load_preparation_reservations(db)?;
        Ok(store)
    }

    pub(crate) fn persist_owned_project_delta_in(
        &self,
        transaction: &crate::project_storage::WriteTransaction<'_>,
        project: &ProjectId,
        previous: &Self,
    ) -> Result<(), SessionError> {
        previous.require_registered_writer(project, transaction.database_identity())?;
        self.persist_project_delta_in(transaction, project, previous)
    }

    pub(crate) fn persist_project_delta_in(
        &self,
        transaction: &rusqlite::Connection,
        project: &ProjectId,
        previous: &Self,
    ) -> Result<(), SessionError> {
        if !previous.turn_writer.ptr_eq(&self.turn_writer)
            || (!previous.turn_writer.ptr_eq(&std::sync::Weak::new())
                && previous.turn_writer.upgrade().is_none())
        {
            return Err(SessionError::TurnWriterMismatch);
        }
        validate_snapshot(previous, project)?;
        validate_snapshot(self, project)?;
        previous.validate_preparation_reservations(transaction)?;
        write::validate_project_working_set(transaction, previous, self)?;
        write::persist_current_project_delta(transaction, previous, self)?;
        self.persist_history(transaction)?;
        self.persist_preparation_reservations(transaction, previous)?;
        Ok(())
    }
    pub fn create_project_database(
        path: &Path,
        project: &ProjectId,
        initial: &Self,
    ) -> Result<(), SessionError> {
        validate_snapshot(initial, project)?;
        match fs::symlink_metadata(path) {
            Ok(_) => {
                return Err(persistence(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "Project database already exists",
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(persistence(error)),
        }
        crate::project_storage::close_project_storage(path).map_err(persistence)?;
        crate::project_storage::ProjectDatabase::create(path, project).map_err(persistence)?;
        let mut connection =
            crate::project_storage::ProjectDatabase::open(path, project).map_err(persistence)?;
        initial.import_project_snapshot_in(&mut connection, project)?;
        connection
            .close()
            .map_err(|(_, error)| persistence(error))?;
        crate::project_storage::activate_project_storage(path).map_err(persistence)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_project(path: &Path, project: &ProjectId) -> Result<Self, SessionError> {
        let (previous, database_identity) =
            Self::read_project_snapshot_owned_with_identity(path, project).map_err(persistence)?;
        let mut store = previous.clone();
        if reconcile_after_restart(&mut store)? {
            store.persist_project_delta_observed(
                path,
                project,
                &previous,
                database_identity,
                false,
                &mut false,
            )?;
        }
        Ok(store)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn persist_project_delta(
        &self,
        path: &Path,
        project: &ProjectId,
        previous: &Self,
    ) -> Result<(), SessionError> {
        self.persist_project_delta_with_policy(
            path,
            project,
            previous,
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session"),
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn persist_project_read_delta(
        &self,
        path: &Path,
        project: &ProjectId,
        previous: &Self,
    ) -> Result<(), SessionError> {
        self.persist_project_delta_with_policy(
            path,
            project,
            previous,
            crate::project_storage::BeginWritePolicy::READ_POSITION,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    fn persist_project_delta_with_policy(
        &self,
        path: &Path,
        project: &ProjectId,
        previous: &Self,
        policy: crate::project_storage::BeginWritePolicy,
    ) -> Result<(), SessionError> {
        let database_identity =
            crate::project_storage::database_identity(path).map_err(persistence)?;
        self.persist_project_delta_with_observation(
            path,
            project,
            previous,
            policy,
            database_identity,
            &mut false,
        )
    }

    pub(in crate::session) fn persist_project_delta_observed(
        &self,
        path: &Path,
        project: &ProjectId,
        previous: &Self,
        database_identity: crate::project_storage::DatabaseIdentity,
        read_marker: bool,
        encountered_busy: &mut bool,
    ) -> Result<(), SessionError> {
        let policy = if read_marker {
            crate::project_storage::BeginWritePolicy::READ_POSITION
        } else {
            crate::project_storage::BeginWritePolicy::ORDINARY.for_domain("session")
        };
        self.persist_project_delta_with_observation(
            path,
            project,
            previous,
            policy,
            database_identity,
            encountered_busy,
        )
    }

    fn persist_project_delta_with_observation(
        &self,
        path: &Path,
        project: &ProjectId,
        previous: &Self,
        policy: crate::project_storage::BeginWritePolicy,
        database_identity: crate::project_storage::DatabaseIdentity,
        encountered_busy: &mut bool,
    ) -> Result<(), SessionError> {
        let transaction = crate::project_storage::begin_write_as_project_expected_observed(
            path,
            project,
            database_identity,
            policy,
            encountered_busy,
        )
        .map_err(persistence)?;
        self.persist_project_delta_in(&transaction, project, previous)?;
        transaction.commit().map_err(persistence)
    }
}

#[cfg(test)]
#[path = "../../../../../quality/cases/rust/sdable-core/session/sqlite/project/tests.rs"]
mod tests;

#[cfg(test)]
mod scoped_tests;
