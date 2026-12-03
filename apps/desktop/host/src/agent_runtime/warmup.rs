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
                let (id, home) = (debt.provider_id.as_ref()?, debt.home.as_ref()?);
                (process.is_settled()
                    && process.provider_session_closed(id)
                    && verify_residue(&debt.adapter, home, debt.global_config.as_deref(), id)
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
        if !matches!(adapter, "codex" | "claude") {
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
            crate::runtime_log::host_diagnostics::record_observation("agentWarmupClose", json!({
                "adapter": adapter, "generation": generation, "durationMs": duration_ms,
            }));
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
    let (home, global_config) = provider_home(config)?;
    facts.home = Some(home);
    facts.global_config = global_config;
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
    verify_residue(
        &config.adapter_id,
        facts.home.as_ref().expect("home recorded"),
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

fn codex_home(config: &AcpLaunchConfig) -> Result<PathBuf, ErrorInput> {
    if let Some(path) = config.environment.get("CODEX_HOME") {
        return Ok(PathBuf::from(path));
    }
    if !config.removed_environment.contains("CODEX_HOME")
        && let Some(path) = std::env::var_os("CODEX_HOME")
    {
        return Ok(PathBuf::from(path));
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|path| path.join(".codex"))
        .ok_or_else(|| {
            ErrorInput::message("Codex home is unknown; warmup cleanup cannot be verified")
        })
}

fn provider_home(config: &AcpLaunchConfig) -> Result<(PathBuf, Option<PathBuf>), ErrorInput> {
    match config.adapter_id.as_str() {
        "codex" => Ok((codex_home(config)?, None)),
        "claude" => {
            let user_home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("Claude user home is unavailable for cleanup verification")?;
            let configured = config
                .environment
                .get("CLAUDE_CONFIG_DIR")
                .cloned()
                .or_else(|| {
                    (!config.removed_environment.contains("CLAUDE_CONFIG_DIR"))
                        .then(|| std::env::var_os("CLAUDE_CONFIG_DIR"))
                        .flatten()
                });
            Ok((
                configured
                    .map(PathBuf::from)
                    .unwrap_or_else(|| user_home.join(".claude")),
                Some(user_home.join(".claude.json")),
            ))
        }
        _ => Err("Provider has no warmup residue verifier".into()),
    }
}

fn verify_residue(
    adapter: &str,
    home: &Path,
    global_config: Option<&Path>,
    id: &str,
) -> Result<(), ErrorInput> {
    match adapter {
        "codex" => verify_codex_residue(home, id),
        "claude" => claude_residue::verify(
            home,
            global_config.ok_or("Claude global configuration path is unknown")?,
            id,
        ),
        _ => Err("Provider has no warmup residue verifier".into()),
    }
}

mod claude_residue;

fn verify_codex_residue(home: &Path, id: &str) -> Result<(), ErrorInput> {
    if !home.is_dir() {
        return Err("Codex home is unavailable for cleanup verification".into());
    }
    for name in ["sessions", "archived_sessions"] {
        verify_rollout_tree(&home.join(name), id)?;
    }
    for name in [
        "session_index.jsonl",
        "history.jsonl",
        ".codex-global-state.json",
    ] {
        let path = home.join(name);
        match std::fs::read(&path) {
            Ok(bytes)
                if bytes
                    .windows(id.len())
                    .any(|window| window == id.as_bytes()) =>
            {
                return Err(ErrorInput::message(format!(
                    "Codex warmup left a session reference in {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(ErrorInput::source(error).context("reading Codex session index"));
            }
        }
    }
    for entry in std::fs::read_dir(home).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("state_") && name.ends_with(".sqlite") {
            let db = rusqlite::Connection::open_with_flags(
                entry.path(),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .map_err(ErrorInput::source)?;
            let found: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM threads WHERE id = ?1 OR instr(rollout_path, ?1) > 0)",
                [id], |row| row.get(0),
            ).map_err(ErrorInput::source)?;
            if found {
                return Err("Codex warmup left a persistent session database record".into());
            }
        }
    }
    Ok(())
}

fn verify_rollout_tree(path: &Path, id: &str) -> Result<(), ErrorInput> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(ErrorInput::source(error).context("reading Codex rollout directory"));
        }
    };
    for entry in entries {
        let entry = entry.map_err(ErrorInput::from)?;
        let kind = entry.file_type().map_err(ErrorInput::from)?;
        if kind.is_symlink() {
            return Err("Codex rollout directory contains an unverified symlink".into());
        }
        if entry.file_name().to_string_lossy().contains(id) {
            return Err("Codex warmup left a rollout file".into());
        }
        if kind.is_dir() {
            verify_rollout_tree(&entry.path(), id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod adapter_probe_tests;

#[cfg(test)]
mod tests;
