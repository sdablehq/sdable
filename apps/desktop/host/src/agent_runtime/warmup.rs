use super::*;

#[derive(Default)]
pub(super) struct WarmupOwner {
    state: Mutex<State>,
    cancelled: tokio::sync::Notify,
}

#[derive(Default)]
struct State {
    stopping: bool,
    attempted: BTreeMap<String, WarmupBasis>,
    active: Option<Active>,
    cleanup_debts: Vec<CleanupDebt>,
}

#[derive(Clone, PartialEq, Eq)]
struct WarmupBasis {
    generation: u64,
    executable: FileIdentity,
    connector: FileIdentity,
}

#[derive(Clone, PartialEq, Eq)]
struct FileIdentity {
    path: PathBuf,
    length: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    device: u64,
}

impl FileIdentity {
    fn read(path: &Path) -> Result<Self, ErrorInput> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let path = std::fs::canonicalize(path).map_err(ErrorInput::from)?;
        let metadata = std::fs::metadata(&path).map_err(ErrorInput::from)?;
        Ok(Self {
            path,
            length: metadata.len(),
            modified: metadata.modified().map_err(ErrorInput::from)?,
            #[cfg(unix)]
            inode: metadata.ino(),
            #[cfg(unix)]
            device: metadata.dev(),
        })
    }
}

#[derive(Clone)]
struct CleanupDebt {
    adapter: String,
    process: Option<Arc<super::acp_process::AcpProcess>>,
    provider_id: Option<String>,
    home: Option<PathBuf>,
    global_config: Option<PathBuf>,
    error: ErrorInput,
}

#[derive(Default)]
struct RunFacts {
    session_attempted: bool,
    provider_id: Option<String>,
    home: Option<PathBuf>,
    global_config: Option<PathBuf>,
    process_close_ms: Option<u64>,
}

struct Active {
    adapter: String,
    generation: u64,
    cancelled: Arc<AtomicBool>,
    process: Option<Arc<super::acp_process::AcpProcess>>,
}

pub(super) struct WarmupPermit {
    pub(super) cancelled: Arc<AtomicBool>,
    adapter: String,
    generation: u64,
}

impl WarmupOwner {
    fn begin(&self, adapter: &str, basis: &WarmupBasis) -> Option<WarmupPermit> {
        let mut state = self.state.try_lock().ok()?;
        if state.stopping
            || state.active.is_some()
            || state.attempted.get(adapter) == Some(basis)
            || state
                .cleanup_debts
                .iter()
                .any(|debt| debt.adapter == adapter)
        {
            return None;
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        state.attempted.insert(adapter.to_owned(), basis.clone());
        state.active = Some(Active {
            adapter: adapter.to_owned(),
            generation: basis.generation,
            cancelled: Arc::clone(&cancelled),
            process: None,
        });
        Some(WarmupPermit {
            cancelled,
            adapter: adapter.to_owned(),
            generation: basis.generation,
        })
    }

    pub(super) fn cancel(&self, adapter: &str) {
        if let Ok(state) = self.state.lock()
            && let Some(active) = &state.active
            && active.adapter == adapter
        {
            active.cancelled.store(true, Ordering::Release);
            self.cancelled.notify_waiters();
        }
    }

    fn attach(&self, permit: &WarmupPermit, process: &Arc<super::acp_process::AcpProcess>) {
        if let Ok(mut state) = self.state.lock()
            && let Some(active) = state.active.as_mut()
            && Arc::ptr_eq(&active.cancelled, &permit.cancelled)
        {
            active.process = Some(Arc::clone(process));
            if active.cancelled.load(Ordering::Acquire) {
                self.cancelled.notify_waiters();
            }
        }
    }

    fn cancelled_process(&self) -> Option<Arc<super::acp_process::AcpProcess>> {
        let state = self.state.lock().ok()?;
        let active = state.active.as_ref()?;
        if !active.cancelled.load(Ordering::Acquire) {
            return None;
        }
        active.process.clone()
    }

    pub(super) fn stop(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.stopping = true;
            if let Some(active) = &state.active {
                active.cancelled.store(true, Ordering::Release);
                self.cancelled.notify_waiters();
            }
        }
    }

    pub(super) fn resume(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.stopping = false;
        }
    }

    fn finish(&self, permit: WarmupPermit, facts: RunFacts, failure: Option<ErrorInput>) {
        if let Ok(mut state) = self.state.lock()
            && state.active.as_ref().is_some_and(|active| {
                active.adapter == permit.adapter
                    && active.generation == permit.generation
                    && Arc::ptr_eq(&active.cancelled, &permit.cancelled)
            })
        {
            let active = state.active.take().expect("matched active warmup");
            if facts.session_attempted
                && let Some(error) = failure
            {
                let detail = error.as_error().to_string();
                let error = match &active.process {
                    Some(process) => error.context(format!(
                        "warmup adapter {} generation {} PID {} connection {} Provider Session {}: {detail}",
                        active.adapter,
                        active.generation,
                        process.pid(),
                        process.instance_id,
                        facts.provider_id.as_deref().unwrap_or("unknown")
                    )),
                    None => error.context(format!(
                        "warmup adapter {} generation {} process identity unavailable: {detail}",
                        active.adapter, active.generation
                    )),
                };
                state.cleanup_debts.push(CleanupDebt {
                    adapter: active.adapter,
                    process: active.process,
                    provider_id: facts.provider_id,
                    home: facts.home,
                    global_config: facts.global_config,
                    error,
                });
            }
        }
    }

    fn reconcile(&self) -> Result<(), ErrorInput> {
        let debts = self
            .state
            .lock()
            .map_err(|_| "Agent warmup owner lock poisoned")?
            .cleanup_debts
            .clone();
        let recovered = debts
            .iter()
            .filter_map(|debt| {
                let process = debt.process.as_ref()?;
                let provider = super::provider_capabilities::adapter_provider(&debt.adapter)?;
                let (id, home) = (debt.provider_id.as_ref()?, debt.home.as_ref()?);
                (process.is_settled()
                    && process.provider_session_closed(id)
                    && provider_definition(provider)
                        .local
                        .verify_warmup_residue(home, debt.global_config.as_deref(), id)
                        .is_ok())
                .then(|| process.instance_id.clone())
            })
            .collect::<BTreeSet<_>>();
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Agent warmup owner lock poisoned")?;
        state.cleanup_debts.retain(|debt| {
            debt.process
                .as_ref()
                .is_none_or(|process| !recovered.contains(&process.instance_id))
        });
        Ok(())
    }

    pub(super) fn close_report(&self) -> crate::control_plane::shutdown::CloseReport {
        if let Err(error) = self.reconcile() {
            return crate::control_plane::shutdown::CloseReport::failed(error);
        }
        let state = match self.state.lock() {
            Ok(state) => state,
            Err(_) => {
                return crate::control_plane::shutdown::CloseReport::failed(ErrorInput::message(
                    "Agent warmup owner lock poisoned",
                ));
            }
        };
        let mut report = crate::control_plane::shutdown::CloseReport::default();
        for debt in &state.cleanup_debts {
            report.failures.extend(
                crate::control_plane::shutdown::CloseReport::failed(debt.error.clone()).failures,
            );
        }
        if let Some(active) = &state.active {
            report.pending.push(format!(
                "Agent warmup {} generation {} is still settling",
                active.adapter, active.generation
            ));
        }
        report
    }
}

impl SessionController {
    pub(crate) fn stop_cancelled_warmup(&self) -> bool {
        let Some(process) = self.runtime.warmup.cancelled_process() else {
            return false;
        };
        process.retire();
        true
    }

    pub(crate) async fn wait_for_cancelled_warmup(&self) {
        loop {
            let cancelled = self.runtime.warmup.cancelled.notified();
            if self.runtime.warmup.cancelled_process().is_some() {
                return;
            }
            cancelled.await;
        }
    }

    pub(crate) fn warmup_adapter(&self, adapter: &str) -> Result<(), ErrorInput> {
        let provider = super::provider_capabilities::adapter_provider(adapter);
        if !provider.is_some_and(|provider| provider_definition(provider).local.warmup_supported())
        {
            record_warmup(
                adapter,
                self.preparation_generation(adapter)?,
                0,
                "unqualified",
            );
            return Ok(());
        }
        let generation = self.preparation_generation(adapter)?;
        self.runtime.warmup.reconcile()?;
        let config = {
            let hosts = self
                .runtime
                .acp
                .lock()
                .map_err(|_| "ACP Host map lock poisoned")?;
            let Some(host) = hosts.get(adapter) else {
                return Ok(());
            };
            host.config.clone()
        };
        let basis = WarmupBasis {
            generation,
            executable: FileIdentity::read(&config.profile_executable)?,
            connector: FileIdentity::read(Path::new(
                config
                    .args
                    .first()
                    .ok_or("Agent connector path is unavailable")?,
            ))?,
        };
        let permit = self
            .warmup_if_idle(adapter, || {
                let generations = match self.runtime.preparation_generations.try_lock() {
                    Ok(generations) => generations,
                    Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
                    Err(_) => return Err("Agent preparation generation lock poisoned".into()),
                };
                if generations.get(adapter).copied().unwrap_or_default() != generation {
                    return Ok(None);
                }
                Ok(self.runtime.warmup.begin(adapter, &basis))
            })?
            .flatten();
        let Some(permit) = permit else {
            record_warmup(adapter, generation, 0, "skipped");
            return Ok(());
        };
        let started = Instant::now();
        let mut facts = RunFacts::default();
        let result = run_provider(
            &config,
            &self.runtime.owners,
            &permit.cancelled,
            &mut facts,
            &|process| self.runtime.warmup.attach(&permit, process),
        );
        let cleanup_failure = result.as_ref().err().cloned();
        record_warmup(
            adapter,
            generation,
            started.elapsed().as_millis() as u64,
            match &result {
                Ok(true) => "completed",
                Ok(false) => "skipped",
                Err(_) => "failed",
            },
        );
        if let Some(duration_ms) = facts.process_close_ms {
            crate::runtime_log::host_diagnostics::record_observation(
                "agentWarmupClose",
                json!({
                    "adapter": adapter, "generation": generation, "durationMs": duration_ms,
                }),
            );
        }
        self.runtime.warmup.finish(permit, facts, cleanup_failure);
        result.map(|_| ())
    }
}

fn run_provider(
    config: &AcpLaunchConfig,
    owners: &AcpProcessOwners,
    cancelled: &AtomicBool,
    facts: &mut RunFacts,
    on_spawn: &dyn Fn(&Arc<super::acp_process::AcpProcess>),
) -> Result<bool, ErrorInput> {
    if cancelled.load(Ordering::Acquire) {
        return Ok(false);
    }
    let server = AcpServer::start_warmup(config, owners, on_spawn)?;
    if !server.initialized_capabilities.protocol.close_session || cancelled.load(Ordering::Acquire)
    {
        return Ok(false);
    }
    let residue = provider_definition(config.provider)
        .local
        .warmup_residue(config)?;
    facts.home = Some(residue.home);
    facts.global_config = residue.global_config;
    facts.session_attempted = true;
    let result = server.request(
        "session/new",
        json!({
            "cwd": config.current_dir,
            "additionalDirectories": [],
            "mcpServers": [],
            "_meta": server.new_session_meta(None)?,
        }),
    )?;
    let id = result
        .get("sessionId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or("warmup session/new omitted its sessionId")?;
    facts.provider_id = Some(id.to_owned());
    crate::runtime_log::host_diagnostics::record_observation(
        "agentWarmupResource",
        json!({
            "adapter": config.adapter_id, "pid": server.process.pid(),
            "instanceId": server.process.instance_id, "providerSessionId": id,
        }),
    );
    server.process.activate_provider_session(id)?;
    server.close_session(id).map_err(|error| {
        let detail = error.as_error().to_string();
        error.context(format!(
            "Provider Session {id}, connection {}: {detail}",
            server.process.instance_id
        ))
    })?;
    let process_close_started = Instant::now();
    let process_close = server
        .process
        .request_normal_close_with_timeout(Duration::from_secs(10));
    facts.process_close_ms = Some(process_close_started.elapsed().as_millis() as u64);
    process_close.map_err(|error| {
        let detail = error.as_error().to_string();
        let phase = server
            .process
            .remaining_snapshot()
            .ok()
            .flatten()
            .map(|(item, _, _)| format!("{:?}: {}", item.phase, item.reason))
            .unwrap_or_else(|| "observation unavailable".into());
        error.context(format!(
            "Provider Session {id}, connection {}, {phase}: {detail}",
            server.process.instance_id
        ))
    })?;
    if !server.process.is_settled() {
        return Err(ErrorInput::message(format!(
            "{} warmup Provider Session {id} closed but its process has not settled",
            config.display_name
        )));
    }
    provider_definition(config.provider)
        .local
        .verify_warmup_residue(
            facts
                .home
                .as_ref()
                .ok_or("Provider home was not recorded for warmup cleanup")?,
            facts.global_config.as_deref(),
            id,
        )?;
    Ok(true)
}

fn record_warmup(adapter: &str, generation: u64, duration_ms: u64, result: &str) {
    crate::runtime_log::host_diagnostics::record_observation(
        "agentWarmup",
        json!({
            "adapter": adapter, "generation": generation, "durationMs": duration_ms, "result": result,
        }),
    );
}

#[cfg(test)]
mod adapter_probe_tests;

#[cfg(test)]
mod tests;
