use super::*;
use crate::control_plane::project_handle::{ProjectGuard, ProjectHandle};
use sdable_core::error::ErrorInput;
use sdable_core::session::{AgentSession, SessionReadScope};
use std::ops::Deref;

mod owned_commands;

pub(super) fn owner_read_failure(error: ErrorInput) -> ErrorInput {
    ErrorInput::source(
        sdable_core::session::SessionError::Persistence("Project Session owner read failed".into())
            .with_cause(error),
    )
}

#[cfg(test)]
thread_local! {
    static FAIL_TURN_PERSIST: std::cell::RefCell<Option<sdable_core::session::TurnId>> = const { std::cell::RefCell::new(None) };
}

pub(crate) struct ProjectSessionStore {
    path: PathBuf,
    turns: sdable_core::session::TurnProjectRegistration,
}

#[derive(Clone)]
pub(super) struct SessionChannels {
    writer: ProjectHandle<ProjectSessionStore>,
    reader: ProjectHandle<ProjectSessionStore>,
}

#[derive(Default)]
pub(super) struct SessionOwners {
    sessions: BTreeMap<SessionId, ProjectId>,
    turns: BTreeMap<sdable_core::session::TurnId, ProjectId>,
    turn_sessions: BTreeMap<sdable_core::session::TurnId, SessionId>,
    pending_sessions: BTreeMap<SessionId, ProjectId>,
    pending_turns: BTreeMap<sdable_core::session::TurnId, ProjectId>,
}
impl SessionOwners {
    pub(super) fn session_project(&self, session: &SessionId) -> Option<ProjectId> {
        self.sessions.get(session).cloned()
    }
    pub(super) fn turn_project(&self, turn: &sdable_core::session::TurnId) -> Option<ProjectId> {
        self.turns.get(turn).cloned()
    }
    fn check(&self, project: &ProjectId, store: &SessionStore) -> Result<(), ErrorInput> {
        for session in store.sessions_for_project(project) {
            if self
                .sessions
                .get(&session.id)
                .is_some_and(|owner| owner != project)
            {
                return Err("Session identity is already registered to another Project".into());
            }
            if self
                .pending_sessions
                .get(&session.id)
                .is_some_and(|owner| owner != project)
            {
                return Err("Session identity is being persisted for another Project".into());
            }
            for turn in store.turns_for_session(&session.id) {
                if self
                    .turns
                    .get(&turn.id)
                    .is_some_and(|owner| owner != project)
                {
                    return Err("Turn identity is already registered to another Project".into());
                }
                if self
                    .pending_turns
                    .get(&turn.id)
                    .is_some_and(|owner| owner != project)
                {
                    return Err("Turn identity is being persisted for another Project".into());
                }
            }
        }
        Ok(())
    }
    fn reserve(
        &mut self,
        project: &ProjectId,
        store: &SessionStore,
    ) -> Result<(Vec<SessionId>, Vec<sdable_core::session::TurnId>), ErrorInput> {
        self.check(project, store)?;
        let mut sessions = Vec::new();
        let mut turns = Vec::new();
        for session in store.sessions_for_project(project) {
            sessions.push(session.id.clone());
            self.pending_sessions
                .insert(session.id.clone(), project.clone());
            for turn in store.turns_for_session(&session.id) {
                turns.push(turn.id.clone());
                self.pending_turns.insert(turn.id, project.clone());
            }
        }
        Ok((sessions, turns))
    }
    fn replace(&mut self, project: &ProjectId, store: &SessionStore) {
        self.remove(project);
        for session in store.sessions_for_project(project) {
            for turn in store.turns_for_session(&session.id) {
                self.turn_sessions
                    .insert(turn.id.clone(), session.id.clone());
                self.turns.insert(turn.id, project.clone());
            }
            self.sessions.insert(session.id, project.clone());
        }
    }
    fn remove(&mut self, project: &ProjectId) {
        self.sessions.retain(|_, owner| owner != project);
        self.turns.retain(|_, owner| owner != project);
        self.turn_sessions
            .retain(|id, _| self.turns.contains_key(id));
    }
    fn apply_delta(&mut self, project: &ProjectId, before: &SessionStore, next: &SessionStore) {
        for session in before.sessions_for_project(project) {
            if next.session(&session.id).is_none() {
                self.sessions.remove(&session.id);
            }
            for turn in before.turns_for_session(&session.id) {
                if next.turn(&turn.id).is_none() {
                    self.turns.remove(&turn.id);
                    self.turn_sessions.remove(&turn.id);
                }
            }
        }
        for session in next.sessions_for_project(project) {
            self.sessions.insert(session.id.clone(), project.clone());
            for turn in next.turns_for_session(&session.id) {
                self.turns.insert(turn.id.clone(), project.clone());
                self.turn_sessions.insert(turn.id, session.id.clone());
            }
        }
    }
}

struct OwnerReservation {
    owners: Arc<parking_lot::Mutex<SessionOwners>>,
    project: ProjectId,
    sessions: Vec<SessionId>,
    turns: Vec<sdable_core::session::TurnId>,
}
impl OwnerReservation {
    fn new(
        owners: &Arc<parking_lot::Mutex<SessionOwners>>,
        project: &ProjectId,
        store: &SessionStore,
    ) -> Result<Self, ErrorInput> {
        let (sessions, turns) = owners.lock().reserve(project, store)?;
        Ok(Self {
            owners: Arc::clone(owners),
            project: project.clone(),
            sessions,
            turns,
        })
    }
    fn commit(self, before: &SessionStore, store: &SessionStore) {
        self.owners.lock().apply_delta(&self.project, before, store);
    }
}
impl Drop for OwnerReservation {
    fn drop(&mut self) {
        let mut owners = self.owners.lock();
        for id in &self.sessions {
            owners.pending_sessions.remove(id);
        }
        for id in &self.turns {
            owners.pending_turns.remove(id);
        }
    }
}

pub(crate) struct SessionStoreGuard {
    entry: ProjectGuard<ProjectSessionStore>,
    store: SessionStore,
    project: ProjectId,
    write_scope: sdable_core::session::SessionWriteScope,
    owners: Arc<parking_lot::Mutex<SessionOwners>>,
    turn_notifications: Arc<super::turn_notifications::TurnNotifications>,
    state_notifications: Arc<super::state_notifications::StateNotifications>,
}
impl Deref for SessionStoreGuard {
    type Target = SessionStore;
    fn deref(&self) -> &SessionStore {
        &self.store
    }
}
impl SessionStoreGuard {
    pub(crate) fn adopt_receipt(
        &mut self,
        receipt: sdable_core::authority::CommittedTurnReceipt,
    ) -> Result<Vec<sdable_core::action::ActionExecution>, ErrorInput> {
        let changed = receipt.adopt(&mut self.store).map_err(ErrorInput::source)?;
        self.write_scope
            .adopt(&mut self.store)
            .map_err(ErrorInput::source)?;
        Ok(changed)
    }

    #[cfg(test)]
    pub(crate) fn read_navigation(
        &self,
        ids: &[sdable_core::authority::ChangeId],
    ) -> Result<SessionStore, ErrorInput> {
        SessionStore::read_project_scope_owned(
            &self.entry.path,
            &self.project,
            &SessionReadScope::Navigation(ids.to_vec()),
        )
        .map_err(owner_read_failure)
    }

    pub(crate) fn continuation(
        &self,
    ) -> Result<crate::control_plane::project_handle::ProjectContinuation, ErrorInput> {
        self.entry.continuation()
    }
    pub fn project_id(&self) -> &ProjectId {
        &self.project
    }
    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.entry.path
    }
    pub fn persist(&mut self, next: SessionStore) -> Result<(), ErrorInput> {
        self.persist_delta(next, false)
    }
    pub(super) fn history_boundary(
        &self,
        session: &SessionId,
    ) -> Result<sdable_core::session::HistoryWindow, ErrorInput> {
        SessionStore::read_history_window(&self.entry.path, &self.project, session, None, 0)
            .map_err(owner_read_failure)
    }
    pub(crate) fn mark_read(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
        read_through_sequence: Option<u64>,
    ) -> Result<AgentSession, ErrorInput> {
        let mut next = self.store.clone();
        let session = next
            .mark_read(
                session_id,
                command_id,
                expected_revision,
                read_through_sequence,
            )
            .map_err(ErrorInput::source)?;
        match self.persist_delta(next, true) {
            Ok(()) => Ok(session),
            Err(error)
                if error
                    .find_source::<sdable_core::session::SessionError>()
                    .is_some_and(|error| error.is_project_begin_busy()) =>
            {
                self.session(session_id).ok_or_else(|| {
                    ErrorInput::source(sdable_core::session::SessionError::SessionNotFound(
                        session_id.clone(),
                    ))
                })
            }
            Err(error) => Err(error),
        }
    }
    fn persist_delta(
        &mut self,
        mut next: SessionStore,
        read_marker: bool,
    ) -> Result<(), ErrorInput> {
        let project = self.project.clone();
        let reservation = OwnerReservation::new(&self.owners, &project, &next)?;
        #[cfg(test)]
        if FAIL_TURN_PERSIST.with(|fault| {
            let mut fault = fault.borrow_mut();
            let matches = fault.as_ref().is_some_and(|id| {
                self.turn(id).is_some_and(|turn| {
                    turn.status != sdable_core::session::AgentTurnStatus::Cancelling
                }) && next.turn(id).is_some_and(|turn| {
                    turn.status == sdable_core::session::AgentTurnStatus::Cancelling
                })
            });
            if matches {
                drop(fault.take());
            }
            matches
        }) {
            return Err("injected parent turn persistence failure".into());
        }
        let started = std::time::Instant::now();
        let mut busy = false;
        let result = self
            .write_scope
            .persist(&self.store, &mut next, read_marker, &mut busy);
        let outcome = match &result {
            Ok(()) => "committed",
            Err(error) if error.is_project_begin_busy() => "beginBusyExhausted",
            Err(_) => "failed",
        };
        crate::runtime_log::storage_timing::session_write(
            project.as_str(),
            started.elapsed(),
            outcome,
            busy,
        );
        result.map_err(ErrorInput::source)?;
        let previous = std::mem::replace(&mut self.store, next);
        reservation.commit(&previous, &self.store);
        self.state_notifications
            .publish_human_gate_changes(&self.project, &mut self.store);
        super::activity_notifications::publish_activity_changes(
            &self.state_notifications,
            &self.project,
            &previous,
            &self.store,
        );
        self.turn_notifications
            .publish_changes(&project, &previous, &self.store);
        Ok(())
    }
    pub(crate) fn adopt_committed(&mut self, mut next: SessionStore) -> Result<(), ErrorInput> {
        let reservation = OwnerReservation::new(&self.owners, &self.project, &next)?;
        self.write_scope
            .adopt(&mut next)
            .map_err(ErrorInput::source)?;
        let previous = std::mem::replace(&mut self.store, next);
        reservation.commit(&previous, &self.store);
        self.state_notifications
            .publish_human_gate_changes(&self.project, &mut self.store);
        super::activity_notifications::publish_activity_changes(
            &self.state_notifications,
            &self.project,
            &previous,
            &self.store,
        );
        self.turn_notifications
            .publish_changes(&self.project, &previous, &self.store);
        Ok(())
    }
}
impl SessionController {
    pub(crate) fn admit_project_continuation(
        &self,
        project: &ProjectId,
    ) -> Result<
        (
            crate::control_plane::project_handle::ProjectContinuation,
            PathBuf,
        ),
        ErrorInput,
    > {
        let handle = self.project_handle(project)?;
        let guard = handle.lock()?;
        Ok((guard.continuation()?, guard.path.clone()))
    }
    pub(crate) fn lock_continuation_scope(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let handle = self.project_handle(project)?;
        let entry = handle.lock_continuation(permit)?;
        let (store, write_scope) = entry.turns.read_scope(scope).map_err(owner_read_failure)?;
        Ok(SessionStoreGuard {
            entry,
            store,
            project: project.clone(),
            write_scope,
            owners: Arc::clone(&self.owners),
            turn_notifications: Arc::clone(&self.turn_notifications),
            state_notifications: Arc::clone(&self.state_notifications),
        })
    }
    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        self.register_with_lifecycle(
            project,
            path,
            crate::control_plane::project_handle::ProjectLifecycle::active_for_test(),
        )
    }
    pub(crate) fn register_project_with_lifecycle(
        &self,
        project: &sdable_core::Project,
        lease: &Arc<sdable_core::managed_storage::WriterLease>,
        lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let turns = self.turn_authority.register_project(project, lease)?;
        self.register_store(&project.id, turns, lifecycle)
    }

    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        path: PathBuf,
        lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let turns = self.turn_authority.register_fixture(&path, project)?;
        self.register_store(project, turns, lifecycle)
    }

    fn register_store(
        &self,
        project: &ProjectId,
        turns: sdable_core::session::TurnProjectRegistration,
        lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let path = turns.database_path().to_path_buf();
        let (mut store, mut write_scope) = turns.read_restart()?;
        let previous = store.clone();
        let mut changed = sdable_core::session::recover_non_turn_after_restart(&mut store)
            .map_err(ErrorInput::source)?;
        for turn_id in store.nonterminal_turn_ids() {
            self.turn_authority
                .apply(
                    &mut store,
                    TurnLifecycleCommand::HostLossRecovery {
                        turn_id,
                        diagnostic: None,
                        finished_at_ms: now_ms(),
                    },
                )
                .map_err(ErrorInput::source)?;
            changed = true;
        }
        if changed {
            write_scope
                .persist(&previous, &mut store, false, &mut false)
                .map_err(ErrorInput::source)?;
        }
        let mut stores = self
            .stores
            .lock()
            .map_err(|_| "Session registry lock poisoned")?;
        if stores.contains_key(project) {
            return Err("Project Session store is already registered".into());
        }
        let mut owners = self.owners.lock();
        owners.check(project, &store)?;
        owners.replace(project, &store);
        self.state_notifications.seed_human_gates(project, &store);
        let channels = SessionChannels {
            writer: ProjectHandle::with_lifecycle(
                project,
                ProjectSessionStore {
                    path: path.clone(),
                    turns: turns.clone(),
                },
                lifecycle.clone(),
            ),
            reader: ProjectHandle::with_lifecycle(
                project,
                ProjectSessionStore { path, turns },
                lifecycle,
            ),
        };
        stores.insert(project.clone(), channels);
        Ok(())
    }
    pub fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        self.unregister_project_store(project, None)
    }

    pub(crate) fn retire_stopped_project_store(
        &self,
        project: &ProjectId,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        self.unregister_project_store(project, Some(lifecycle))
    }

    fn unregister_project_store(
        &self,
        project: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session turn lock poisoned")?;
        if turns.values().any(|turn| &turn.project_id == project) {
            return Err("Project Session work must be drained before removal".into());
        }
        drop(turns);
        let handle = self
            .stores
            .lock()
            .map_err(|_| "Session registry lock poisoned")?
            .get(project)
            .cloned();
        if let Some(handle) = handle {
            if let Some(lifecycle) = recovery {
                handle.reader.check_recovery(lifecycle)?;
            }
            handle.reader.close();
            handle.writer.close();
            let mut stores = self
                .stores
                .lock()
                .map_err(|_| "Session registry lock poisoned")?;
            if stores
                .get(project)
                .is_some_and(|current| current.writer.same(&handle.writer))
            {
                stores.remove(project);
                let mut owners = self.owners.lock();
                self.history.forget_project_sessions(
                    owners
                        .sessions
                        .iter()
                        .filter_map(|(session, owner)| (owner == project).then_some(session)),
                )?;
                owners.remove(project);
                drop(owners);
                self.state_notifications.remove_human_gates(project);
            }
        }
        Ok(())
    }
    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn lock(&self, project: &ProjectId) -> Result<SessionStoreGuard, ErrorInput> {
        self.lock_writer_scope(project, &SessionReadScope::Project)
    }
    pub(super) fn project_stop_candidate_ids_with_recovery(
        &self,
        project: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<Vec<SessionId>, ErrorInput> {
        let handle = self.reader_handle(project)?;
        let entry = match recovery {
            Some(recovery) => handle.lock_recovery(recovery)?,
            None => handle.lock()?,
        };
        SessionStore::project_stop_candidate_ids_owned(&entry.path, project)
            .map_err(owner_read_failure)
    }
    #[cfg(test)]
    pub(crate) fn lock_change_summaries(
        &self,
        project: &ProjectId,
        ids: &[sdable_core::authority::ChangeId],
    ) -> Result<SessionStoreGuard, ErrorInput> {
        self.lock_scope(project, &SessionReadScope::ChangeSummaries(ids.to_vec()))
    }
    fn lock_scope(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        self.lock_writer_scope(project, scope)
    }
    fn lock_writer_scope(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let handle = self.project_handle(project)?;
        let entry = handle.lock()?;
        let (store, write_scope) = entry.turns.read_scope(scope).map_err(owner_read_failure)?;
        Ok(SessionStoreGuard {
            entry,
            store,
            project: project.clone(),
            write_scope,
            owners: Arc::clone(&self.owners),
            turn_notifications: Arc::clone(&self.turn_notifications),
            state_notifications: Arc::clone(&self.state_notifications),
        })
    }
    pub(crate) fn read_scope_with_recovery(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<SessionStore, ErrorInput> {
        let handle = self.reader_handle(project)?;
        let entry = match recovery {
            Some(recovery) => handle.lock_recovery(recovery)?,
            None => handle.lock()?,
        };
        SessionStore::read_project_scope_owned(&entry.path, project, scope)
            .map_err(owner_read_failure)
    }
    pub(crate) fn lock_writer_scope_with_recovery(
        &self,
        project: &ProjectId,
        scope: &SessionReadScope,
        recovery: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let handle = self.project_handle(project)?;
        let entry = handle.lock_recovery(recovery)?;
        let (store, write_scope) = entry.turns.read_scope(scope).map_err(owner_read_failure)?;
        Ok(SessionStoreGuard {
            entry,
            store,
            project: project.clone(),
            write_scope,
            owners: Arc::clone(&self.owners),
            turn_notifications: Arc::clone(&self.turn_notifications),
            state_notifications: Arc::clone(&self.state_notifications),
        })
    }
    pub(crate) fn project_store_registered(&self, project: &ProjectId) -> bool {
        self.stores
            .lock()
            .map(|stores| stores.contains_key(project))
            .unwrap_or(false)
    }

    pub(crate) fn project_handle(
        &self,
        project: &ProjectId,
    ) -> Result<ProjectHandle<ProjectSessionStore>, ErrorInput> {
        self.stores
            .lock()
            .map_err(|_| "Session registry lock poisoned")?
            .get(project)
            .map(|channels| channels.writer.clone())
            .ok_or_else(|| {
                sdable_core::error::ErrorInput::message(format!(
                    "Project Session store is unavailable: {}",
                    project.as_str()
                ))
            })
    }
    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn lock_session(
        &self,
        session: &SessionId,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let owner = self
            .owners
            .lock()
            .sessions
            .get(session)
            .cloned()
            .ok_or_else(|| {
                sdable_core::error::ErrorInput::message(format!(
                    "Session is unavailable: {}",
                    session.as_str()
                ))
            })?;
        let guard = self.lock_writer_scope(&owner, &SessionReadScope::Session(session.clone()))?;
        Self::validate_session_route(&guard, session, &owner)?;
        Ok(guard)
    }
    #[cfg(test)]
    pub(crate) fn lock_turn(
        &self,
        turn: &sdable_core::session::TurnId,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let (owner, scope) = self.turn_session_scope(turn)?;
        let guard = self.lock_scope(&owner, &scope)?;
        Self::validate_turn_route(&guard, turn)?;
        Ok(guard)
    }
    fn turn_session_scope(
        &self,
        turn: &sdable_core::session::TurnId,
    ) -> Result<(ProjectId, SessionReadScope), ErrorInput> {
        let owner = self
            .owners
            .lock()
            .turns
            .get(turn)
            .cloned()
            .ok_or_else(|| format!("Turn is unavailable: {}", turn.as_str()))
            .map_err(sdable_core::error::ErrorInput::message)?;
        let session = self
            .owners
            .lock()
            .turn_sessions
            .get(turn)
            .cloned()
            .ok_or("Turn routing identity is stale")?;
        Ok((owner, SessionReadScope::Session(session)))
    }
    fn validate_turn_route(
        store: &SessionStore,
        turn: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput> {
        if store.turn(turn).is_none() {
            return Err("Turn routing identity is stale".into());
        }
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn lock_change(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        self.lock_scope(project, &SessionReadScope::Change(change.clone()))
    }
    #[cfg(test)]
    pub(crate) fn lock_family(&self, session: &SessionId) -> Result<SessionStoreGuard, ErrorInput> {
        let owner = self
            .owners
            .lock()
            .sessions
            .get(session)
            .cloned()
            .ok_or_else(|| format!("Session is unavailable: {}", session.as_str()))
            .map_err(sdable_core::error::ErrorInput::message)?;
        self.lock_scope(&owner, &SessionReadScope::Family(session.clone()))
    }
    #[cfg(test)]
    pub(crate) fn lock_read_marker(
        &self,
        session: &SessionId,
        command: &str,
    ) -> Result<SessionStoreGuard, ErrorInput> {
        let owner = self
            .owners
            .lock()
            .sessions
            .get(session)
            .cloned()
            .ok_or_else(|| format!("Session is unavailable: {}", session.as_str()))
            .map_err(sdable_core::error::ErrorInput::message)?;
        self.lock_scope(
            &owner,
            &SessionReadScope::ReadMarker {
                session: session.clone(),
                command: command.into(),
            },
        )
    }
    pub fn snapshot(&self, project: &ProjectId) -> Result<SessionStore, ErrorInput> {
        self.read(project)
    }
    pub fn all_snapshots(&self) -> Result<Vec<SessionStore>, ErrorInput> {
        self.handles()?
            .into_iter()
            .filter(|(_, handle)| handle.available_to_business())
            .map(|(project, handle)| {
                let entry = handle.lock()?;
                SessionStore::read_project_snapshot_owned(&entry.path, &project)
                    .map_err(owner_read_failure)
            })
            .collect()
    }
    pub fn store_path(&self, project: &ProjectId) -> Result<PathBuf, ErrorInput> {
        self.store_path_with_recovery(project, None)
    }
    pub(crate) fn store_path_with_recovery(
        &self,
        project: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<PathBuf, ErrorInput> {
        let handle = self.reader_handle(project)?;
        let entry = match recovery {
            Some(lifecycle) => handle.lock_recovery(lifecycle)?,
            None => handle.lock()?,
        };
        Ok(entry.path.clone())
    }
    pub(crate) fn store_path_continuation(
        &self,
        project: &ProjectId,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<PathBuf, ErrorInput> {
        Ok(self
            .reader_handle(project)?
            .lock_continuation(permit)?
            .path
            .clone())
    }
    pub fn peer_context(
        &self,
        current: &AgentSession,
    ) -> Result<sdable_core::session_context::PeerSessionContextSet, ErrorInput> {
        let handle = self.reader_handle(&current.project_id)?;
        let entry = handle.lock()?;
        SessionStore::read_peer_context_owned(&entry.path, current).map_err(owner_read_failure)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod termination_tests;

#[cfg(test)]
mod read_marker_tests;

mod reads;
