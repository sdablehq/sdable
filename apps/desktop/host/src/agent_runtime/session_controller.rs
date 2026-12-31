use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::TurnLifecycleCommand;

mod activity_notifications;
mod change_cleanup;
mod closing;
mod first_message;
mod history;
mod idle_reclamation;
mod native_observation;
mod part_categories;
pub(crate) use idle_reclamation::IdleSweepOutcome;
mod preview_takeover;
mod project_stop;
mod project_stores;
mod settlement;
pub(crate) use settlement::{
    SessionTurnSettlement, TurnCorrectionSettlement, TurnFailureSettlement, TurnOutputSettlement,
};
mod state_notifications;
mod turn_admission;
mod turn_notifications;
mod turn_work;
mod turn_workspace;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionTarget {
    pub plan_id: String,
    pub proposal_event_id: String,
    pub fingerprint: String,
}
pub(crate) use project_stores::SessionStoreGuard;
use project_stores::{SessionChannels, SessionOwners};
#[cfg(test)]
mod connector_publication_tests;
#[path = "capabilities/interaction.rs"]
mod interaction;
pub use interaction::{InteractionRequest, PermissionAttention};
#[path = "user_input.rs"]
pub(super) mod user_input;
pub use user_input::{UserInputArgs, UserInputResponse};
#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/agent_runtime/mcp_request_isolation_live_tests.rs"]
mod mcp_request_isolation_live_tests;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone)]
struct ActiveSessionTurn {
    project_id: ProjectId,
    adapter: String,
    continuation: crate::control_plane::project_handle::ProjectContinuation,
    session_id: SessionId,
    event_id: String,
    turn_id: sdable_core::session::TurnId,
    cancel: TurnCancellation,
    workspace: Option<PathBuf>,
    worker_count: Arc<AtomicUsize>,
}

// Revoking outstanding Steering handles must not wait for the worker to
// read its stop channel, for example while it is awaiting a native reply.
#[derive(Debug, Clone)]
struct TurnCancellation {
    sender: mpsc::Sender<()>,
    revoked: Arc<AtomicBool>,
}

impl TurnCancellation {
    fn send(&self, signal: ()) -> Result<(), mpsc::SendError<()>> {
        self.revoked.store(true, Ordering::Release);
        self.sender.send(signal)
    }
}

#[derive(Debug, Clone)]
pub enum AgentConnectionAttemptState {
    Connecting,
    Failed(ErrorInput),
}

pub(crate) struct ConnectorMaintenance {
    controller: Arc<SessionController>,
    adapter: String,
}

impl Drop for ConnectorMaintenance {
    fn drop(&mut self) {
        self.controller
            .runtime
            .owners
            .end_connector_maintenance(&self.adapter);
    }
}

pub(crate) struct TargetLogin {
    controller: Arc<SessionController>,
    adapter: String,
}

impl Drop for TargetLogin {
    fn drop(&mut self) {
        self.controller.runtime.end_target_login(&self.adapter);
    }
}

pub struct SessionTurnGuard {
    admitted_snapshot: Option<sdable_core::session::SessionStore>,
    controller: Arc<SessionController>,
    key: String,
    session_id: String,
    project_id: ProjectId,
    continuation: crate::control_plane::project_handle::ProjectContinuation,
    turn_id: sdable_core::session::TurnId,
    started_at_ms: u64,
    terminal: bool,
    interruption_reason: Option<String>,
    dispatch_started: Arc<AtomicBool>,
    worker_count: Arc<AtomicUsize>,
}

impl Drop for SessionTurnGuard {
    fn drop(&mut self) {
        if !self.terminal && self.worker_count.load(Ordering::SeqCst) == 0 {
            let reason = self.interruption_reason.take();
            let queue_paused = reason.is_none();
            let settled = self.settle_host_loss(reason);
            if settled.is_ok() {
                self.controller.publish_interactions_for_turn(
                    &SessionId::from(self.session_id.clone()),
                    &self.turn_id.clone(),
                );
            }
            if queue_paused {
                self.controller
                    .notify_queue_change_by_id(&SessionId::from(self.session_id.clone()));
            }
        }
        self.continuation.revoke();
        let released = self
            .controller
            .active_turns
            .lock()
            .ok()
            .and_then(|mut turns| {
                if let Some(turn) = turns.get(&self.key)
                    && turn.turn_id == self.turn_id
                {
                    // A worker can outlive the controller's Turn guard.
                    turn.cancel.revoked.store(true, Ordering::Release);
                    turns.remove(&self.key)
                } else {
                    None
                }
            })
            .is_some();
        self.controller
            .cancel_interactions_for_turn(&self.session_id, self.turn_id.as_str());
        self.controller.leave_history_turn(&self.session_id);
        self.controller.turn_changed.notify_all();
        if released {
            self.controller.turn_released_async.notify_waiters();
            self.controller
                .turn_notifications
                .publish_release(&SessionId::from(self.session_id.clone()), &self.turn_id);
        }
    }
}

impl SessionTurnGuard {
    pub(crate) fn with_live_admission<T>(
        &self,
        publish: impl FnOnce() -> T,
    ) -> Result<T, ErrorInput> {
        let turns = self
            .controller
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        if !turns
            .get(&self.key)
            .is_some_and(|turn| turn.turn_id == self.turn_id)
            || !self.continuation.is_active()
        {
            return Err("Agent Turn is no longer active".into());
        }
        Ok(publish())
    }

    pub(crate) fn take_admitted_snapshot(&mut self) -> Option<sdable_core::session::SessionStore> {
        self.admitted_snapshot.take()
    }

    pub fn started_at_ms(&self) -> u64 {
        self.started_at_ms
    }

    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub fn mark_running(&self) -> Result<(), ErrorInput> {
        self.apply_command(TurnLifecycleCommand::Running {
            turn_id: self.turn_id.clone(),
        })
        .map(|_| ())
    }

    pub fn bind_turn_receipt(&self, action_id: String) -> Result<(), ErrorInput> {
        self.receipt_binding()(action_id)
    }

    pub(crate) fn receipt_binding(
        &self,
    ) -> impl FnOnce(String) -> Result<(), ErrorInput> + Send + 'static {
        let controller = Arc::clone(&self.controller);
        let turn_id = self.turn_id.clone();
        let project_id = self.project_id.clone();
        let continuation = self.continuation.clone();
        move |action_id| {
            controller.mutate_turn_continuation(&project_id, &turn_id, &continuation, |store| {
                store.bind_turn_receipt(&turn_id, action_id)
            })
        }
    }

    pub fn turn_id(&self) -> &sdable_core::session::TurnId {
        &self.turn_id
    }

    fn mark_terminal_persisted(&mut self) {
        self.terminal = true;
        self.controller.publish_interactions_for_turn(
            &SessionId::from(self.session_id.clone()),
            &self.turn_id.clone(),
        );
    }

    #[cfg(any(test, feature = "definition-command-test-support"))]
    pub(crate) fn mark_terminal_persisted_for_test(&mut self) {
        self.mark_terminal_persisted();
    }

    pub fn mark_unknown(&mut self, error: String) -> Result<(), ErrorInput> {
        self.mark_unknown_command(error)
    }

    pub(crate) fn retain_interruption(&mut self, reason: String) {
        self.interruption_reason.get_or_insert(reason);
    }

    pub(crate) fn dispatch_started_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.dispatch_started)
    }

    pub(crate) fn observe_interruption(
        &mut self,
        error: &mut sdable_core::error::ScopedError,
    ) -> Result<(), ErrorInput> {
        self.retain_interruption(error.technical_detail.clone());
        if self.dispatch_started.load(Ordering::SeqCst) {
            self.mark_unknown_command(error.technical_detail.clone())
        } else {
            self.mark_not_dispatched_command(error.technical_detail.clone())
        }
    }

    pub fn mark_settling(&self) -> Result<(), ErrorInput> {
        self.apply_command(TurnLifecycleCommand::Settling {
            turn_id: self.turn_id.clone(),
        })
        .map(|_| ())
    }

    pub fn cancellation_requested(&self) -> Result<bool, ErrorInput> {
        self.controller
            .read_continuation_scope(
                &self.project_id,
                &sdable_core::session::SessionReadScope::Turn(self.turn_id.clone()),
                self.continuation(),
            )?
            .turn(&self.turn_id)
            .map(|turn| turn.status == sdable_core::session::AgentTurnStatus::Cancelling)
            .ok_or_else(|| "Agent Turn disappeared".into())
    }

    pub(crate) fn project_id(&self) -> &ProjectId {
        &self.project_id
    }
    pub(crate) fn continuation(
        &self,
    ) -> &crate::control_plane::project_handle::ProjectContinuation {
        &self.continuation
    }
}

pub struct SessionController {
    turn_authority: sdable_core::session::SessionTurnAuthority,
    stores: Mutex<BTreeMap<ProjectId, SessionChannels>>,
    owners: Arc<parking_lot::Mutex<SessionOwners>>,
    pub(super) runtime: AgentRuntimeSupervisor,
    pub(super) connection_attempts: Mutex<BTreeMap<String, AgentConnectionAttemptState>>,
    active_turns: Mutex<BTreeMap<String, ActiveSessionTurn>>,
    first_messages: first_message::FirstMessages,
    turn_changed: std::sync::Condvar,
    turn_released_async: tokio::sync::Notify,
    permission_sequence: AtomicU64,
    pending_interactions: Mutex<BTreeMap<String, interaction::PendingInteraction>>,
    history: history::HistoryCache,
    turn_notifications: Arc<turn_notifications::TurnNotifications>,
    state_notifications: Arc<state_notifications::StateNotifications>,
}

impl Default for SessionController {
    fn default() -> Self {
        Self {
            turn_authority: Default::default(),
            stores: Mutex::new(BTreeMap::new()),
            owners: Arc::new(parking_lot::Mutex::new(SessionOwners::default())),
            runtime: AgentRuntimeSupervisor::default(),
            connection_attempts: Mutex::new(BTreeMap::new()),
            active_turns: Mutex::new(BTreeMap::new()),
            first_messages: Default::default(),
            turn_changed: std::sync::Condvar::new(),
            turn_released_async: tokio::sync::Notify::new(),
            permission_sequence: AtomicU64::new(1),
            pending_interactions: Mutex::new(BTreeMap::new()),
            history: history::HistoryCache::default(),
            turn_notifications: Arc::default(),
            state_notifications: Arc::default(),
        }
    }
}

impl SessionController {
    pub(crate) fn resource_roots(
        &self,
    ) -> Result<Vec<(String, Option<(String, String)>, u32, Option<i64>)>, ErrorInput> {
        let roots = self.runtime.owners.observation_roots()?;
        let owners = self.owners.lock();
        Ok(roots
            .into_iter()
            .map(|(generation, session, pid, start)| {
                let bound = session.and_then(|id| {
                    owners
                        .session_project(&SessionId::from(id.clone()))
                        .map(|p| (p.as_str().to_owned(), id))
                });
                (generation, bound, pid, start)
            })
            .collect())
    }

    fn mutate_turn_continuation<F>(
        &self,
        project: &ProjectId,
        turn: &sdable_core::session::TurnId,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
        mutate: F,
    ) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        self.with_scope_continuation_owned(
            project,
            &sdable_core::session::SessionReadScope::Turn(turn.clone()),
            permit,
            |store| {
                let mut next = store.clone();
                mutate(&mut next).map_err(ErrorInput::source)?;
                store.persist(next)
            },
        )
    }
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_active_turn(&self, session_id: &str) -> bool {
        self.active_turns.lock().is_ok_and(|turns| {
            turns
                .values()
                .any(|turn| turn.session_id.as_str() == session_id)
        })
    }

    pub fn inspect_session_turn<T>(
        &self,
        session_id: &SessionId,
        inspect: impl FnOnce(
            &SessionStore,
            Option<&sdable_core::session::TurnId>,
        ) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let mut matching = turns.values().filter(|turn| turn.session_id == *session_id);
        let turn = matching.next();
        if matching.next().is_some() {
            return Err("Session Controller has multiple active Turns for one Session".into());
        }
        let sessions = self.read_session(session_id)?;
        inspect(&sessions, turn.map(|turn| &turn.turn_id))
    }

    pub(crate) fn inspect_project_session_turn<T>(
        &self,
        project: &ProjectId,
        session_id: &SessionId,
        inspect: impl FnOnce(
            &SessionStore,
            Option<&sdable_core::session::TurnId>,
        ) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let mut matching = turns.values().filter(|turn| turn.session_id == *session_id);
        let turn = matching.next();
        if matching.next().is_some() {
            return Err("Session Controller has multiple active Turns for one Session".into());
        }
        let sessions =
            self.read_scope(project, &sdable_core::session::SessionReadScope::Project)?;
        inspect(&sessions, turn.map(|turn| &turn.turn_id))
    }

    pub fn wait_for_session_turn_change(&self, timeout: Duration) -> Result<bool, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let (_turns, outcome) = self
            .turn_changed
            .wait_timeout(turns, timeout)
            .map_err(|_| "Session Controller turn lock poisoned")?;
        Ok(!outcome.timed_out())
    }

    pub(crate) fn wake_session_turn_waits(&self) {
        self.turn_changed.notify_all();
    }

    pub fn has_active_adapter_turn(&self, adapter: &str) -> Result<bool, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        Ok(turns.values().any(|turn| {
            self.read_session(&turn.session_id)
                .ok()
                .and_then(|store| store.session(&turn.session_id))
                .is_some_and(|session| session.adapter == adapter)
        }))
    }

    pub fn with_idle_adapter<T>(
        &self,
        adapter: &str,
        action: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_idle_adapters(&[adapter.to_owned()], action)
    }

    pub(crate) fn with_idle_adapters<T>(
        &self,
        adapters: &[String],
        action: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        if !adapters.is_empty()
            && turns.values().any(|turn| {
                self.read_session(&turn.session_id)
                    .ok()
                    .and_then(|store| store.session(&turn.session_id))
                    .is_none_or(|session| adapters.contains(&session.adapter))
            })
        {
            return Err(
                "Stop the Agent's running task before changing its runtime or authentication"
                    .into(),
            );
        }
        let result = action();
        drop(turns);
        result
    }

    pub fn with_idle_connector<T>(
        &self,
        adapter: &str,
        publish: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_idle_connector_inputs(adapter, || Ok(()), |_| publish())
    }

    pub(crate) fn with_idle_connector_inputs<I, T>(
        &self,
        adapter: &str,
        inputs: impl FnOnce() -> Result<I, ErrorInput>,
        publish: impl FnOnce(I) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_idle_adapter(adapter, || {
            let inputs = inputs()?;
            self.runtime
                .with_unoccupied_connector(adapter, || publish(inputs))
        })
    }

    #[cfg(debug_assertions)]
    pub(crate) fn active_turn_diagnostics(&self) -> Result<Vec<serde_json::Value>, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        Ok(turns.values().map(|turn| serde_json::json!({
            "projectId": turn.project_id, "sessionId": turn.session_id, "turnId": turn.turn_id
        })).collect())
    }

    pub fn active_turn_count(&self) -> usize {
        self.active_turns
            .lock()
            .map(|turns| turns.len())
            .unwrap_or(usize::MAX)
    }

    pub fn active_turn_sessions(&self) -> Result<Vec<(ProjectId, SessionId)>, ErrorInput> {
        self.active_turns
            .lock()
            .map_err(|_| ErrorInput::from("active turn lock poisoned"))
            .map(|turns| {
                turns
                    .values()
                    .map(|turn| (turn.project_id.clone(), turn.session_id.clone()))
                    .collect()
            })
    }

    pub(crate) fn active_turn_identity_keys(&self) -> Result<Vec<String>, ErrorInput> {
        self.active_turns
            .lock()
            .map_err(|_| ErrorInput::from("active turn lock poisoned"))
            .map(|turns| {
                turns
                    .values()
                    .map(|turn| {
                        format!(
                            "{}:{}:{}",
                            turn.project_id.as_str(),
                            turn.session_id.as_str(),
                            turn.turn_id.as_str()
                        )
                    })
                    .collect()
            })
    }

    pub fn cancel_turn(&self, session_or_stream_id: &str) -> Result<(), ErrorInput> {
        self.cancel_family_for_stop(session_or_stream_id, project_stop::StopAccess::Business)
    }

    pub fn cancel_exact_subagent_turn(
        &self,
        child_id: &SessionId,
        target_turn_id: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput> {
        let mut matched_live = false;
        self.mutate_family(child_id, |store| {
            let child = store.session(child_id).ok_or_else(|| {
                sdable_core::session::SessionError::SessionNotFound(child_id.clone())
            })?;
            if child.parent_session_id.is_none() {
                return Err(sdable_core::session::SessionError::InvalidSessionTransition);
            }
            if let Some(turn) = store.turn(target_turn_id) {
                if turn.session_id != *child_id {
                    return Err(sdable_core::session::SessionError::InvalidSessionTransition);
                }
                if !turn.status.is_terminal() {
                    self.turn_authority.apply(
                        store,
                        TurnLifecycleCommand::Cancelling {
                            turn_id: target_turn_id.clone(),
                        },
                    )?;
                    store.pause_message_queue(child_id, None);
                    matched_live = true;
                }
            } else if store.pending_delegated_followup_turn(child_id).as_ref()
                == Some(target_turn_id)
            {
                store.release_delegated_followup(
                    child_id,
                    target_turn_id,
                    "Subagent stopped before follow-up dispatch".into(),
                )?;
                store.pause_message_queue(child_id, None);
            } else if store.turns_for_session(child_id).is_empty()
                && target_turn_id.as_str() == format!("subagent:{}:initial", child_id.as_str())
            {
                store.mark_delegation_start_failed(
                    child_id,
                    "Subagent stopped before initial dispatch".into(),
                )?;
                store.pause_message_queue(child_id, None);
            }
            Ok(())
        })?;
        self.notify_queue_change_by_id(child_id);
        if matched_live {
            self.cancel_interactions_for_session(child_id.as_str());
            let turns = self
                .active_turns
                .lock()
                .map_err(|_| "Session Controller turn lock poisoned")?;
            if let Some(turn) = turns
                .values()
                .find(|turn| turn.session_id == *child_id && turn.turn_id == *target_turn_id)
            {
                let _ = turn.cancel.send(());
            }
        }
        Ok(())
    }

    pub(crate) async fn wait_for_project_turn_releases(&self, project: &ProjectId) {
        loop {
            let released = self.turn_released_async.notified();
            if !self.has_project_turns(project) {
                return;
            }
            released.await;
        }
    }

    pub fn has_project_turns(&self, project_id: &ProjectId) -> bool {
        match self.active_turns.lock() {
            Ok(turns) => turns.values().any(|turn| &turn.project_id == project_id),
            Err(_) => true,
        }
    }

    pub fn signal_sessions(&self, session_ids: &[SessionId]) -> Result<(), ErrorInput> {
        for session_id in session_ids {
            self.cancel_turn(session_id.as_str())?;
        }
        Ok(())
    }

    pub fn any_session_active(&self, session_ids: &[SessionId]) -> bool {
        match self.active_turns.lock() {
            Ok(turns) => turns
                .values()
                .any(|turn| session_ids.contains(&turn.session_id)),
            Err(_) => true,
        }
    }

    pub fn wait_for_sessions_inactive(
        &self,
        session_ids: &[SessionId],
        timeout: Duration,
    ) -> Result<bool, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let (turns, _) = self
            .turn_changed
            .wait_timeout_while(turns, timeout, |turns| {
                turns
                    .values()
                    .any(|turn| session_ids.contains(&turn.session_id))
            })
            .map_err(|_| "Session Controller turn wait lock poisoned")?;
        Ok(!turns
            .values()
            .any(|turn| session_ids.contains(&turn.session_id)))
    }

    fn mutate_family<F>(&self, session: &SessionId, mutate: F) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        self.with_family_owned(session, |store| {
            let mut next = store.clone();
            mutate(&mut next).map_err(ErrorInput::source)?;
            store.persist(next)
        })
    }

    fn mutate_turn_state<F>(
        &self,
        turn: &sdable_core::session::TurnId,
        mutate: F,
    ) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        self.with_turn_state_owned(turn, |store| {
            let mut next = store.clone();
            mutate(&mut next).map_err(ErrorInput::source)?;
            store.persist(next)
        })
    }

    #[cfg(test)]
    fn mutate_durable_turn<F>(&self, project: &ProjectId, mutate: F) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        self.with_scope_owned(
            project,
            &sdable_core::session::SessionReadScope::Project,
            |store| {
                let mut next = store.clone();
                mutate(&mut next).map_err(ErrorInput::source)?;
                store.persist(next)
            },
        )
    }

    pub fn prepare(
        &self,
        adapter: &str,
        executable: &Path,
        api_key: Option<&str>,
        node: Option<&Path>,
        agent_script: Option<&Path>,
        mcp_host_script: Option<&Path>,
        custom_agent: Option<&agents::CustomAgentDefinition>,
    ) -> Result<(), ErrorInput> {
        self.runtime.prepare(
            adapter,
            executable,
            api_key,
            node,
            agent_script,
            mcp_host_script,
            custom_agent,
        )
    }

    pub(crate) fn invalidate_if_generation(
        &self,
        adapter: &str,
        generation: u64,
        invalidate_catalog: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<bool, ErrorInput> {
        self.runtime.invalidate_if_generation(
            adapter,
            generation,
            || {
                if let Ok(mut attempts) = self.connection_attempts.lock() {
                    attempts.remove(adapter);
                }
            },
            invalidate_catalog,
        )
    }

    pub fn invalidate(&self, adapter: &str) {
        self.runtime.invalidate(adapter, || {
            if let Ok(mut attempts) = self.connection_attempts.lock() {
                attempts.remove(adapter);
            }
        });
    }
    pub fn is_connected(&self, adapter: &str) -> bool {
        self.runtime.is_connected(adapter)
    }

    pub(crate) fn commit_connector_artifact(
        &self,
        adapter: &str,
        artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
    ) -> Result<(), ErrorInput> {
        self.runtime
            .owners
            .commit_connector_artifact(adapter, artifact)
    }

    pub(crate) fn connector_occupancy(
        &self,
        adapter: &str,
    ) -> Result<crate::agent_runtime::ConnectorOccupancy, ErrorInput> {
        self.runtime.connector_occupancy(adapter)
    }

    pub(crate) fn connector_maintenance_active(&self, adapter: &str) -> bool {
        self.runtime.owners.connector_maintenance_active(adapter)
    }

    pub(crate) fn release_adapter_transport(
        &self,
        adapter: &str,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        self.runtime.release_adapter_transport(adapter, deadline)
    }

    pub(crate) fn begin_connector_maintenance(
        self: &Arc<Self>,
        adapter: &str,
    ) -> Result<ConnectorMaintenance, ErrorInput> {
        self.runtime.owners.begin_connector_maintenance(adapter)?;
        Ok(ConnectorMaintenance {
            controller: Arc::clone(self),
            adapter: adapter.to_owned(),
        })
    }

    pub(crate) fn begin_interactive_login(
        self: &Arc<Self>,
        adapter: &str,
        uses_installed_connector: bool,
    ) -> Result<Option<TargetLogin>, ErrorInput> {
        if !uses_installed_connector {
            return Ok(None);
        }
        self.runtime.begin_target_login(adapter)?;
        Ok(Some(TargetLogin {
            controller: Arc::clone(self),
            adapter: adapter.to_owned(),
        }))
    }
    pub fn advertised_auth_methods(
        &self,
        adapter: &str,
    ) -> Vec<crate::agent_runtime::AgentAdvertisedAuthMethod> {
        self.runtime.advertised_auth_methods(adapter)
    }
    pub fn begin_connection(&self, adapter: &str) {
        if let Ok(mut attempts) = self.connection_attempts.lock() {
            attempts.insert(adapter.to_string(), AgentConnectionAttemptState::Connecting);
        }
    }
    pub fn finish_connection(&self, adapter: &str, result: &Result<(), ErrorInput>) {
        if let Ok(mut attempts) = self.connection_attempts.lock() {
            match result {
                Ok(()) => {
                    attempts.remove(adapter);
                }
                Err(error) => {
                    attempts.insert(
                        adapter.to_string(),
                        AgentConnectionAttemptState::Failed(error.clone()),
                    );
                }
            }
        }
    }
    pub fn connection_attempt_state(&self, adapter: &str) -> Option<AgentConnectionAttemptState> {
        self.connection_attempts
            .lock()
            .ok()
            .and_then(|attempts| attempts.get(adapter).cloned())
    }
    pub fn drop_session(&self, session_id: &str) -> bool {
        self.runtime.drop_session(session_id)
    }
}
