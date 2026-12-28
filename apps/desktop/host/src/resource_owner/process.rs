use sdable_core::{
    error::ErrorInput,
    managed_storage::{Identity, ManagedJson, read_current_typed as read_current},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[cfg(unix)]
use std::io::Write;
mod api;
mod observation;
mod os_process;
pub(crate) use observation::{ResourceObservations, observations_for_attempt};
pub(crate) use os_process::group_members_in;
#[cfg(test)]
pub(crate) use os_process::stop_group as stop_owned_group;
pub(crate) use os_process::{group_members as owned_group_members, process_identity};
mod protocol;
mod removal;
mod settlement;
pub use api::{inspect, observe, prepare, stop, ticket_for_scope, validate_current};
pub(crate) use api::{scope_for_ticket, spawn_process, validate_active};
pub use os_process::ProcessMember;
use os_process::{group_members, stop_group};
pub(crate) use protocol::{close_helpers, protocol_command, run_settled, spawn_protocol};
pub(crate) use removal::{
    SettledRunTarget, cleanup_unpublished_scope, directories, scopes_for_attempt,
    scopes_for_attempt_outcomes, scopes_for_project, settled_run_target,
};
pub(crate) use settlement::observe_run_settled;

pub(super) const KIND: &str = "preview-resource-process";
pub(super) const SCHEMA_VERSION: u32 = 1;
#[cfg(unix)]
const GATE: &str = r#"IFS= read -r decision && [ "$decision" = "GO" ] || exit 125; exec "$@""#;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceTicket {
    pub record_path: PathBuf,
    pub generation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceContext {
    pub resource_host_path: PathBuf,
    pub resource_ticket: ResourceTicket,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceScope {
    pub record_path: PathBuf,
    pub run_directory: PathBuf,
    pub workspace: PathBuf,
    pub project_id: String,
    pub attempt_id: String,
    pub service_id: String,
    pub runtime_revision: u64,
    pub orchestration_directory: Option<PathBuf>,
    pub run_generation: Option<String>,
}

impl ResourceScope {
    pub(crate) fn generation_for(
        revision: u64,
        orchestration: Option<&Path>,
        generation: Option<&str>,
    ) -> String {
        match orchestration {
            Some(path) => format!("{revision}:{}", path.display()),
            None => format!("{revision}:{}", generation.unwrap_or_default()),
        }
    }

    pub fn generation(&self) -> String {
        Self::generation_for(
            self.runtime_revision,
            self.orchestration_directory.as_deref(),
            self.run_generation.as_deref(),
        )
    }
    pub(crate) fn run_id(&self) -> String {
        sdable_core::runtime_instance::scoped_run_id(&self.attempt_id, &self.service_id)
    }
    pub fn ticket(&self) -> ResourceTicket {
        ResourceTicket {
            record_path: self.record_path.clone(),
            generation: self.generation(),
        }
    }
    fn identity(&self) -> Result<Identity, ErrorInput> {
        let key = self
            .run_directory
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Invalid Preview run directory")?;
        Ok(Identity::runtime(KIND, key, SCHEMA_VERSION))
    }
    pub(crate) fn validate_identity(&self) -> Result<(), ErrorInput> {
        if !self.record_path.is_absolute()
            || !self.run_directory.is_absolute()
            || !self.workspace.is_absolute()
            || self
                .orchestration_directory
                .as_ref()
                .is_some_and(|path| !path.is_absolute())
            || (self.record_path != self.run_directory.join("resource-owner.json")
                && !protocol::valid_helper_path(&self.record_path, &self.run_directory))
            || self.run_directory.file_name().and_then(|s| s.to_str())
                != Some(native_filesystem::run_component(&self.run_id()).as_str())
            || self.project_id.is_empty()
            || self.attempt_id.is_empty()
            || self.service_id.is_empty()
            || self.runtime_revision == 0
        {
            return Err("Invalid Preview resource scope".into());
        }
        for directory in self.run_directory.ancestors().take(3) {
            match fs::symlink_metadata(directory) {
                Ok(metadata) if metadata.is_dir() && !native_filesystem::is_link(&metadata) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
                Ok(_) => return Err("Preview resource directory is redirected or unknown".into()),
            }
        }
        Ok(())
    }
    fn validate(&self) -> Result<(), ErrorInput> {
        self.validate_identity()?;
        if self.orchestration_directory.is_none()
            && self
                .run_generation
                .as_ref()
                .is_none_or(|value| value.trim().is_empty())
        {
            return Err("Invalid Preview resource scope".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessIdentity {
    pub supervisor_pid: u32,
    pub supervisor_started_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResourcePhase {
    Prepared,
    Spawned,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResourceRecord {
    scope: ResourceScope,
    generation: String,
    phase: ResourcePhase,
    process: Option<ProcessIdentity>,
}

fn valid(record: &ResourceRecord) -> Result<(), ErrorInput> {
    record.scope.validate()?;
    if record.generation != record.scope.generation()
        || (record.scope.record_path != record.scope.run_directory.join("resource-owner.json")
            && record.process.as_ref().is_some_and(|process| {
                protocol::helper_path(&record.scope, process) != record.scope.record_path
            }))
        || match record.phase {
            ResourcePhase::Spawned => record.process.is_none(),
            _ => record.process.is_some(),
        }
    {
        return Err("Invalid Preview resource record".into());
    }
    Ok(())
}

fn read(ticket: &ResourceTicket) -> Result<ResourceRecord, ErrorInput> {
    let directory = protocol::run_directory_for(&ticket.record_path)?;
    let key = directory
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid resource ticket key")?;
    let snapshot = read_current(
        &ticket.record_path,
        &Identity::runtime(KIND, key, SCHEMA_VERSION),
        valid,
    )
    .map_err(ErrorInput::from)?;
    if snapshot.value.generation != ticket.generation
        || snapshot.value.scope.record_path != ticket.record_path
    {
        return Err("Preview resource generation mismatch".into());
    }
    Ok(snapshot.value)
}

fn open(ticket: &ResourceTicket) -> Result<ManagedJson<ResourceRecord>, ErrorInput> {
    let directory = protocol::run_directory_for(&ticket.record_path)?;
    let key = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid resource ticket key")?;
    let owner = ManagedJson::open_typed(
        &ticket.record_path,
        Identity::runtime(KIND, key, SCHEMA_VERSION),
        valid,
    )
    .map_err(ErrorInput::from)?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    if current.value.generation != ticket.generation
        || current.value.scope.record_path != ticket.record_path
    {
        return Err("Preview resource generation mismatch".into());
    }
    Ok(owner)
}

fn isolation_settled(directory: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(directory.join("isolation-owner.json")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(false),
    }
}

fn prepare_raw(scope: ResourceScope) -> Result<ResourceTicket, ErrorInput> {
    scope.validate()?;
    fs::create_dir_all(&scope.run_directory).map_err(ErrorInput::from)?;
    let ticket = scope.ticket();
    let record = ResourceRecord {
        scope: scope.clone(),
        generation: ticket.generation.clone(),
        phase: ResourcePhase::Prepared,
        process: None,
    };
    if scope.record_path.exists() {
        let owner = open(&ResourceTicket {
            record_path: scope.record_path.clone(),
            generation: read_current(&scope.record_path, &scope.identity()?, valid)
                .map_err(ErrorInput::from)?
                .value
                .generation,
        })?;
        let previous = owner.verified_snapshot().map_err(ErrorInput::from)?;
        if previous.value.generation == ticket.generation && previous.value.scope == scope {
            return Ok(ticket);
        }
        if previous.value.phase != ResourcePhase::Stopped {
            return Err("Previous Preview resource generation is unsettled".into());
        }
        // A stopped process may still own external resources. Keep the
        // original ticket available until its durable owner has settled.
        if !isolation_settled(&scope.run_directory)? {
            return Err("Previous Preview isolation generation is unsettled".into());
        }
        if !protocol::helpers_settled(&scope.run_directory)? {
            return Err("Previous Preview helper generation is unsettled".into());
        }
        if previous.value.generation == ticket.generation {
            return Err("Preview resource generation has different ownership".into());
        }
        owner
            .update(&previous.revision, |slot| {
                *slot = record;
                Ok(())
            })
            .map_err(ErrorInput::from)?;
    } else {
        require_unpublished_run(&scope.run_directory)?;
        ManagedJson::create_typed(&scope.record_path, scope.identity()?, record, valid)
            .map_err(ErrorInput::from)?;
    }
    Ok(ticket)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResourceView {
    pub phase: ResourcePhase,
    pub generation: String,
    pub process: Option<ProcessIdentity>,
    pub members: Vec<ProcessMember>,
}

#[cfg(windows)]
pub(crate) fn active_job(ticket: &ResourceTicket) -> Result<process_supervisor::Group, ErrorInput> {
    let record = read(ticket)?;
    if record.phase != ResourcePhase::Spawned {
        return Err("Preview resource is not running".into());
    }
    let process = record.process.ok_or("Missing Preview process identity")?;
    process_supervisor::Group::reopen(
        process.supervisor_pid,
        &process.supervisor_started_at,
        false,
    )?
    .ok_or_else(|| "Preview service job has exited".into())
}

fn observe_raw(ticket: &ResourceTicket) -> Result<ResourceView, ErrorInput> {
    let record = read(ticket)?;
    let members = match &record.process {
        Some(process) => group_members(process)?,
        None => Vec::new(),
    };
    Ok(ResourceView {
        phase: record.phase,
        generation: record.generation,
        process: record.process,
        members,
    })
}

pub(super) fn record_path_for_run(run_directory: &Path) -> Result<Option<PathBuf>, ErrorInput> {
    let record_path = run_directory.join("resource-owner.json");
    match fs::symlink_metadata(&record_path) {
        Ok(_) => Ok(Some(record_path)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            require_unpublished_run(run_directory)?;
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

fn require_unpublished_run(run_directory: &Path) -> Result<(), ErrorInput> {
    for file in ["process.json", "service.json", "isolation-owner.json"] {
        match fs::symlink_metadata(run_directory.join(file)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(_) => {
                return Err(
                    "Preview resource has no durable owner; original files retained".into(),
                );
            }
        }
    }
    Ok(())
}

fn ticket_for_scope_raw(scope: &ResourceScope) -> Result<ResourceTicket, ErrorInput> {
    let record = read_current(&scope.record_path, &scope.identity()?, valid)
        .map_err(ErrorInput::from)?
        .value;
    if record.scope != *scope {
        return Err("Preview resource scope does not match current owner".into());
    }
    Ok(scope.ticket())
}

fn inspect_raw(run_directory: &Path) -> Result<Option<ResourceView>, ErrorInput> {
    let Some(record_path) = record_path_for_run(run_directory)? else {
        return Ok(None);
    };
    let key = run_directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Preview run directory")?;
    let record = read_current(
        &record_path,
        &Identity::runtime(KIND, key, SCHEMA_VERSION),
        valid,
    )
    .map_err(ErrorInput::from)?
    .value;
    observe_raw(&ResourceTicket {
        record_path,
        generation: record.generation,
    })
    .map(Some)
}

fn validate_current_raw(run_directory: &Path) -> Result<(), ErrorInput> {
    let key = run_directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Preview run directory")?;
    read_current::<ResourceRecord>(
        &run_directory.join("resource-owner.json"),
        &Identity::runtime(KIND, key, SCHEMA_VERSION),
        valid,
    )
    .map_err(ErrorInput::from)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseMode {
    Normal,
    Explicit,
}

fn stop_raw(ticket: &ResourceTicket, mode: CloseMode) -> Result<bool, ErrorInput> {
    let owner = open(ticket)?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    if current.value.phase == ResourcePhase::Stopped {
        return Ok(true);
    }
    if let Some(process) = &current.value.process {
        if !stop_group(process, mode)? {
            return Ok(false);
        }
    }
    owner
        .update(&current.revision, |record| {
            if record.generation != ticket.generation {
                return Err("Preview resource generation changed".into());
            }
            record.phase = ResourcePhase::Stopped;
            record.process = None;
            Ok(())
        })
        .map_err(ErrorInput::from)?;
    Ok(true)
}

fn spawn_process_raw(
    ticket: &ResourceTicket,
    command: &str,
    cwd: &Path,
    env: &[(String, String)],
    log_path: &Path,
) -> Result<ProcessIdentity, ErrorInput> {
    spawn_process_inner(ticket, command, cwd, env, log_path, false)
}

fn spawn_process_inner(
    ticket: &ResourceTicket,
    command: &str,
    cwd: &Path,
    env: &[(String, String)],
    log_path: &Path,
    fail_before_go: bool,
) -> Result<ProcessIdentity, ErrorInput> {
    let owner = open(ticket)?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    if current.value.phase != ResourcePhase::Prepared || current.value.process.is_some() {
        return Err("Preview resource is not prepared for a new process".into());
    }
    let workspace = current
        .value
        .scope
        .workspace
        .canonicalize()
        .map_err(ErrorInput::from)?;
    let cwd = cwd.canonicalize().map_err(ErrorInput::from)?;
    if !cwd.starts_with(&workspace) {
        return Err("Preview process directory escapes workspace".into());
    }
    let run = current
        .value
        .scope
        .run_directory
        .canonicalize()
        .map_err(ErrorInput::from)?;
    let log_parent = log_path
        .parent()
        .ok_or("Invalid Preview log path")?
        .canonicalize()
        .map_err(ErrorInput::from)?;
    if log_parent != run || log_path.file_name().is_none() {
        return Err("Preview log path escapes run directory".into());
    }
    match fs::symlink_metadata(log_path) {
        Ok(m) if m.is_file() && !native_filesystem::is_link(&m) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
        _ => return Err("Preview log file is redirected".into()),
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(ErrorInput::from)?;
    #[cfg(unix)]
    let mut launched = {
        let mut launch = Command::new("/bin/sh");
        launch
            .args(["-c", GATE, "sdable-preview-gate", "/bin/sh", "-c", command])
            .stdin(Stdio::piped());
        launch
    };
    #[cfg(windows)]
    let mut launched = {
        let argv: Vec<String> = serde_json::from_str(command).map_err(ErrorInput::from)?;
        let program = Path::new(argv.first().ok_or("Missing Preview executable")?);
        if !program.is_absolute()
            || !program
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(std::ffi::OsStr::new("exe")))
        {
            return Err("Preview requires an absolute native executable".into());
        }
        let mut launch = Command::new(program);
        launch.args(&argv[1..]).stdin(Stdio::null());
        launch
    };
    launched
        .current_dir(cwd)
        .env_clear()
        .envs(env.iter().cloned())
        .env_remove("SDABLE_PREVIEW_LAUNCH_PIPE")
        .stdout(Stdio::from(log.try_clone().map_err(ErrorInput::from)?))
        .stderr(Stdio::from(log));
    let mut child =
        crate::control_plane::process::spawn_service(&mut launched).map_err(ErrorInput::from)?;
    #[cfg(unix)]
    let Some(mut gate) = child.stdin.take() else {
        let primary = ErrorInput::from("Preview process gate is unavailable");
        return Err(reap_failed_launch(ticket, child, primary));
    };
    let pid = child.id();
    let result = (|| -> Result<ProcessIdentity, ErrorInput> {
        #[cfg(unix)]
        let identity = process_identity(pid)?;
        #[cfg(windows)]
        let (identity, activation) = {
            let (receipt, activation) = crate::control_plane::process::pending_service(&child)?;
            (
                ProcessIdentity {
                    supervisor_pid: pid,
                    supervisor_started_at: receipt,
                },
                activation,
            )
        };
        owner
            .update(&current.revision, |record| {
                record.phase = ResourcePhase::Spawned;
                record.process = Some(identity.clone());
                Ok(())
            })
            .map_err(ErrorInput::from)?;
        owner.verified_snapshot().map_err(ErrorInput::from)?;
        if fail_before_go {
            return Err("Injected Preview registration failure before GO".into());
        }
        #[cfg(windows)]
        activation.resume().map_err(ErrorInput::from)?;
        #[cfg(unix)]
        gate.write_all(b"GO\n").map_err(ErrorInput::from)?;
        Ok(identity)
    })();
    match result {
        Ok(identity) => Ok(identity),
        Err(primary) => {
            #[cfg(unix)]
            drop(gate);
            Err(reap_failed_launch(ticket, child, primary))
        }
    }
}

fn reap_failed_launch(
    ticket: &ResourceTicket,
    child: std::process::Child,
    primary: ErrorInput,
) -> ErrorInput {
    let mut failures = vec![primary];
    match read(ticket) {
        Ok(record) => {
            if let Some(process) = record.process.filter(|p| p.supervisor_pid == child.id()) {
                if let Err(error) = stop_group(&process, CloseMode::Explicit) {
                    failures.push(error);
                }
            }
        }
        Err(error) => failures.push(error),
    }
    let failure = if failures.len() == 1 {
        failures.remove(0)
    } else {
        ErrorInput::combined(
            "Preview registration failed and cleanup also failed",
            failures,
        )
    };
    crate::control_plane::process::rollback_launch(child, failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, time::Duration};

    fn scope(root: &Path) -> ResourceScope {
        let run_directory = root
            .join("runtime/attempts")
            .join(native_filesystem::run_component("attempt::service"));
        let workspace = root.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        let orchestration_directory = root.join("runtime/tilt/generation");
        ResourceScope {
            record_path: run_directory.join("resource-owner.json"),
            run_directory,
            workspace,
            project_id: "project".into(),
            attempt_id: "attempt".into(),
            service_id: "service".into(),
            runtime_revision: 1,
            orchestration_directory: Some(orchestration_directory),
            run_generation: None,
        }
    }

    #[test]
    fn workspace_roots_survive_protocol_round_trip_without_accessing_the_share() {
        let root = tempfile::tempdir().unwrap();
        let mut resource = scope(root.path());
        #[cfg(windows)]
        let absolute = [
            r"C:\项目 1",
            r"\\server\share\项目 1",
            r"\\?\UNC\server\share\项目 1",
        ];
        #[cfg(unix)]
        let absolute = ["/Volumes/shared/项目 1"];
        for path in absolute {
            resource.workspace = path.into();
            let bytes = serde_json::to_vec(&resource).unwrap();
            let decoded: ResourceScope = serde_json::from_slice(&bytes).unwrap();
            decoded.validate_identity().unwrap();
            assert_eq!(decoded.workspace.as_os_str(), std::ffi::OsStr::new(path));
        }
        for path in [r"C:relative", r"\rooted", "relative"] {
            resource.workspace = path.into();
            assert!(resource.validate_identity().is_err());
        }
    }

    #[test]
    fn same_generation_is_recovered_and_stale_ticket_cannot_stop_it() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        let ticket = prepare(scope.clone()).unwrap();
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(&ticket.record_path).unwrap()).unwrap();
        assert_eq!(persisted["kind"], "preview-resource-process");
        assert_eq!(persisted["schemaVersion"], 1);
        assert!(persisted["data"].get("imported").is_none());
        assert!(persisted["data"].get("container").is_none());
        assert_eq!(ticket_for_scope(&scope).unwrap(), ticket);
        assert_eq!(prepare(scope).unwrap(), ticket);
        assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Prepared);
        let stale = ResourceTicket {
            generation: "older".into(),
            ..ticket.clone()
        };
        assert!(stop(&stale, CloseMode::Explicit).is_err());
        assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Prepared);
    }

    #[test]
    fn project_preparation_preserves_retired_records_and_resource_operations_reject_them() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        let runtime = root.path().join("runtime");
        let project = sdable_core::ProjectId::from("project".to_owned());
        fs::create_dir_all(&scope.run_directory).unwrap();
        let retired = scope.run_directory.join("process.json");
        let bytes = br#"{"supervisorPid":234,"supervisorStartedAt":"started","runId":"attempt::service","ready":true}"#;
        fs::write(&retired, bytes).unwrap();
        crate::attempt_runtime_removal::prepare_project(&runtime, &project).unwrap();
        assert!(inspect(&scope.run_directory).is_err());
        assert!(prepare(scope.clone()).is_err());
        assert!(!scope.record_path.exists());
        assert_eq!(fs::read(&retired).unwrap(), bytes);
        fs::remove_file(retired).unwrap();

        let ticket = prepare(scope.clone()).unwrap();
        crate::attempt_runtime_removal::prepare_project(&runtime, &project).unwrap();
        let mut record: serde_json::Value =
            serde_json::from_slice(&fs::read(&ticket.record_path).unwrap()).unwrap();
        let mut retired_owner = record.clone();
        retired_owner["data"]["imported"] = serde_json::Value::Null;
        record["schemaVersion"] = serde_json::json!(2);
        for unknown in [retired_owner, record] {
            let bytes = serde_json::to_vec(&unknown).unwrap();
            fs::write(&ticket.record_path, &bytes).unwrap();
            crate::attempt_runtime_removal::prepare_project(&runtime, &project).unwrap();
            assert!(stop(&ticket, CloseMode::Explicit).is_err());
            assert_eq!(fs::read(&ticket.record_path).unwrap(), bytes);
        }
    }

    #[cfg(windows)]
    fn fixture_command(script: &str) -> String {
        let node = Command::new("node")
            .args(["-p", "process.execPath"])
            .output()
            .unwrap();
        assert!(node.status.success());
        serde_json::to_string(&[String::from_utf8(node.stdout).unwrap().trim(), "-e", script])
            .unwrap()
    }

    #[test]
    fn registered_process_is_observed_and_stopped_by_persistent_identity() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        let ticket = prepare(scope.clone()).unwrap();
        let log = scope.run_directory.join("runtime.log");
        let identity = spawn_process(
            &ticket,
            #[cfg(unix)]
            "exec /bin/sleep 30",
            #[cfg(windows)]
            &fixture_command("setTimeout(() => {}, 30000)"),
            &scope.workspace,
            #[cfg(unix)]
            &[("PATH".into(), "/usr/bin:/bin".into())],
            #[cfg(windows)]
            &[("SystemRoot".into(), std::env::var("SystemRoot").unwrap())],
            &log,
        )
        .unwrap();
        assert!(identity.supervisor_pid > 1);
        let view = observe(&ticket).unwrap();
        assert_eq!(view.phase, ResourcePhase::Spawned);
        assert_eq!(view.process, Some(identity.clone()));
        assert!(!view.members.is_empty());
        assert!(
            group_members(&ProcessIdentity {
                supervisor_started_at: "reused-pid".into(),
                ..identity.clone()
            })
            .is_err()
        );
        assert!(stop(&ticket, CloseMode::Explicit).unwrap());
        assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Stopped);
        assert!(stop(&ticket, CloseMode::Explicit).unwrap());
    }

    #[test]
    fn old_ticket_cannot_observe_or_stop_new_generation() {
        let root = tempfile::tempdir().unwrap();
        let first = scope(root.path());
        let old = prepare(first.clone()).unwrap();
        assert!(stop(&old, CloseMode::Explicit).unwrap());
        let mut next = first;
        next.orchestration_directory = Some(root.path().join("runtime/tilt/next-generation"));
        let current = prepare(next).unwrap();
        assert_ne!(old.generation, current.generation);
        assert!(observe(&old).is_err());
        assert!(stop(&old, CloseMode::Explicit).is_err());
        assert_eq!(
            inspect(current.record_path.parent().unwrap())
                .unwrap()
                .unwrap()
                .phase,
            ResourcePhase::Prepared
        );
        assert_eq!(observe(&current).unwrap().phase, ResourcePhase::Prepared);
    }

    #[test]
    fn normal_stop_keeps_owner_pending_until_process_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        let ticket = prepare(scope.clone()).unwrap();
        let log = scope.run_directory.join("runtime.log");
        spawn_process(
            &ticket,
            #[cfg(unix)]
            "trap '' TERM; exec /bin/sleep 30",
            #[cfg(windows)]
            &fixture_command("setTimeout(() => {}, 30000)"),
            &scope.workspace,
            #[cfg(unix)]
            &[("PATH".into(), "/usr/bin:/bin".into())],
            #[cfg(windows)]
            &[("SystemRoot".into(), std::env::var("SystemRoot").unwrap())],
            &log,
        )
        .unwrap();
        thread::sleep(Duration::from_millis(200));
        assert!(!stop(&ticket, CloseMode::Normal).unwrap());
        assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Spawned);
        assert!(stop(&ticket, CloseMode::Explicit).unwrap());
    }

    #[test]
    fn failed_registration_reaps_gate_without_starting_command() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        let ticket = prepare(scope.clone()).unwrap();
        let marker = scope.workspace.join("executed");
        let log = scope.run_directory.join("runtime.log");
        #[cfg(windows)]
        let command = fixture_command("require('node:fs').writeFileSync('executed', 'unexpected')");
        #[cfg(unix)]
        let command = format!("touch '{}'", marker.display());
        assert!(
            spawn_process_inner(
                &ticket,
                &command,
                &scope.workspace,
                #[cfg(unix)]
                &[("PATH".into(), "/usr/bin:/bin".into())],
                #[cfg(windows)]
                &[("SystemRoot".into(), std::env::var("SystemRoot").unwrap())],
                &log,
                true,
            )
            .is_err()
        );
        assert!(!marker.exists());
        assert_eq!(observe(&ticket).unwrap().phase, ResourcePhase::Spawned);
        assert!(stop(&ticket, CloseMode::Explicit).unwrap());
    }

    #[test]
    fn resource_lease_probe() {
        let Ok(path) = std::env::var("SDABLE_RESOURCE_LOCK_PROBE") else {
            return;
        };
        let path = PathBuf::from(path);
        let key = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        let result = ManagedJson::<ResourceRecord>::open_typed(
            &path,
            Identity::runtime(KIND, key, SCHEMA_VERSION),
            valid,
        );
        assert!(matches!(
            result,
            Err(sdable_core::managed_storage::StorageError::Busy)
        ));
    }

    #[test]
    fn writer_lease_excludes_another_host_process() {
        let root = tempfile::tempdir().unwrap();
        let ticket = prepare(scope(root.path())).unwrap();
        let owner = open(&ticket).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "resource_owner::process::tests::resource_lease_probe",
            ])
            .env("SDABLE_RESOURCE_LOCK_PROBE", &ticket.record_path)
            .status()
            .unwrap();
        assert!(status.success());
        drop(owner);
        assert!(stop(&ticket, CloseMode::Explicit).unwrap());
    }
}
