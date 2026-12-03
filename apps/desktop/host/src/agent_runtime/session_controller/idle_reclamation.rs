use super::*;
use crate::agent_runtime::supervisor::IdleSessionClose;
use crate::agent_runtime::{acp_host::AcpSessionRuntimeSnapshot, acp_process::IdleCloseState};
use sdable_core::{
    error::{ErrorScope, ScopedError},
    session::{AgentSession, MessageQueue, QueueMessageState, SessionReadScope, SessionStatus},
};

#[derive(Default)]
pub(crate) struct IdleSweepOutcome {
    pub(crate) projects: BTreeSet<ProjectId>,
    pub(crate) failures: Vec<ScopedError>,
}

fn queue_uses_connection(queue: &MessageQueue) -> bool {
    queue.messages.iter().any(|message| match message.state {
        QueueMessageState::Dispatching
        | QueueMessageState::Steering
        | QueueMessageState::Uncertain => true,
        QueueMessageState::Pending => !queue.paused,
        QueueMessageState::Suspended
        | QueueMessageState::Dispatched
        | QueueMessageState::Removed => false,
    })
}

fn persistent_retention_reason(
    store: &SessionStore,
    session: &AgentSession,
) -> Result<Option<&'static str>, ErrorInput> {
    if session.provider_session_id.is_none() || session.provider_workspace.is_none() {
        return Ok(Some(
            "Original Provider identity or Workspace binding is unavailable",
        ));
    }
    if store.active_turn_for_session(&session.id).is_some() {
        return Ok(Some("An admitted Turn has not durably settled"));
    }
    let queue = store
        .message_queue(&session.id)
        .map_err(ErrorInput::message)?;
    if queue_uses_connection(&queue) {
        return Ok(Some(
            "An admitted message still needs dispatch or its original result owner",
        ));
    }
    if !queue.paused && store.pending_delegated_followup_turn(&session.id).is_some() {
        return Ok(Some("An admitted delegated message still needs dispatch"));
    }
    Ok(None)
}

fn runtime_retention_reason<'a>(
    session: &AgentSession,
    snapshot: &'a AcpSessionRuntimeSnapshot,
) -> Option<&'a str> {
    if session.provider_session_id != snapshot.provider_session_id
        || session.provider_workspace.as_deref().map(Path::new) != snapshot.cwd.as_deref()
    {
        Some("Current connection does not match the durable Provider identity and Workspace")
    } else if snapshot.restore.is_none() || !snapshot.safe_normal_close {
        snapshot.idle_retention_reason.as_deref().or(Some(
            "Current connection cannot prove safe original-identity restore after normal close",
        ))
    } else if snapshot.pending_provider_requests > 0
        || snapshot.native_permission_route_active
        || snapshot.active_tool_requests > 0
    {
        Some("Provider work, a native permission route, or a tool request is still in use")
    } else if !matches!(snapshot.close, IdleCloseState::Open) {
        Some("The original connection owner is already closing")
    } else {
        None
    }
}

impl SessionController {
    pub(crate) fn idle_close_pending(&self, session: &str) -> Result<bool, ErrorInput> {
        Ok(self
            .runtime
            .idle_closes()?
            .iter()
            .any(|close| close.session == session))
    }

    pub(crate) fn wait_for_idle_release(
        &self,
        session: &str,
        retry: bool,
    ) -> Result<(), ErrorInput> {
        for close in self.runtime.idle_closes()? {
            if close.session != session {
                continue;
            }
            let process = &close.server.process;
            if retry && matches!(process.idle_close_state()?, IdleCloseState::Failed(_)) {
                process.retry_idle_close()?;
            }
            let state = process.wait_idle_close(Instant::now() + Duration::from_secs(30))?;
            match state {
                IdleCloseState::ResourcesReleased => {
                    self.commit_idle_release(&close)?;
                }
                IdleCloseState::Failed(error) => return Err(error.into()),
                IdleCloseState::Open | IdleCloseState::Pending => {
                    let mut error = ErrorScope::named("agentTransportFailed").message("The original Session connection is still closing; retry after its remaining resources finish");
                    error.context =
                        json!({"sessionId":session,"instanceId":close.snapshot.instance_id});
                    return Err(error.into());
                }
            }
        }
        Ok(())
    }

    fn with_retained_idle_store(
        &self,
        close: &IdleSessionClose,
        write: impl FnOnce(&mut SessionStoreGuard, &SessionId) -> Result<ProjectId, ErrorInput>,
    ) -> Result<ProjectId, ErrorInput> {
        let _admission = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        if !self.runtime.retains_idle_close(close)? {
            return Ok(close.project.clone());
        }
        let id = SessionId::from(close.session.clone());
        self.with_scope_continuation_owned(
            &close.project,
            &SessionReadScope::Session(id.clone()),
            &close.continuation,
            |store| write(store, &id),
        )
    }

    fn commit_idle_release(&self, close: &IdleSessionClose) -> Result<ProjectId, ErrorInput> {
        let snapshot = &close.snapshot;
        self.with_retained_idle_store(close, |store, id| {
            let current = store
                .session(id)
                .ok_or("Session disappeared during idle release")?;
            if current.provider_session_id != snapshot.provider_session_id
                || current.provider_workspace.as_deref().map(Path::new) != snapshot.cwd.as_deref()
            {
                return Err("Idle release binding changed; original owner retained".into());
            }
            close.commit(&self.runtime.owners, || {
                let preserved_child_failure = store.has_child_start_failure(id);
                if current.status != SessionStatus::Archived
                    && (current.status != SessionStatus::Disconnected
                        || (current.last_error.is_some() && !preserved_child_failure))
                {
                    let mut next = store.clone();
                    next.record_connection(
                        id,
                        format!("idle-released:{}", snapshot.instance_id),
                        current.revision,
                        SessionStatus::Disconnected,
                        None,
                    )
                    .map_err(ErrorInput::source)?;
                    store.persist(next)?;
                }
                Ok(())
            })?;
            self.runtime.forget_idle_close(close)?;
            Ok(current.project_id)
        })
    }

    fn project_idle_diagnostic(&self, close: &IdleSessionClose) -> Result<ProjectId, ErrorInput> {
        let snapshot = &close.snapshot;
        self.with_retained_idle_store(close, |store, id| {
            let current = store
                .session(id)
                .ok_or("Session disappeared during idle failure projection")?;
            let server = &close.server;
            let error = match server.process.idle_close_state()? {
                IdleCloseState::Failed(error) => error,
                IdleCloseState::Pending => {
                    let Some((_, diagnostic, _)) = server.process.remaining_snapshot()? else {
                        return Ok(current.project_id);
                    };
                    diagnostic
                }
                IdleCloseState::Open | IdleCloseState::ResourcesReleased => {
                    return Ok(current.project_id);
                }
            };
            let detail = format!("[{}] {}", error.code.get(), error.technical_detail);
            if current.status != SessionStatus::Archived
                && current.provider_session_id == snapshot.provider_session_id
                && current.provider_workspace.as_deref().map(Path::new) == snapshot.cwd.as_deref()
                && current.last_error.as_ref() != Some(&detail)
            {
                let mut next = store.clone();
                next.record_connection(
                    id,
                    format!(
                        "idle-close-diagnostic:{}:{}",
                        snapshot.instance_id,
                        now_ms()
                    ),
                    current.revision,
                    current.status,
                    Some(detail),
                )
                .map_err(ErrorInput::source)?;
                store.persist(next)?;
            }
            Ok(current.project_id)
        })
    }

    pub(crate) fn sweep(&self) -> IdleSweepOutcome {
        self.sweep_at(Instant::now())
    }

    fn sweep_at(&self, now: Instant) -> IdleSweepOutcome {
        let mut outcome = IdleSweepOutcome::default();
        if let Err(error) = self.sweep_idle_sessions(&mut outcome, now) {
            outcome
                .failures
                .push(ErrorScope::named("agentTransportFailed").capture(error));
        }
        outcome
    }

    fn sweep_idle_sessions(
        &self,
        outcome: &mut IdleSweepOutcome,
        now: Instant,
    ) -> Result<(), ErrorInput> {
        for close in self.runtime.idle_closes()? {
            let result = (|| {
                match close.server.process.idle_close_state()? {
                    IdleCloseState::ResourcesReleased => {
                        outcome.projects.insert(self.commit_idle_release(&close)?);
                    }
                    IdleCloseState::Failed(mut error) => {
                        if let Err(secondary) = self
                            .project_idle_diagnostic(&close)
                            .map(|project| outcome.projects.insert(project))
                        {
                            error.handling_failed(
                                ErrorScope::named("agentTransportFailed").capture(secondary),
                            );
                            outcome.failures.push(error);
                        }
                    }
                    IdleCloseState::Pending => {
                        outcome
                            .projects
                            .insert(self.project_idle_diagnostic(&close)?);
                    }
                    IdleCloseState::Open => {}
                }
                Ok::<(), ErrorInput>(())
            })();
            if let Err(error) = result {
                outcome
                    .failures
                    .push(ErrorScope::named("agentTransportFailed").capture(error));
            }
        }
        let hosts = self.runtime.runtime_hosts()?;
        let sessions = self.runtime.idle_session_ids()?;
        let mut eligible = BTreeMap::new();
        let mut instances = BTreeMap::new();
        for session in &sessions {
            for host in &hosts {
                let result = (|| {
                    let Some(snapshot) = host.session_runtime_snapshot(session)? else {
                        return Ok(());
                    };
                    if snapshot.idle_closing {
                        return Ok(());
                    }
                    let turns = self
                        .active_turns
                        .lock()
                        .map_err(|_| "active turn lock poisoned")?;
                    let id = SessionId::from(session.clone());
                    let store = self.read_session(&id)?;
                    let current = store.session(&id).ok_or("Idle Session is unavailable")?;
                    let reason = if turns.values().any(|turn| turn.session_id == id) {
                        Some("A Turn is preparing or running")
                    } else {
                        persistent_retention_reason(&store, &current)?
                            .or_else(|| runtime_retention_reason(&current, &snapshot))
                    };
                    self.runtime
                        .retain_idle_reason(session, &snapshot.instance_id, reason)?;
                    if reason.is_some() {
                        return Ok(());
                    }
                    let observed = self.history.with_idle(session, |history_finished| {
                        Ok(history_finished.max(snapshot.last_request_finished))
                    })?;
                    if let Some(last_use) = observed {
                        eligible.insert(session.clone(), last_use);
                        instances.insert(session.clone(), (Arc::clone(host), snapshot));
                    }
                    Ok::<(), ErrorInput>(())
                })();
                if let Err(error) = result {
                    outcome
                        .failures
                        .push(ErrorScope::named("agentTransportFailed").capture(error));
                }
            }
        }
        for (session, selected_at) in self.runtime.idle_candidates(&eligible, now)? {
            let Some((host, selected)) = instances.get(&session) else {
                continue;
            };
            let result = (|| {
                let turns = self
                    .active_turns
                    .lock()
                    .map_err(|_| "active turn lock poisoned")?;
                let id = SessionId::from(session.clone());
                if turns.values().any(|turn| turn.session_id == id) {
                    return Ok(());
                }
                let admission = self.with_session_owned(&id, |store| {
                    let current = store.session(&id).ok_or("Idle Session disappeared")?;
                    if persistent_retention_reason(store, &current)?.is_some() {
                        return Ok(None);
                    }
                    Ok(Some((current, store.continuation()?)))
                })?;
                let Some((current, continuation)) = admission else {
                    return Ok(());
                };
                self.history.with_idle(&session, |history_finished| {
                    if history_finished.is_some_and(|at| at > selected_at) {
                        return Ok(());
                    }
                    self.runtime
                        .with_idle_candidate(&session, selected_at, || {
                            let Some(snapshot) = host.session_runtime_snapshot(&session)? else {
                                return Ok(());
                            };
                            if snapshot.instance_id != selected.instance_id
                                || runtime_retention_reason(&current, &snapshot).is_some()
                                || snapshot
                                    .last_request_finished
                                    .is_some_and(|at| at > selected_at)
                            {
                                return Ok(());
                            }
                            self.runtime.begin_idle_close(
                                host,
                                &session,
                                &snapshot,
                                selected_at,
                                current.project_id.clone(),
                                continuation,
                            )?;
                            Ok(())
                        })?;
                    Ok(())
                })?;
                Ok::<(), ErrorInput>(())
            })();
            if let Err(error) = result {
                outcome
                    .failures
                    .push(ErrorScope::named("agentTransportFailed").capture(error));
            }
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn receive_idle_releases(
        &self,
        sessions: Option<&[String]>,
    ) -> Result<(), ErrorInput> {
        self.receive_idle_releases_matching(
            |close| sessions.is_none_or(|sessions| sessions.contains(&close.session)),
            false,
        )
    }

    pub(in crate::agent_runtime) fn receive_idle_instances(
        &self,
        processes: &[Arc<crate::agent_runtime::acp_process::AcpProcess>],
    ) -> Result<(), ErrorInput> {
        self.receive_idle_releases_matching(
            |close| {
                processes
                    .iter()
                    .any(|process| Arc::ptr_eq(process, &close.server.process))
            },
            true,
        )
    }

    fn receive_idle_releases_matching(
        &self,
        includes: impl Fn(&IdleSessionClose) -> bool,
        projecting_instances: bool,
    ) -> Result<(), ErrorInput> {
        let mut failures = Vec::new();
        for close in self.runtime.idle_closes()? {
            if !includes(&close) {
                continue;
            }
            let result = (|| {
                if matches!(
                    close.server.process.idle_close_state()?,
                    IdleCloseState::ResourcesReleased
                ) {
                    self.commit_idle_release(&close)?;
                }
                Ok::<(), ErrorInput>(())
            })();
            if let Err(error) = result {
                if !projecting_instances
                    || !matches!(
                        close.server.process.idle_close_state(),
                        Ok(IdleCloseState::Failed(_))
                    )
                {
                    failures.push(error);
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "Idle disconnect fact commit failed",
                failures,
            ))
        }
    }
}

#[cfg(test)]
mod tests;
