use super::*;
use sdable_core::action::{ActionStep, ActionStepStatus};

impl Owners {
    pub(super) fn fence_all(&mut self) {
        self.fenced = true;
        for valid in std::mem::take(&mut self.driver_turns)
            .into_values()
            .filter_map(|flag| flag.upgrade())
        {
            valid.store(false, Ordering::Release);
        }
    }
    fn fence_sessions(&mut self, sessions: &[String]) {
        for session in sessions {
            self.fenced_sessions.entry(session.clone()).or_default();
            if let Some(valid) = self
                .driver_turns
                .remove(session)
                .and_then(|flag| flag.upgrade())
            {
                valid.store(false, Ordering::Release);
            }
        }
    }
}

impl AcpProcessOwners {
    // A retry can consume an existing fence, never start a new one. Keep
    // that fence claimed through the provider and index tails. Dropping
    // the claim on failure allows the same owner to retry.
    pub(in crate::agent_runtime) fn claim_session_close(
        &self,
        ids: &[String],
        previous: Option<&Arc<AcceptClosing>>,
        force: Option<&[AcceptClosingRemaining]>,
    ) -> Result<(Arc<()>, Vec<String>), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        let mut selected = Vec::new();
        for id in ids {
            let fence = state.fenced_sessions.get(id);
            if (previous.is_some() || force.is_some()) && fence.is_none() {
                continue;
            }
            // Two prepared groups can have identical snapshots, even their
            // observation times. Only the original handoff may use its fence.
            if let (Some(previous), Some(fence)) = (previous, fence)
                && !fence.prepared.ptr_eq(&Arc::downgrade(previous))
            {
                continue;
            }
            if fence.is_some_and(|owner| owner.active.strong_count() > 0) {
                return Err("Session close is already in progress".into());
            }
            let observations = force.or_else(|| previous.map(|p| p.remaining.as_slice()));
            if let Some(observations) = observations {
                let mut prior = observations
                    .iter()
                    .filter(|item| &item.session_id == id)
                    .peekable();
                if prior.peek().is_some()
                    && prior.all(|item| {
                        state
                            .completed
                            .contains_key(&(id.clone(), item.instance_id.clone()))
                            && !state.processes.iter().any(|process| {
                                process.session_id == *id && process.instance_id == item.instance_id
                            })
                    })
                    && (force.is_some()
                        || state
                            .processes
                            .iter()
                            .any(|process| process.session_id == *id && !process.is_settled()))
                {
                    continue;
                }
            }
            selected.push(id.clone());
        }
        let claim = Arc::new(());
        state.fence_sessions(&selected);
        for id in &selected {
            state.fenced_sessions.entry(id.clone()).or_default().active = Arc::downgrade(&claim);
        }
        Ok((claim, selected))
    }

    pub(in crate::agent_runtime) fn admit_driver(
        &self,
        session: &str,
        turn: Option<&Arc<AtomicBool>>,
    ) -> Result<(), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        if state.fenced || state.fenced_sessions.contains_key(session) {
            return Err(
                crate::control_plane::resource_closing::ResourceClosing::interrupted(
                    "Agent driver admission",
                ),
            );
        }
        if let Some(valid) = turn {
            state.driver_turns.retain(|_, weak| weak.strong_count() > 0);
            state
                .driver_turns
                .insert(session.into(), Arc::downgrade(valid));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn spawned_processes(&self) -> usize {
        self.state.lock().unwrap().spawned_processes
    }

    pub(in crate::agent_runtime) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        Ok(state
            .processes
            .iter()
            .filter(|process| {
                process.is_session_owned()
                    && (!process.is_settled() || process.retained_for_commit())
            })
            .map(|process| process.session_id.clone())
            .filter(|id| !id.is_empty())
            .collect())
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn spawn(
        &self,
        command: &mut Command,
        label: &str,
        session_id: &str,
        provider: &'static dyn providers::ProviderLocalHooks,
    ) -> Result<(Arc<AcpProcess>, ChildStdout, ChildStderr), ErrorInput> {
        self.spawn_for_owner(command, label, session_id, provider, false, None, None)
    }

    pub(in crate::agent_runtime) fn spawn_for_owner(
        &self,
        command: &mut Command,
        label: &str,
        session_id: &str,
        provider: &'static dyn providers::ProviderLocalHooks,
        draft: bool,
        connector_artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
        discovery_adapter: Option<&str>,
    ) -> Result<(Arc<AcpProcess>, ChildStdout, ChildStderr), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        if state.fenced || state.fenced_sessions.contains_key(session_id) {
            return Err(
                crate::control_plane::resource_closing::ResourceClosing::interrupted(
                    "ACP connection registry",
                ),
            );
        }
        if let Some(adapter) = discovery_adapter
            && state.connector_maintenance.contains(adapter)
        {
            return Err(ErrorInput::message(format!(
                "{adapter} Connector maintenance is already in progress"
            )));
        }
        if !session_id.is_empty()
            && state.processes.iter().any(|process| {
                process.is_session_owned()
                    && process.session_id == session_id
                    && (!process.is_settled() || process.retained_for_commit())
            })
        {
            return Err(
                "ACP original Session writer has not been released; refusing another connection"
                    .into(),
            );
        }
        super::super::acp_process_tree::configure(command);
        let mut child = command.spawn().map_err(ErrorInput::from)?;
        #[cfg(test)]
        {
            state.spawned_processes += 1;
        }
        let pid = child.id();
        let scope = ProcessScope::establish(pid)
            .map_err(|error| ErrorScope::named("agentTransportFailed").capture(error));
        let input = child.stdin.take();
        let output = child.stdout.take();
        let error_output = child.stderr.take();
        let process = Arc::new(AcpProcess {
            child: Mutex::new(Some(child)),
            workers: Arc::new(ProcessWorkers::new(label, session_id)),
            pid,
            instance_id: fresh_identity(),
            stdin: Arc::new(Mutex::new(input)),
            label: label.into(),
            session_id: session_id.into(),
            provider,
            connector_artifact,
            discovery_adapter: discovery_adapter.map(str::to_owned),
            close_notified: AtomicBool::new(false),
            settled: AtomicBool::new(false),
            retained_for_commit: AtomicBool::new(false),
            outside_session: AtomicBool::new(draft),
            bridge: Mutex::new(None),
            advance: Mutex::new(()),
            requesters: AtomicU64::new(0),
            observer_running: Arc::new(AtomicBool::new(false)),
            facts: Mutex::new(CloseFacts::default()),
            close_changed: std::sync::Condvar::new(),
            scope: Mutex::new(scope),
            protocol: Mutex::new(None),
            capabilities: Mutex::new(None),
        });
        state.processes.push(Arc::clone(&process));
        let acquisition_error = match process
            .scope
            .lock()
            .map_err(|_| "ACP scope lock poisoned")?
            .as_ref()
        {
            Err(error) => Some(error.clone()),
            Ok(_) if output.is_none() => {
                Some(ErrorScope::named("agentTransportFailed").message("ACP stdout unavailable"))
            }
            Ok(_) if error_output.is_none() => {
                Some(ErrorScope::named("agentTransportFailed").message("ACP stderr unavailable"))
            }
            Ok(_) => None,
        };
        drop(state);
        if let Some(mut primary) = acquisition_error {
            if let Err(error) = process.begin_retirement() {
                primary.handling_failed(ErrorScope::named("agentTransportFailed").capture(error));
            }
            return Err(primary.into());
        }
        Ok((
            process,
            output.expect("checked ACP stdout"),
            error_output.expect("checked ACP stderr"),
        ))
    }

    pub(super) fn receive_completed(state: &mut Owners) {
        for process in &state.processes {
            if process.is_session_owned()
                && process.is_settled()
                && !process.retained_for_commit()
                && let Ok(facts) = process.facts.lock()
            {
                state.completed.insert(
                    (process.session_id.clone(), process.instance_id.clone()),
                    AcceptClosingRemaining {
                        session_id: process.session_id.clone(),
                        instance_id: process.instance_id.clone(),
                        observation_id: facts.observation_id.clone(),
                        phase: AcceptClosingPhase::RecordCommit,
                        reason: "Connection resources ended; index/receipt tail remains retryable"
                            .into(),
                        diagnostic: None,
                    },
                );
            }
        }
        state
            .processes
            .retain(|process| !process.is_settled() || process.retained_for_commit());
    }
    pub(in crate::agent_runtime) fn publish<T>(
        &self,
        process: &AcpProcess,
        publish: impl FnOnce() -> T,
    ) -> Result<T, ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        if state.fenced || state.fenced_sessions.contains_key(&process.session_id) {
            return Err(
                crate::control_plane::resource_closing::ResourceClosing::interrupted(
                    "ACP connection registry",
                ),
            );
        }
        process.require_work()?;
        Ok(publish())
    }
    pub(in crate::agent_runtime) fn claim_draft(
        &self,
        process: &AcpProcess,
    ) -> Result<(), ErrorInput> {
        self.publish(process, || {
            process.outside_session.store(false, Ordering::Release)
        })
    }

    pub(in crate::agent_runtime) fn completed_for_sessions(
        &self,
        sessions: &[String],
    ) -> Result<Vec<AcceptClosingRemaining>, ErrorInput> {
        Ok(self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?
            .completed
            .values()
            .filter(|item| sessions.contains(&item.session_id))
            .cloned()
            .collect())
    }
    pub(in crate::agent_runtime) fn unsettled_count(&self) -> Result<usize, ErrorInput> {
        let processes = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?
            .processes
            .clone();
        for process in processes {
            if let Err(error) = process.reap_clean_retirement() {
                process.remember_failure(error)?;
            }
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        Self::receive_completed(&mut state);
        Ok(state.processes.len())
    }
    pub(in crate::agent_runtime) fn admit_mcp_listener<T>(
        &self,
        session: Option<&str>,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        if state.fenced
            || session.is_some_and(|session| state.fenced_sessions.contains_key(session))
        {
            return Err(
                crate::control_plane::resource_closing::ResourceClosing::interrupted(
                    "ACP connection registry",
                ),
            );
        }
        work()
    }

    pub(in crate::agent_runtime) fn fence(&self) -> Result<(), ErrorInput> {
        self.begin_exit()
    }
    pub(in crate::agent_runtime) fn begin_exit(&self) -> Result<(), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        state.fence_all();
        Ok(())
    }
    pub(in crate::agent_runtime) fn resume_admission(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.fenced = false;
        }
    }
    pub(in crate::agent_runtime) fn stop_session(
        &self,
        session: &str,
        receive: impl FnOnce(&[Arc<AcpProcess>]) -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        self.stop_session_until(session, Instant::now() + Duration::from_secs(2), receive)
    }
    fn stop_session_until(
        &self,
        session: &str,
        deadline: Instant,
        receive: impl FnOnce(&[Arc<AcpProcess>]) -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let (outcome, diagnostics) = self.close_group_snapshot(
            Some(&[session.to_owned()]),
            None,
            None,
            deadline,
            None,
            false,
            receive,
        )?;
        Self::project_session_stop(outcome, diagnostics)
    }
    fn project_session_stop(
        outcome: AcceptClosing,
        diagnostics: Vec<(ScopedError, bool)>,
    ) -> Result<(), ErrorInput> {
        if outcome.remaining.is_empty() {
            return Ok(());
        }
        let mut primary: Option<ScopedError> = None;
        let mut pending = None;
        for (error, failed) in diagnostics {
            if failed {
                if let Some(first) = primary.as_mut() {
                    first.handling_failed(error);
                } else {
                    primary = Some(error);
                }
            } else if pending.is_none() {
                pending = Some(error);
            }
        }
        let failed = primary.is_some();
        let mut error = primary
            .or(pending)
            .ok_or("ACP remaining observation diagnostic unavailable")?;
        if let Some(context) = error.context.as_object_mut() {
            let item = outcome
                .remaining
                .iter()
                .find(|item| {
                    context.get("instanceId").and_then(Value::as_str)
                        == Some(item.instance_id.as_str())
                })
                .unwrap_or(&outcome.remaining[0]);
            context
                .entry("operation")
                .or_insert_with(|| "acpConnectionClose".into());
            context
                .entry("sessionId")
                .or_insert_with(|| item.session_id.clone().into());
            context
                .entry("instanceId")
                .or_insert_with(|| item.instance_id.clone().into());
            context
                .entry("observationId")
                .or_insert_with(|| item.observation_id.clone().into());
            context.entry("phase").or_insert_with(|| json!(item.phase));
            context.insert(
                "closeStatus".into(),
                if failed { "failed" } else { "unconfirmed" }.into(),
            );
            let runtime = context
                .entry("runtimeDiagnostics")
                .or_insert_with(|| json!({}));
            if !runtime.is_object() {
                *runtime = json!({"upstream":runtime.take()});
            }
            runtime["connectionClose"] = json!({
                "closeStatus":if failed { "failed" } else { "unconfirmed" },
                "remaining":outcome.remaining,
            });
        }
        Err(error.into())
    }
    pub(in crate::agent_runtime) fn prepare_group(
        &self,
        sessions: &[String],
        unproven_sessions: &[String],
        previous: Option<&AcceptClosing>,
    ) -> Result<Arc<AcceptClosing>, ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        state.fence_sessions(sessions);
        let processes = state
            .processes
            .iter()
            .filter(|process| process.is_session_owned() && sessions.contains(&process.session_id))
            .cloned()
            .collect::<Vec<_>>();
        let mut remaining = Vec::new();
        for process in &processes {
            process.prepare_normal_with_retry(!process.retained_for_commit())?;
            if let Some(item) = process.remaining()? {
                remaining.push(item);
            }
        }
        Self::receive_completed(&mut state);
        merge_previous(&state, &mut remaining, previous)?;
        for session in unproven_sessions {
            if !remaining.iter().any(|item| &item.session_id == session)
                && !state.completed.keys().any(|(closed, _)| closed == session)
            {
                remaining.push(AcceptClosingRemaining {
                    session_id: session.clone(), instance_id: String::new(), observation_id: String::new(),
                    phase: AcceptClosingPhase::OwnershipUnknown,
                    reason: "The unresolved Session scope has no original connection-instance evidence in this Host; no cleanup can be inferred".into(),
                    diagnostic: None,
                });
            }
        }
        let prepared = Arc::new(AcceptClosing {
            remaining,
            observed_at_ms: observed_now_ms(),
        });
        for id in sessions {
            state
                .fenced_sessions
                .entry(id.clone())
                .or_default()
                .prepared = Arc::downgrade(&prepared);
        }
        Ok(prepared)
    }
    pub(in crate::agent_runtime) fn close_group(
        &self,
        sessions: Option<&[String]>,
        previous: Option<&AcceptClosing>,
        force: Option<&[AcceptClosingRemaining]>,
        deadline: Instant,
        progress: Option<(&DomainProgressProducer, &str)>,
    ) -> Result<AcceptClosing, ErrorInput> {
        self.close_group_snapshot(sessions, previous, force, deadline, progress, false, |_| {
            Ok(())
        })
        .map(|(closing, _)| closing)
    }
    pub(in crate::agent_runtime) fn request_change_cleanup_close(
        &self,
        sessions: &[String],
        deadline: Instant,
        receive: impl FnOnce(&[Arc<AcpProcess>]) -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let (mut outcome, diagnostics) =
            self.close_group_snapshot(Some(sessions), None, None, deadline, None, true, receive)?;
        let (remaining, failures) = outcome
            .remaining
            .into_iter()
            .zip(diagnostics)
            .filter(|(_, (_, failed))| *failed)
            .unzip();
        outcome.remaining = remaining;
        Self::project_session_stop(outcome, failures)
    }

    #[allow(clippy::too_many_arguments)]
    fn close_group_snapshot(
        &self,
        sessions: Option<&[String]>,
        previous: Option<&AcceptClosing>,
        force: Option<&[AcceptClosingRemaining]>,
        deadline: Instant,
        progress: Option<(&DomainProgressProducer, &str)>,
        background: bool,
        receive: impl FnOnce(&[Arc<AcpProcess>]) -> Result<(), ErrorInput>,
    ) -> Result<(AcceptClosing, Vec<(ScopedError, bool)>), ErrorInput> {
        let processes = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "ACP ownership lock poisoned")?;
            if let Some(sessions) = sessions {
                state.fence_sessions(sessions);
            } else {
                state.fence_all();
            }
            state
                .processes
                .iter()
                .filter(|process| {
                    sessions.is_none_or(|sessions| {
                        process.is_session_owned() && sessions.contains(&process.session_id)
                    }) && force.is_none_or(|requested| {
                        requested.iter().any(|item| {
                            item.session_id == process.session_id
                                && item.instance_id == process.instance_id
                        })
                    })
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        let _observers = processes
            .iter()
            .map(|process| process.join_close_call())
            .collect::<Vec<_>>();
        if force.is_none() {
            for process in &processes {
                process.prepare_normal_with_retry(!process.retained_for_commit())?;
            }
        }
        if let Some((producer, parent)) = progress {
            for process in &processes {
                admit(producer, parent, process)?;
            }
        }
        let mut failed = BTreeSet::new();
        for process in &processes {
            if force.is_some() {
                continue;
            }
            if process.retained_for_commit()
                && matches!(process.idle_close_state()?, IdleCloseState::Failed(_))
            {
                failed.insert(process.instance_id.clone());
                continue;
            }
            if let Err(error) = process.request_normal() {
                process.remember_failure(error)?;
                failed.insert(process.instance_id.clone());
            }
        }
        if background {
            for process in &processes {
                if !failed.contains(&process.instance_id)
                    && let Err(error) = process.observe_in_background()
                {
                    process.remember_failure(error)?;
                    failed.insert(process.instance_id.clone());
                }
            }
        }
        if let Some(requested) = force {
            for (process, result) in Self::force_group_until(&processes, requested, deadline) {
                if let Err(error) = result {
                    process.remember_failure(error)?;
                    failed.insert(process.instance_id.clone());
                }
            }
        }
        loop {
            for process in &processes {
                if !background
                    && !failed.contains(&process.instance_id)
                    && let Err(error) = process.observe_once()
                {
                    process.remember_failure(error)?;
                    failed.insert(process.instance_id.clone());
                }
                if let Some((producer, _)) = progress {
                    project(producer, process)?;
                }
            }
            if Instant::now() >= deadline
                || processes
                    .iter()
                    .all(|process| process.is_settled() || failed.contains(&process.instance_id))
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        for process in &processes {
            if !process.is_settled() && !failed.contains(&process.instance_id) {
                if let Err(error) = process.observe_in_background() {
                    process.remember_failure(error)?;
                }
            }
        }
        receive(&processes)?;
        let mut remaining = Vec::new();
        let mut diagnostics = Vec::new();
        for process in &processes {
            if let Some((item, diagnostic, failed)) = process.remaining_snapshot()? {
                remaining.push(item);
                diagnostics.push((diagnostic, failed));
            }
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        Self::receive_completed(&mut state);
        merge_previous(&state, &mut remaining, previous)?;
        if let Some(requested) = force {
            for item in requested {
                if !processes.iter().any(|process| {
                    process.instance_id == item.instance_id && process.session_id == item.session_id
                }) && !state
                    .completed
                    .contains_key(&(item.session_id.clone(), item.instance_id.clone()))
                    && !remaining.iter().any(|old| {
                        old.instance_id == item.instance_id && old.session_id == item.session_id
                    })
                {
                    let mut unknown = item.clone();
                    unknown.phase = AcceptClosingPhase::OwnershipUnknown;
                    unknown.reason =
                        "Force refused: original instance ownership is unavailable".into();
                    remaining.push(unknown);
                }
            }
        }
        Ok((
            AcceptClosing {
                remaining,
                observed_at_ms: observed_now_ms(),
            },
            diagnostics,
        ))
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The existing ACP registry joins every finite force worker and returns creation, execution and panic failures to the original instance owner."
    )]
    pub(super) fn force_group_until(
        processes: &[Arc<AcpProcess>],
        requested: &[AcceptClosingRemaining],
        deadline: Instant,
    ) -> Vec<(Arc<AcpProcess>, Result<(), ErrorInput>)> {
        thread::scope(|scope| {
            let pending = processes
                .iter()
                .filter_map(|process| {
                    let item = requested.iter().find(|item| {
                        item.session_id == process.session_id
                            && item.instance_id == process.instance_id
                    })?;
                    let worker = thread::Builder::new()
                        .name("acp-force-close".into())
                        .spawn_scoped(scope, move || -> Result<(), ErrorInput> {
                            loop {
                                if process.force_until(item, deadline)?
                                    || Instant::now() >= deadline
                                {
                                    return Ok(());
                                }
                                thread::sleep(Duration::from_millis(10));
                            }
                        });
                    Some((Arc::clone(process), worker))
                })
                .collect::<Vec<_>>();
            pending
                .into_iter()
                .map(|(process, worker)| {
                    let result = worker.map_err(ErrorInput::from).and_then(|worker| {
                        worker
                            .join()
                            .map_err(|payload| {
                                ErrorInput::from(crate::response::unwind::panic_failure(
                                    "acpConnectionForceClose",
                                    payload,
                                ))
                            })
                            .and_then(std::convert::identity)
                    });
                    (process, result)
                })
                .collect()
        })
    }

    pub(in crate::agent_runtime) fn observe_group(
        &self,
        previous: &AcceptClosing,
    ) -> Result<AcceptClosing, ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        Self::receive_completed(&mut state);
        let mut remaining = Vec::new();
        merge_previous(&state, &mut remaining, Some(previous))?;
        Ok(AcceptClosing {
            remaining,
            observed_at_ms: observed_now_ms(),
        })
    }
    pub(in crate::agent_runtime) fn finish_session_close(
        &self,
        sessions: &[String],
    ) -> Result<(), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        for session in sessions {
            if !state.processes.iter().any(|process| {
                process.is_session_owned()
                    && &process.session_id == session
                    && !process.is_settled()
            }) {
                state.fenced_sessions.remove(session);
            }
        }
        Ok(())
    }
}
fn merge_previous(
    state: &Owners,
    remaining: &mut Vec<AcceptClosingRemaining>,
    previous: Option<&AcceptClosing>,
) -> Result<(), ErrorInput> {
    for old in previous
        .into_iter()
        .flat_map(|previous| &previous.remaining)
    {
        if remaining
            .iter()
            .any(|item| item.session_id == old.session_id && item.instance_id == old.instance_id)
            || state
                .completed
                .contains_key(&(old.session_id.clone(), old.instance_id.clone()))
        {
            continue;
        }
        if let Some(owner) = state.processes.iter().find(|process| {
            process.session_id == old.session_id && process.instance_id == old.instance_id
        }) {
            if let Some(observed) = owner.remaining()? {
                remaining.push(observed);
            }
            continue;
        }
        let mut unknown = old.clone();
        unknown.phase = AcceptClosingPhase::OwnershipUnknown;
        unknown.reason = "The original ACP instance owner is unavailable; historical PID or a replacement connection cannot prove its resources closed".into();
        remaining.push(unknown);
    }
    Ok(())
}
pub(in crate::agent_runtime) fn observed_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn instance_key(process: &AcpProcess) -> String {
    format!("acp:{}", process.instance_id)
}
pub(super) fn phase_key(phase: AcceptClosingPhase) -> &'static str {
    match phase {
        AcceptClosingPhase::ProtocolNotification => "notification",
        AcceptClosingPhase::ChildReap => "child",
        AcceptClosingPhase::ResourceVerification => "resources",
        AcceptClosingPhase::OutputDrain => "output",
        AcceptClosingPhase::RecordCommit => "commit",
        AcceptClosingPhase::OwnershipUnknown => "unknown",
    }
}
fn admit(
    producer: &DomainProgressProducer,
    parent: &str,
    process: &AcpProcess,
) -> Result<(), ErrorInput> {
    let key = instance_key(process);
    producer.admit_children_blocking(
        parent,
        vec![ActionStep {
            key: key.clone(),
            depends_on: Some(Vec::new()),
            label: Some(format!("关闭 {} 连接", process.label)),
            ..Default::default()
        }],
    )?;
    producer.admit_children_blocking(
        &key,
        [
            ("notification", "通知会话关闭"),
            ("child", "等待直接进程"),
            ("resources", "核验登记资源"),
            ("output", "收束输出读取"),
        ]
        .into_iter()
        .map(|(phase, label)| ActionStep {
            key: phase_node(process, phase),
            label: Some(label.into()),
            ..Default::default()
        })
        .collect(),
    )
}
fn phase_node(process: &AcpProcess, phase: &str) -> String {
    let attempt = process
        .facts
        .lock()
        .ok()
        .and_then(|facts| facts.phase_attempts.get(phase).cloned())
        .unwrap_or_default();
    format!("{}:{phase}:{attempt}", instance_key(process))
}
fn project(producer: &DomainProgressProducer, process: &AcpProcess) -> Result<(), ErrorInput> {
    let facts = process
        .facts
        .lock()
        .map_err(|_| "ACP close facts poisoned")?;
    let key = instance_key(process);
    let status = if process.is_settled() {
        ActionStepStatus::Completed
    } else {
        ActionStepStatus::Active
    };
    if let Some(time) = facts.instance_time.as_ref() {
        producer.observe_fact(
            &key,
            status,
            Some(format!("{}: {:?}", process.label, facts.phase)),
            facts.failure.clone(),
            Some(time.0),
            time.2,
        );
    }
    for (phase, done) in [
        (
            AcceptClosingPhase::ProtocolNotification,
            facts.protocol_complete && !process.is_open(),
        ),
        (AcceptClosingPhase::ChildReap, facts.child_status.is_some()),
        (
            AcceptClosingPhase::ResourceVerification,
            facts.resources_complete,
        ),
        (AcceptClosingPhase::OutputDrain, process.is_settled()),
    ] {
        let phase_name = phase_key(phase);
        let attempt = facts
            .phase_attempts
            .get(phase_name)
            .cloned()
            .unwrap_or_default();
        let node = format!("{key}:{phase_name}:{attempt}");
        let time = facts.phase_times.get(&format!("{phase_name}:{attempt}"));
        let start = time.map(|time| time.0);
        let end = time.and_then(|time| time.2);
        if facts
            .failed_attempts
            .contains(&format!("{phase_name}:{attempt}"))
        {
            producer.observe_fact(
                &node,
                ActionStepStatus::Failed,
                None,
                facts.failure.clone(),
                start,
                end,
            );
        } else if phase == AcceptClosingPhase::ProtocolNotification && facts.protocol_forced {
            producer.observe_fact(&node, ActionStepStatus::Skipped, Some("Explicit force ended the unacknowledged normal notification; no graceful acknowledgement is claimed".into()), None, start, end);
        } else if done {
            producer.observe_fact(&node, ActionStepStatus::Completed, None, None, start, end);
        } else if start.is_some() {
            producer.observe_fact(&node, ActionStepStatus::Active, None, None, start, None);
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
#[path = "registry_tests.rs"]
mod tests;
