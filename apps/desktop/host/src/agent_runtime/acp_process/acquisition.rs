use super::*;

impl AcpProcessOwners {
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
        #[cfg(target_os = "macos")]
        let reservation = self
            .writers
            .get()
            .filter(|_| !session_id.is_empty())
            .map(|registry| registry.reserve(session_id))
            .transpose()
            .map_err(|error| {
                error.context(format!("Cannot acquire Agent writer for {session_id}"))
            })?;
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
            #[cfg(target_os = "macos")]
            writers: self.writers.get().cloned(),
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
        #[cfg(target_os = "macos")]
        let acquisition_error = match (acquisition_error, reservation) {
            (None, Some(slot)) => slot
                .publish(&process)
                .err()
                .map(|error| ErrorScope::named("agentTransportFailed").capture(error)),
            (error, slot) => {
                drop(slot);
                error
            }
        };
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
}
