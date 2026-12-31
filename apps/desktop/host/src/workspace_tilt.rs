use sdable_core::error::ErrorInput;
pub(crate) const BUNDLE_ROOT_ENV: &str = "SDABLE_PREVIEW_BUNDLE_ROOT";
mod close;
pub(crate) use close::close_attempt;
mod launch;
mod metrics;
pub(crate) use metrics::{metrics, workload_owners};
mod ownership;
pub(crate) use ownership::{
    active_generation, has_recorded_owner, occupied_bundle_ids, occupied_component_ids,
    recorded_generation,
};
mod progress;
mod removal;
pub(crate) use removal::{SettledTiltTarget, attempt_scope, settled_attempt_target};
mod shutdown;
use sdable_core::runtime::{AttemptServiceBinding, ProjectServiceDefinition};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use shutdown::stop_engine;
pub(crate) use shutdown::{CloseMode, stop_resource_blocking};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct RunSpec {
    pub tilt_binary: PathBuf,
    pub runtime_root: PathBuf,
    pub node: PathBuf,
    pub directory: PathBuf,
    pub services: Vec<ProjectServiceDefinition>,
    pub bindings: Vec<AttemptServiceBinding>,
    pub preparation: sdable_core::runtime::WorkspacePreparation,
}

struct Session {
    tilt_binary: PathBuf,
    child: Child,
    port: u16,
    directory: PathBuf,
    resources: Vec<String>,
    peak_rss: u64,
    peak_generation: Option<String>,
    started_at: Instant,
    owner: ownership::Store,
    readers: Vec<crate::runtime_log::Drain>,
}
impl Session {
    fn observe_exit(&mut self, closing: bool) -> std::io::Result<Option<std::process::ExitStatus>> {
        use std::os::unix::process::ExitStatusExt;
        let status = self.child.try_wait()?;
        if let Some(exit) = status
            && let Some(id) =
                crate::runtime_log::host_diagnostics::crashes::generation(&self.directory)
        {
            let expected = closing && matches!(exit.signal(), Some(libc::SIGINT | libc::SIGKILL));
            crate::runtime_log::host_diagnostics::crashes::child(
                "tilt",
                id,
                self.child.id(),
                exit,
                expected,
            );
        }
        Ok(status)
    }
    fn poll_readers(&mut self) -> bool {
        self.readers
            .iter_mut()
            .fold(true, |complete, reader| reader.poll() && complete)
    }

    fn reader_diagnostics(&self) -> Option<crate::runtime_log::LogBatch> {
        let failures = self.readers.iter().filter_map(|reader| reader.failure())
            .map(|error| serde_json::json!({"code":error.code.get(), "data":error.minimal_diagnostic_data()}))
            .collect::<Vec<_>>();
        if failures.is_empty() {
            return None;
        }
        let (content, truncated) =
            crate::agents::project_tool_value(&serde_json::json!(failures), 64 * 1024);
        Some(crate::runtime_log::LogBatch {
            source: "Tilt reader diagnostics".into(),
            cursor: None,
            start: 0,
            content,
            discontinuity: truncated,
            has_more: false,
            error: None,
        })
    }
}

static SESSIONS: LazyLock<Mutex<BTreeMap<String, Session>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

pub(crate) fn logs(
    root: &Path,
    binding: &AttemptServiceBinding,
    cursors: &BTreeMap<String, crate::runtime_log::LogCursor>,
) -> Vec<crate::runtime_log::LogBatch> {
    let Some(directory) = binding.orchestration_directory.as_deref() else {
        return Vec::new();
    };
    if let Err(error) = log_directory(root, binding, directory) {
        return vec![crate::runtime_log::failure_batch(
            directory,
            "Tilt",
            cursors.get("Tilt"),
            error,
        )];
    }
    let mut logs = supervisor_logs(directory, cursors);
    let diagnostics = SESSIONS.lock().ok().and_then(|mut sessions| {
        sessions
            .get_mut(&key(binding))
            .filter(|session| session.directory == directory)
            .and_then(|session| {
                session.poll_readers();
                session.reader_diagnostics()
            })
    });
    if let Some(diagnostics) = diagnostics {
        logs.push(diagnostics);
    }
    logs
}

fn log_directory(
    root: &Path,
    binding: &AttemptServiceBinding,
    directory: &Path,
) -> Result<(), ErrorInput> {
    let expected = root
        .join("tilt")
        .join(attempt_scope(&binding.project_id, &binding.attempt_id));
    if directory.parent() != Some(expected.as_path()) || directory.file_name().is_none() {
        return Err("Tilt log generation is outside its admitted Attempt scope".into());
    }
    let canonical_scope = root
        .canonicalize()
        .map_err(ErrorInput::from)?
        .join("tilt")
        .join(attempt_scope(&binding.project_id, &binding.attempt_id));
    if directory.canonicalize().map_err(ErrorInput::from)?.parent()
        != Some(canonical_scope.as_path())
    {
        return Err("Tilt log generation resolves outside its admitted Attempt scope".into());
    }
    Ok(())
}

fn supervisor_logs(
    directory: &Path,
    cursors: &BTreeMap<String, crate::runtime_log::LogCursor>,
) -> Vec<crate::runtime_log::LogBatch> {
    [("Tilt", "tilt.log"), ("Tilt stderr", "tilt-error.log")]
        .into_iter()
        .map(|(source, file)| {
            crate::runtime_log::batch(&directory.join(file), source, cursors.get(source))
        })
        .collect()
}

#[cfg(test)]
mod log_tests;

fn key(binding: &AttemptServiceBinding) -> String {
    binding.attempt_id.as_str().into()
}
fn quoted(value: &str) -> String {
    serde_json::to_string(value).expect("string serialization")
}

pub(crate) fn tiltfile(spec: &RunSpec, executable: &Path) -> Result<String, ErrorInput> {
    let spec_path = spec.directory.join("run.json");
    let mut result = "analytics_settings(False)\ndocker_prune_settings(disable=True)\n".to_string();
    let prepare_args = [
        executable.to_string_lossy().into_owned(),
        "--sdable-workspace-worker".into(),
        spec_path.to_string_lossy().into_owned(),
        "workspace-prepare".into(),
    ];
    result.push_str(&format!(
        "local_resource('workspace-prepare', cmd={})\n",
        serde_json::to_string(&prepare_args).map_err(ErrorInput::from)?
    ));
    for service in &spec.services {
        let args = [
            executable.to_string_lossy().into_owned(),
            "--sdable-workspace-worker".into(),
            spec_path.to_string_lossy().into_owned(),
            service.id.to_string(),
        ];
        let command = serde_json::to_string(&args).map_err(ErrorInput::from)?;
        let mut probe = args.to_vec();
        probe.push("ready".into());
        let dependencies = serde_json::to_string(
            &std::iter::once("workspace-prepare".to_string())
                .chain(
                    service
                        .depends_on_service_ids
                        .iter()
                        .map(ToString::to_string),
                )
                .collect::<Vec<_>>(),
        )
        .map_err(ErrorInput::from)?;
        result.push_str(&format!("local_resource({}, serve_cmd={}, resource_deps={}, allow_parallel=True, readiness_probe=probe(exec=exec_action({}), period_secs=2))\n", quoted(service.id.as_str()), command, dependencies, serde_json::to_string(&probe).map_err(ErrorInput::from)?));
    }
    Ok(result)
}

pub(crate) type Progress = (
    String,
    sdable_core::action::ActionStepStatus,
    Option<String>,
    Option<sdable_core::error::ScopedError>,
);
pub(crate) fn start_with_progress(
    spec: RunSpec,
    bundle_root: &Path,
    mut report: impl FnMut(Progress),
) -> Result<Vec<AttemptServiceBinding>, ErrorInput> {
    start_with_executable_progress(
        spec,
        bundle_root,
        &std::env::current_exe().map_err(ErrorInput::from)?,
        &mut report,
    )
}
#[cfg(test)]
fn start_with_executable(
    spec: RunSpec,
    executable: &Path,
) -> Result<Vec<AttemptServiceBinding>, ErrorInput> {
    let bundle_root = spec.runtime_root.join("bundles");
    start_with_executable_progress(spec, &bundle_root, executable, &mut |_| {})
}
fn start_with_executable_progress(
    mut spec: RunSpec,
    bundle_root: &Path,
    executable: &Path,
    report: &mut impl FnMut(Progress),
) -> Result<Vec<AttemptServiceBinding>, ErrorInput> {
    use sdable_core::action::ActionStepStatus as Step;
    report(("runtimeRecovery".into(), Step::Active, None, None));
    let first = spec.bindings.first().ok_or("no services to orchestrate")?;
    let attempt = key(first);
    let existing = SESSIONS
        .lock()
        .map_err(|_| "Tilt session lock poisoned")?
        .get(&attempt)
        .map(|session| session.directory.clone());
    if let Some(directory) = existing {
        let prior: RunSpec = serde_json::from_slice(
            &fs::read(directory.join("run.json")).map_err(ErrorInput::from)?,
        )
        .map_err(ErrorInput::from)?;
        if prior
            .bindings
            .iter()
            .zip(&spec.bindings)
            .any(|(before, after)| before.runtime_basis_digest != after.runtime_basis_digest)
            || prior.bindings.len() != spec.bindings.len()
        {
            return Err("Cannot replace a live Attempt with a different runtime basis".into());
        }
        let observations = prior
            .bindings
            .iter()
            .map(|binding| read_binding(&directory, binding.service_id.as_str()))
            .collect::<Result<Vec<_>, _>>();
        let alive = SESSIONS
            .lock()
            .map_err(|_| "Tilt session lock poisoned")?
            .get_mut(&attempt)
            .ok_or("Tilt session disappeared")?
            .observe_exit(false)
            .map_err(ErrorInput::from)?
            .is_none();
        if alive
            && let Ok(observations) = observations
            && observations
                .iter()
                .all(|binding| binding.state == sdable_core::runtime::ServiceRuntimeState::Ready)
        {
            report(("runtimeRecovery".into(), Step::Completed, None, None));
            report((
                "tiltStartup".into(),
                Step::Skipped,
                Some("Reused verified running Tilt".into()),
                None,
            ));
            let mut pending = spec.services.iter().collect::<Vec<_>>();
            let mut done = std::collections::BTreeSet::new();
            while !pending.is_empty() {
                let index = pending
                    .iter()
                    .position(|service| {
                        service
                            .depends_on_service_ids
                            .iter()
                            .all(|id| done.contains(id.as_str()))
                    })
                    .ok_or("Invalid Service dependencies")?;
                let service = pending.remove(index);
                report((
                    sdable_core::action::startup::service_key(service.id.as_str()),
                    Step::Skipped,
                    Some("Reused ready service".into()),
                    None,
                ));
                done.insert(service.id.as_str());
            }
            return Ok(observations);
        }
        for binding in prior.bindings.iter().rev() {
            stop_resource_blocking(binding)?;
        }
    }
    let sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
    if sessions.contains_key(&attempt) {
        return Err("Attempt orchestration is already starting".into());
    }
    drop(sessions);
    let owner_path = ownership::owner_path(&spec.runtime_root, first);
    let attempt_root = owner_path.parent().ok_or("Invalid Attempt owner path")?;
    let generation = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(ErrorInput::from)?
            .as_nanos()
    );
    spec.directory = attempt_root.join(generation);
    fs::create_dir_all(attempt_root).map_err(ErrorInput::from)?;
    let owner = ownership::claim(&spec, &owner_path)?;
    report(("runtimeRecovery".into(), Step::Completed, None, None));
    report(("tiltStartup".into(), Step::Active, None, None));
    fs::create_dir_all(&spec.directory).map_err(ErrorInput::from)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&spec.directory, fs::Permissions::from_mode(0o700))
            .map_err(ErrorInput::from)?;
    }
    for binding in &mut spec.bindings {
        binding.orchestration_directory = Some(spec.directory.clone());
    }
    launch::freeze(&spec, executable)?;
    ownership::prepare(&owner, &spec)?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(ErrorInput::from)?;
    let port = listener.local_addr().map_err(ErrorInput::from)?.port();
    drop(listener);
    let child = launch::spawn(&spec, bundle_root, port, &owner)?;
    {
        let mut sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
        sessions.insert(
            attempt.clone(),
            Session {
                tilt_binary: spec.tilt_binary.clone(),
                child,
                port,
                owner,
                peak_rss: 0,
                peak_generation: None,
                started_at: Instant::now(),
                directory: spec.directory.clone(),
                readers: Vec::new(),
                resources: spec
                    .services
                    .iter()
                    .map(|service| service.id.to_string())
                    .collect(),
            },
        );
        let session = sessions
            .get_mut(&attempt)
            .ok_or("Tilt Session disappeared during reader registration")?;
        let context = serde_json::json!({"attemptId":attempt,
            "generation":spec.directory.file_name().map(|name| name.to_string_lossy())});
        if let Some(stdout) = session.child.stdout.take() {
            let mut context = context.clone();
            context["source"] = "stdout".into();
            session.readers.push(crate::runtime_log::Drain::start(
                stdout,
                spec.directory.join("tilt.log"),
                context,
            ));
        }
        if let Some(stderr) = session.child.stderr.take() {
            let mut context = context;
            context["source"] = "stderr".into();
            session.readers.push(crate::runtime_log::Drain::start(
                stderr,
                spec.directory.join("tilt-error.log"),
                context,
            ));
        }
    }
    report((
        "tiltStartup".into(),
        Step::Completed,
        Some("Tilt process started; service readiness follows".into()),
        None,
    ));
    let mut reported = std::collections::BTreeSet::new();
    let mut dependency_diagnostics = BTreeMap::new();
    let timeout = spec
        .services
        .iter()
        .map(|service| u64::from(service.timeout_seconds) + 30)
        .sum::<u64>();
    let deadline = Instant::now() + Duration::from_secs(timeout);
    loop {
        let mut bindings = spec.bindings.clone();
        for binding in &mut bindings {
            if let Ok(value) = read_binding(&spec.directory, binding.service_id.as_str()) {
                *binding = value;
            }
        }
        for service in &spec.services {
            if service.depends_on_service_ids.iter().any(|id| {
                bindings.iter().any(|binding| {
                    &binding.service_id == id
                        && binding.state == sdable_core::runtime::ServiceRuntimeState::Failed
                })
            }) {
                if let Some(binding) = bindings.iter_mut().find(|binding| {
                    binding.service_id == service.id
                        && matches!(
                            binding.state,
                            sdable_core::runtime::ServiceRuntimeState::Pending
                                | sdable_core::runtime::ServiceRuntimeState::Starting
                        )
                }) {
                    progress::dependency_failed(binding, &mut dependency_diagnostics);
                }
            }
        }
        progress::services(&spec.services, &bindings, &mut reported, report);
        let pending = bindings.iter().any(|binding| {
            matches!(
                binding.state,
                sdable_core::runtime::ServiceRuntimeState::Pending
                    | sdable_core::runtime::ServiceRuntimeState::Starting
            )
        });
        let engine_exited = SESSIONS
            .lock()
            .map_err(|_| "Tilt session lock poisoned")?
            .get_mut(&attempt)
            .ok_or("Tilt session was stopped")?
            .observe_exit(false)
            .map_err(ErrorInput::from)?
            .is_some();
        if !pending || engine_exited || Instant::now() >= deadline {
            for binding in &mut bindings {
                if matches!(
                    binding.state,
                    sdable_core::runtime::ServiceRuntimeState::Pending
                        | sdable_core::runtime::ServiceRuntimeState::Starting
                ) {
                    binding.state = sdable_core::runtime::ServiceRuntimeState::Failed;
                    binding.failure_kind = Some(if engine_exited {
                        sdable_core::runtime::ServiceFailureKind::OrchestratorFailed
                    } else {
                        sdable_core::runtime::ServiceFailureKind::ReadinessFailed
                    });
                    binding.last_error = Some(
                        if engine_exited {
                            "Tilt exited before the service became ready"
                        } else {
                            "Service is blocked by a dependency or exceeded its readiness deadline"
                        }
                        .into(),
                    );
                }
            }
            progress::services(&spec.services, &bindings, &mut reported, report);
            return Ok(bindings);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub(crate) fn read_binding(
    directory: &Path,
    service: &str,
) -> Result<AttemptServiceBinding, ErrorInput> {
    let binding: AttemptServiceBinding = serde_json::from_slice(
        &fs::read(directory.join(format!("{service}.json"))).map_err(ErrorInput::from)?,
    )
    .map_err(ErrorInput::from)?;
    if binding.failure_kind == Some(sdable_core::runtime::ServiceFailureKind::ProcessExited)
        && binding.service_id.as_str() == service
        && binding.orchestration_directory.as_deref() == Some(directory)
    {
        crate::runtime_log::host_diagnostics::crashes::service(
            directory,
            binding.project_id.as_str(),
            binding.attempt_id.as_str(),
            service,
            binding.runtime_revision,
        );
    }
    Ok(binding)
}

pub(crate) fn observe(
    binding: &AttemptServiceBinding,
) -> Result<Option<AttemptServiceBinding>, ErrorInput> {
    let mut sessions = SESSIONS.lock().map_err(|_| "Tilt session lock poisoned")?;
    let Some(session) = sessions.get_mut(&key(binding)) else {
        return Ok(None);
    };
    if let Some(exit) = session.observe_exit(false).map_err(ErrorInput::from)? {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Preview supervisor exited: {exit}"
        )));
    }
    let observed = read_binding(&session.directory, binding.service_id.as_str())?;
    Ok(Some(observed))
}

#[cfg(test)]
mod startup_tests;

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/workspace_tilt_tests.rs"]
mod tests;

fn cleanup_complete(binding: &AttemptServiceBinding) -> Result<bool, ErrorInput> {
    if binding.failure_kind == Some(sdable_core::runtime::ServiceFailureKind::CleanupFailed) {
        return Err(ErrorInput::message(
            binding
                .last_error
                .clone()
                .unwrap_or_else(|| "Service cleanup failed".into()),
        ));
    }
    Ok(matches!(
        binding.state,
        sdable_core::runtime::ServiceRuntimeState::Stopped
            | sdable_core::runtime::ServiceRuntimeState::Failed
    ))
}
