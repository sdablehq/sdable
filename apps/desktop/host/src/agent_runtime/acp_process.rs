use super::*;
use crate::control_plane::domain_progress::DomainProgressProducer;
use sdable_core::{
    acceptance::{AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining},
    error::{ErrorInput, ErrorScope, ScopedError},
};
use std::process::{ChildStderr, ChildStdout, ExitStatus};
mod acquisition;
pub(super) mod app_shutdown;
mod capabilities;
mod closing;
mod idle;
#[cfg(target_os = "macos")]
mod writer;
pub(super) use idle::IdleCloseState;
pub(super) mod protocol;
mod registry;
mod workers;
use super::acp_process_tree::ProcessScope;
use protocol::CloseProtocol;
use workers::ProcessWorkers;

#[derive(Default)]
struct SessionFence {
    project_commit_pending: bool,
    prepared: std::sync::Weak<AcceptClosing>,
    active: std::sync::Weak<()>,
}

#[derive(Default)]
struct Owners {
    #[cfg(test)]
    spawned_processes: usize,
    driver_turns: BTreeMap<String, std::sync::Weak<AtomicBool>>,
    fenced: bool,
    fenced_sessions: BTreeMap<String, SessionFence>,
    connector_maintenance: BTreeSet<String>,
    processes: Vec<Arc<AcpProcess>>,
    completed: BTreeMap<(String, String), AcceptClosingRemaining>,
}
#[derive(Default)]
pub(super) struct AcpProcessOwners {
    #[cfg(target_os = "macos")]
    writers: std::sync::OnceLock<Arc<writer::Registry>>,
    pub(in crate::agent_runtime) cli_launchers: agents::CliLaunchers,
    state: Mutex<Owners>,
    initialized_agents: Mutex<BTreeMap<String, Arc<capabilities::AgentCapabilitySlot>>>,
    current_prompt_image: Mutex<BTreeMap<String, super::connection_capabilities::CapabilityFact>>,
    committed_artifacts:
        Mutex<BTreeMap<String, crate::agent_connectors::ConnectorArtifactIdentity>>,
}

impl AcpProcessOwners {
    pub(super) fn observation_roots(
        &self,
    ) -> Result<Vec<(String, Option<String>, u32, Option<i64>)>, ErrorInput> {
        let processes = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?
            .processes
            .clone();
        Ok(processes
            .iter()
            .filter(|p| !p.is_settled())
            .map(|p| {
                let start = p.scope.try_lock().ok().and_then(|scope| {
                    scope.as_ref().ok().map(|scope| {
                        let id = scope.root_identity();
                        id.seconds * 1_000_000 + id.micros
                    })
                });
                (
                    p.instance_id.clone(),
                    p.is_session_owned().then(|| p.session_id.clone()),
                    p.pid(),
                    start,
                )
            })
            .collect())
    }

    pub(super) fn begin_connector_maintenance(&self, adapter: &str) -> Result<(), ErrorInput> {
        let mut active = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        if !active.connector_maintenance.insert(adapter.to_owned()) {
            return Err(ErrorInput::message(format!(
                "{adapter} Connector maintenance is already in progress"
            )));
        }
        Ok(())
    }

    pub(super) fn end_connector_maintenance(&self, adapter: &str) {
        if let Ok(mut active) = self.state.lock() {
            active.connector_maintenance.remove(adapter);
        }
    }

    pub(super) fn connector_maintenance_active(&self, adapter: &str) -> bool {
        self.state
            .lock()
            .is_ok_and(|active| active.connector_maintenance.contains(adapter))
    }

    pub(super) fn discovery_occupancy(&self, adapter: &str) -> Result<Option<String>, ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        Ok(state
            .processes
            .iter()
            .find(|process| {
                process.discovery_adapter.as_deref() == Some(adapter)
                    && (!process.is_settled() || process.retained_for_commit())
            })
            .map(|process| {
                format!(
                    "{adapter} connector is in use by model discovery (PID {})",
                    process.pid()
                )
            }))
    }
}

struct CloseFacts {
    observation_id: String,
    close_requested: bool,
    notification_started: bool,
    retry_protocol: bool,
    retry_bridge: bool,
    phase_attempts: BTreeMap<&'static str, String>,
    failed_attempts: BTreeSet<String>,
    failure_phase: Option<AcceptClosingPhase>,
    instance_time: Option<(u64, Instant, Option<u64>)>,
    phase_times: BTreeMap<String, (u64, Instant, Option<u64>)>,
    protocol_forced: bool,
    protocol_complete: bool,
    child_status: Option<ExitStatus>,
    resources_complete: bool,
    force_started: bool,
    phase: AcceptClosingPhase,
    failure: Option<ScopedError>,
    pending_diagnostic: Option<ScopedError>,
}
impl Default for CloseFacts {
    fn default() -> Self {
        Self {
            observation_id: String::new(),
            close_requested: false,
            notification_started: false,
            retry_protocol: false,
            retry_bridge: false,
            phase_attempts: BTreeMap::new(),
            failed_attempts: BTreeSet::new(),
            failure_phase: None,
            instance_time: None,
            phase_times: BTreeMap::new(),
            protocol_forced: false,
            protocol_complete: false,
            child_status: None,
            resources_complete: false,
            force_started: false,
            phase: AcceptClosingPhase::ProtocolNotification,
            failure: None,
            pending_diagnostic: None,
        }
    }
}
impl CloseFacts {
    fn start_instance(&mut self) {
        self.instance_time
            .get_or_insert_with(|| (registry::observed_now_ms(), Instant::now(), None));
    }
    fn begin_phase(&mut self, phase: AcceptClosingPhase) {
        self.phase = phase;
        let name = registry::phase_key(phase);
        if let Some(attempt) = self.phase_attempts.get(name) {
            self.phase_times
                .entry(format!("{name}:{attempt}"))
                .or_insert_with(|| (registry::observed_now_ms(), Instant::now(), None));
        }
    }
    fn finish_phase(&mut self, phase: AcceptClosingPhase) {
        let name = registry::phase_key(phase);
        if let Some(attempt) = self.phase_attempts.get(name)
            && let Some(time) = self.phase_times.get_mut(&format!("{name}:{attempt}"))
        {
            finish_time(time);
        }
    }
}
fn finish_time(time: &mut (u64, Instant, Option<u64>)) {
    if time.2.is_none() {
        time.2 = Some(time.0.saturating_add(time.1.elapsed().as_millis() as u64));
    }
}
pub(super) struct AcpProcess {
    #[cfg(target_os = "macos")]
    writers: Option<Arc<writer::Registry>>,
    child: Mutex<Option<Child>>,
    workers: Arc<ProcessWorkers>,
    pid: u32,
    pub(super) instance_id: String,
    pub(super) stdin: Arc<Mutex<Option<ChildStdin>>>,
    label: String,
    session_id: String,
    provider: &'static dyn providers::ProviderLocalHooks,
    discovery_adapter: Option<String>,
    pub(super) connector_artifact: Option<crate::agent_connectors::ConnectorArtifactIdentity>,
    close_notified: AtomicBool,
    settled: AtomicBool,
    retained_for_commit: AtomicBool,
    outside_session: AtomicBool,
    bridge: Mutex<Option<Arc<AcpMcpBridge>>>,
    advance: Mutex<()>,
    requesters: AtomicU64,
    observer_running: Arc<AtomicBool>,
    facts: Mutex<CloseFacts>,
    close_changed: std::sync::Condvar,
    scope: Mutex<Result<ProcessScope, ScopedError>>,
    protocol: Mutex<Option<CloseProtocol>>,
    capabilities: Mutex<Option<capabilities::InitializedCapabilities>>,
}
struct CloseObserver<'a>(&'a AcpProcess);
impl Drop for CloseObserver<'_> {
    fn drop(&mut self) {
        self.0.requesters.fetch_sub(1, Ordering::AcqRel);
    }
}
fn fresh_identity() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!(
        "{}:{}:{}",
        std::process::id(),
        registry::observed_now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
#[cfg(feature = "native-acceptance-test-support")]
impl super::SessionController {
    pub(crate) fn probe_processes(&self) -> Vec<serde_json::Value> {
        self.runtime.owners.state.lock().unwrap().processes.iter()
            .filter(|process| !process.is_settled() || process.retained_for_commit())
            .map(|process| serde_json::json!({
                "pid": process.pid(),
                "instance": process.instance_id,
                "session": process.session_id,
                "owner": process.label,
                "discovery": process.discovery_adapter,
                "artifact": process.connector_artifact.as_ref().map(|artifact| artifact.summary())
            }))
            .collect()
    }
}

impl AcpProcess {
    pub(super) fn pid(&self) -> u32 {
        self.pid
    }
    pub(super) fn provider_session_closed(&self, id: &str) -> bool {
        self.protocol
            .lock()
            .ok()
            .and_then(|protocol| protocol.as_ref().map(|protocol| protocol.is_closed(id)))
            .unwrap_or(false)
    }
    fn join_close_call(&self) -> CloseObserver<'_> {
        self.requesters.fetch_add(1, Ordering::AcqRel);
        CloseObserver(self)
    }
    pub(super) fn is_settled(&self) -> bool {
        self.settled.load(Ordering::Acquire) && self.workers.readers_complete()
    }
    pub(super) fn retained_for_commit(&self) -> bool {
        self.retained_for_commit.load(Ordering::Acquire)
    }
    pub(super) fn bridge_activity(&self) -> Result<(usize, Option<Instant>), ErrorInput> {
        Ok(self
            .bridge
            .lock()
            .map_err(|_| "ACP bridge owner lock poisoned")?
            .as_ref()
            .map_or((0, None), |bridge| bridge.request_activity()))
    }
    pub(super) fn install_bridge(&self, bridge: Arc<AcpMcpBridge>) -> Result<(), ErrorInput> {
        self.with_admission(|| {
            let mut slot = self
                .bridge
                .lock()
                .map_err(|_| "ACP bridge owner lock poisoned")?;
            if slot
                .as_ref()
                .is_some_and(|current| !Arc::ptr_eq(current, &bridge))
            {
                return Err("ACP instance already owns another bridge".into());
            }
            *slot = Some(bridge);
            Ok(())
        })
    }
    pub(super) fn mcp_bridge_is_running(&self) -> bool {
        self.bridge
            .lock()
            .is_ok_and(|bridge| bridge.as_ref().is_none_or(|bridge| bridge.is_running()))
    }

    pub(super) fn accepts_work(&self) -> bool {
        self.facts.lock().is_ok_and(|facts| !facts.close_requested)
    }
    fn close_interruption(&self, facts: &CloseFacts) -> ErrorInput {
        self.workers
            .failure()
            .or_else(|| facts.failure.clone())
            .map_or_else(
                || {
                    crate::control_plane::resource_closing::ResourceClosing::interrupted(
                        "ACP connection owner",
                    )
                },
                ErrorInput::from,
            )
    }
    pub(super) fn require_work(&self) -> Result<(), ErrorInput> {
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        if facts.close_requested {
            return Err(self.close_interruption(&facts));
        }
        Ok(())
    }
    pub(super) fn input_close_interruption(&self) -> Result<Option<ErrorInput>, ErrorInput> {
        if let Some(error) = self.workers.failure() {
            return Err(error.into());
        }
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        if let Some(error) = &facts.failure {
            return Err(error.clone().into());
        }
        Ok((facts.notification_started && !self.is_open()).then(|| {
            crate::control_plane::resource_closing::ResourceClosing::interrupted(
                "ACP connection owner",
            )
        }))
    }
    pub(super) fn is_open(&self) -> bool {
        self.stdin.try_lock().map_or(true, |input| input.is_some())
    }
    pub(super) fn start_notification(
        &self,
        work: impl FnOnce() + Send + 'static,
    ) -> Result<(), ErrorInput> {
        if !self.accepts_work() {
            return Err("ACP connection closing".into());
        }
        self.workers.start(
            "agentNotification",
            false,
            std::panic::AssertUnwindSafe(move || {
                work();
                Ok(())
            }),
            |_| {},
        )
    }

    pub(super) fn start_reader(
        &self,
        operation: &'static str,
        work: impl FnOnce() -> Result<(), ErrorInput> + Send + std::panic::UnwindSafe + 'static,
        finish: impl FnOnce(Option<&ScopedError>) + Send + std::panic::UnwindSafe + 'static,
    ) -> Result<(), ErrorInput> {
        self.workers.start(operation, true, work, finish)
    }

    pub(super) fn install_protocol(&self, protocol: CloseProtocol) -> Result<(), ErrorInput> {
        let _permit = self
            .advance
            .lock()
            .map_err(|_| "ACP close permit poisoned")?;
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        if facts.notification_started {
            return Err(self.close_interruption(&facts));
        }
        *self
            .protocol
            .lock()
            .map_err(|_| "ACP close protocol poisoned")? = Some(protocol);
        Ok(())
    }
    pub(super) fn register_provider_session(&self, session: &str) -> Result<(), ErrorInput> {
        let _permit = self
            .advance
            .lock()
            .map_err(|_| "ACP close permit poisoned")?;
        let mut protocol = self
            .protocol
            .lock()
            .map_err(|_| "ACP close protocol poisoned")?;
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        if facts.notification_started
            && !protocol
                .as_ref()
                .is_some_and(|protocol| protocol.contains(session))
        {
            return Err(self.close_interruption(&facts));
        }
        if let Some(protocol) = protocol.as_mut() {
            protocol.register(session);
        }
        Ok(())
    }
    pub(super) fn activate_provider_session(&self, session: &str) -> Result<bool, ErrorInput> {
        let _permit = self
            .advance
            .lock()
            .map_err(|_| "ACP close permit poisoned")?;
        self.require_work()?;
        if let Some(protocol) = self
            .protocol
            .lock()
            .map_err(|_| "ACP close protocol poisoned")?
            .as_mut()
        {
            return Ok(protocol.activate(session));
        }
        Err("ACP Session acquisition has no retained protocol owner".into())
    }
    pub(super) fn with_admission<T>(
        &self,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let _permit = self
            .advance
            .lock()
            .map_err(|_| "ACP close permit poisoned")?;
        self.require_work()?;
        work()
    }
    pub(super) fn close_protocol_until(
        &self,
        target: &str,
        deadline: Instant,
    ) -> Result<(), ErrorInput> {
        let _observer = self.join_close_call();
        let mut admitted = false;
        loop {
            match self.advance.try_lock() {
                Ok(_permit) => {
                    let mut protocol = self
                        .protocol
                        .lock()
                        .map_err(|_| "ACP close protocol poisoned")?;
                    if let Some(protocol) = protocol.as_mut() {
                        if !admitted && self.requesters.load(Ordering::Acquire) == 1 {
                            protocol.retry_failed_for(Some(target));
                        }
                        admitted = true;
                        protocol.notify_for(Some(target))?;
                        if protocol.observe_for(Some(target))? {
                            return Ok(());
                        }
                    } else {
                        return Ok(());
                    }
                }
                Err(std::sync::TryLockError::Poisoned(_)) => {
                    return Err("ACP close permit poisoned".into());
                }
                Err(std::sync::TryLockError::WouldBlock) => {}
            }
            if Instant::now() >= deadline {
                return Err("ACP Session resource release is still pending".into());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    pub(super) fn request_normal_close(self: &Arc<Self>) -> Result<(), ErrorInput> {
        self.request_normal_close_with_timeout(Duration::from_secs(2))
    }

    pub(super) fn request_normal_close_with_timeout(
        self: &Arc<Self>,
        timeout: Duration,
    ) -> Result<(), ErrorInput> {
        let _observer = self.join_close_call();
        self.prepare_normal_with_retry(!self.retained_for_commit())?;
        if self.retained_for_commit()
            && let IdleCloseState::Failed(error) = self.idle_close_state()?
        {
            return Err(error.into());
        }
        if let Err(error) = self
            .request_normal()
            .and_then(|()| self.observe_until(Instant::now() + timeout))
        {
            self.remember_failure(error)?;
            return Err(self
                .facts
                .lock()
                .map_err(|_| "ACP close facts poisoned")?
                .failure
                .clone()
                .ok_or("ACP close failure was not retained")?
                .into());
        }
        if self.is_settled() {
            Ok(())
        } else {
            self.observe_in_background()?;
            Err("ACP normal close remains pending; owner retained".into())
        }
    }
    fn notify_provider(&self) -> Result<(), ErrorInput> {
        if self.close_notified.load(Ordering::Acquire) || self.is_open() {
            return Ok(());
        }
        let mut child = match self.child.try_lock() {
            Ok(child) => child,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
            Err(_) => return Err("ACP child lock poisoned".into()),
        };
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        if facts.child_status.is_none() && !self.close_notified.load(Ordering::Acquire) {
            if let Some(child) = child.as_mut() {
                #[cfg(unix)]
                if closing::child_has_exited(child)? {
                    return Ok(());
                }
                self.provider.request_connection_close(child)?;
                self.close_notified.store(true, Ordering::Release);
            }
        }
        Ok(())
    }
    fn observe_in_background(self: &Arc<Self>) -> Result<(), ErrorInput> {
        if self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .failure
            .is_some()
        {
            return Ok(());
        }
        if self.is_settled() || self.observer_running.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        let process = Arc::clone(self);
        let continuation = std::panic::AssertUnwindSafe(Arc::clone(self));
        let finished = Arc::clone(&self.observer_running);
        let started = self.workers.start(
            "acpCloseObservation",
            false,
            std::panic::AssertUnwindSafe(move || {
                loop {
                    if let Err(input) = process.observe_once() {
                        process.remember_failure(input)?;
                        return Ok(());
                    }
                    if process.is_settled() {
                        return Ok(());
                    }
                    thread::sleep(Duration::from_millis(20));
                }
            }),
            move |_| {
                let continuation = &*continuation;
                finished.store(false, Ordering::Release);
                if matches!(continuation.idle_close_state(), Ok(IdleCloseState::Pending))
                    && let Err(error) = continuation.observe_in_background()
                {
                    if let Err(input) = continuation.remember_failure(error) {
                        let mut error = ErrorScope::named("agentTransportFailed").capture(input);
                        continuation
                            .workers
                            .record("acpCloseObservation", &mut error);
                    }
                }
            },
        );
        if started.is_err() {
            self.observer_running.store(false, Ordering::Release);
        }
        started
    }
    fn begin_retirement(self: &Arc<Self>) -> Result<(), ErrorInput> {
        let _observer = self.join_close_call();
        if !self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .notification_started
        {
            self.prepare_normal_with_retry(!self.retained_for_commit())?;
            self.request_normal()?;
        }
        self.observe_in_background()
    }
    pub(super) fn is_session_owned(&self) -> bool {
        !self.outside_session.load(Ordering::Acquire)
    }

    pub(super) fn retire_unclaimed(self: &Arc<Self>) {
        let process = std::panic::AssertUnwindSafe(Arc::clone(self));
        if let Err(error) = self.workers.start(
            "acpDraftRetirement",
            false,
            move || {
                let process = process;
                process.begin_retirement()
            },
            |_| {},
        ) {
            let mut error = ErrorScope::named("agentTransportFailed").capture(error);
            self.workers.record("acpDraftRetirement", &mut error);
        }
    }

    pub(super) fn retire(self: &Arc<Self>) {
        if let Err(error) = self.begin_retirement() {
            let mut error = ErrorScope::named("agentTransportFailed").capture(error);
            self.workers.record("acpRetirementAdmission", &mut error);
        }
    }
    fn reap_clean_retirement(&self) -> Result<bool, ErrorInput> {
        Ok(self.is_settled())
    }
    fn pending_identity(&self) -> String {
        format!(
            "{} ACP connection {} (PID {})",
            self.label, self.instance_id, self.pid
        )
    }
}
impl Drop for AcpProcess {
    fn drop(&mut self) {
        if let Ok(mut input) = self.stdin.try_lock() {
            input.take();
        }
        if let Ok(slot) = self.child.get_mut()
            && let Some(mut child) = slot.take()
        {
            if let Err(error) = self.workers.start(
                "acpLastResortWait",
                false,
                move || child.wait().map(|_| ()).map_err(ErrorInput::from),
                |_| {},
            ) {
                let mut error = ErrorScope::named("agentTransportFailed").capture(error);
                self.workers
                    .record("acpLastResortWaitAdmission", &mut error);
            }
        }
    }
}
#[cfg(all(test, unix))]
mod closing_tests;
#[cfg(all(test, unix))]
mod idle_tests;
#[cfg(all(test, target_os = "macos"))]
mod observation_tests;
#[cfg(all(test, target_os = "macos"))]
pub(super) mod ownership_tests;
#[cfg(all(test, unix))]
#[path = "../../../../../quality/cases/rust/desktop/agent_runtime/acp_process_tests.rs"]
mod tests;
