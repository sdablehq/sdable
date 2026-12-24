use super::shutdown::CloseMode;
use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::managed_storage::{Identity, ManagedJson, StorageError, read_current};

mod generation;
pub(super) use generation::{RecordedObservation, recorded_observation};
pub(crate) use generation::{active_generation, recorded_generation};
mod pending;
mod unpublished;
use std::{collections::BTreeSet, io::ErrorKind};
pub(super) use unpublished::cleanup as cleanup_unpublished;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Phase {
    Prepared,
    Spawned,
    Stopped,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Owner {
    pub(super) phase: Phase,
    pid: Option<u32>,
    #[cfg(windows)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    job: Option<WindowsOwner>,
    pub(super) tiltfile: PathBuf,
    pub(super) attempt_id: String,
}
#[cfg(windows)]
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WindowsOwner {
    host: u32,
    birth: u64,
    receipt: String,
}

pub(super) type Store = ManagedJson<Owner>;

fn scope(binding: &AttemptServiceBinding) -> String {
    super::removal::attempt_scope(&binding.project_id, &binding.attempt_id)
}

pub(super) fn owner_path(root: &Path, binding: &AttemptServiceBinding) -> PathBuf {
    root.join("tilt").join(scope(binding)).join("owner.json")
}
fn identity_for(path: &Path) -> Result<Identity, ErrorInput> {
    let scope = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or("Invalid Tilt owner scope")?;
    if scope.len() != 64 || !scope.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid Tilt owner scope".into());
    }
    Ok(Identity::runtime("tilt-owner", scope, 1))
}
fn validate(owner: &Owner) -> Result<(), String> {
    if owner.attempt_id.is_empty()
        || !owner.tiltfile.is_absolute()
        || owner.tiltfile.file_name().is_none_or(|s| s != "Tiltfile")
        || match owner.phase {
            Phase::Spawned => owner.pid.is_none_or(|p| p < 2),
            _ => owner.pid.is_some(),
        }
    {
        return Err("Invalid Tilt ownership receipt".into());
    }
    Ok(())
}
pub(super) fn open(path: &Path, root: &Path) -> Result<Store, ErrorInput> {
    Store::open_checked(path, identity_for(path)?, validate, |_| {
        pending::require_tilt_ready(root, path).map_err(StorageError::validation)
    })
    .map_err(|error| {
        let detail = format!(
            "Invalid Tilt ownership receipt; explicit storage maintenance may be required: {error}"
        );
        ErrorInput::from(error).context(detail)
    })
}
pub(super) fn claim(spec: &RunSpec, path: &Path) -> Result<Store, ErrorInput> {
    let first = spec.bindings.first().ok_or("Missing Attempt scope")?;
    let store = if path.exists() {
        open(path, &spec.runtime_root)?
    } else {
        Store::create_checked(
            path,
            identity_for(path)?,
            Owner {
                phase: Phase::Stopped,
                pid: None,
                #[cfg(windows)]
                job: None,
                tiltfile: spec.directory.join("Tiltfile"),
                attempt_id: first.attempt_id.as_str().to_owned(),
            },
            validate,
            |_| {
                pending::require_tilt_ready(&spec.runtime_root, path)
                    .map_err(StorageError::validation)
            },
        )
        .map_err(ErrorInput::from)?
    };
    recover(spec, &store)?;
    Ok(store)
}
pub(crate) fn has_recorded_owner(binding: &AttemptServiceBinding, root: &Path) -> bool {
    recorded(&owner_path(root, binding))
}
pub(super) fn recorded(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    identity_for(path)
        .and_then(|id| read_current::<Owner>(path, &id, validate).map_err(ErrorInput::from))
        .map_or(true, |s| s.value.phase != Phase::Stopped)
}
pub(crate) fn occupied_bundle_ids(root: &Path) -> Result<BTreeSet<String>, ErrorInput> {
    let mut occupied = occupied_component_ids(root)?;
    occupied.remove("tilt");
    Ok(occupied)
}

pub(crate) fn occupied_component_ids(root: &Path) -> Result<BTreeSet<String>, ErrorInput> {
    let tilt = root.join("tilt");
    let scopes = match fs::read_dir(&tilt) {
        Ok(scopes) => scopes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(ErrorInput::from(error)),
    };
    let mut occupied = BTreeSet::new();
    for scope in scopes {
        let path = scope.map_err(ErrorInput::from)?.path().join("owner.json");
        match fs::symlink_metadata(&path) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(ErrorInput::from(error)),
        }
        let owner = read_current::<Owner>(&path, &identity_for(&path)?, validate)
            .map_err(ErrorInput::from)?
            .value;
        if owner.phase == Phase::Stopped {
            continue;
        }
        occupied.insert("tilt".into());
        let directory = owner.tiltfile.parent().ok_or("Invalid Tilt generation")?;
        let spec: RunSpec = serde_json::from_slice(
            &fs::read(directory.join("run.json")).map_err(ErrorInput::from)?,
        )
        .map_err(ErrorInput::from)?;
        occupied.extend(
            spec.services
                .iter()
                .map(|service| service.bundle.id.clone()),
        );
    }
    Ok(occupied)
}

pub(super) fn prepare(store: &Store, spec: &RunSpec) -> Result<(), ErrorInput> {
    let snapshot = store.verified_snapshot().map_err(ErrorInput::from)?;
    if snapshot.value.phase != Phase::Stopped {
        return Err("Tilt owner has not completed cleanup".into());
    }
    store
        .update(&snapshot.revision, |owner| {
            *owner = Owner {
                phase: Phase::Prepared,
                pid: None,
                #[cfg(windows)]
                job: None,
                tiltfile: spec.directory.join("Tiltfile"),
                attempt_id: spec.bindings[0].attempt_id.as_str().to_owned(),
            };
            Ok(())
        })
        .map_err(ErrorInput::from)?;
    Ok(())
}
pub(super) fn record_pid(
    store: &Store,
    pid: u32,
    #[cfg(windows)] receipt: String,
) -> Result<(), ErrorInput> {
    let snapshot = store.verified_snapshot().map_err(ErrorInput::from)?;
    #[cfg(windows)]
    let job = {
        let host = std::process::id();
        let birth = process_supervisor::live_birth(host)?.ok_or("Tilt Host is unavailable")?;
        WindowsOwner {
            host,
            birth,
            receipt,
        }
    };
    if snapshot.value.phase != Phase::Prepared {
        return Err("Tilt launch was not prepared".into());
    }
    store
        .update(&snapshot.revision, |owner| {
            owner.phase = Phase::Spawned;
            owner.pid = Some(pid);
            #[cfg(windows)]
            {
                owner.job = Some(job);
            }
            Ok(())
        })
        .map_err(ErrorInput::from)?;
    Ok(())
}
pub(super) fn stopped(store: &Store) -> Result<(), ErrorInput> {
    let snapshot = store.verified_snapshot().map_err(ErrorInput::from)?;
    store
        .update(&snapshot.revision, |owner| {
            owner.phase = Phase::Stopped;
            owner.pid = None;
            #[cfg(windows)]
            {
                owner.job = None;
            }
            Ok(())
        })
        .map_err(ErrorInput::from)?;
    Ok(())
}
#[cfg(unix)]
fn process_identity_command(pid: u32) -> Command {
    let mut command = Command::new("/bin/ps");
    command.args(["-p", &pid.to_string(), "-o", "ppid=,pgid=,lstart=,command="]);
    command.env("LC_ALL", "C");
    command
}
#[cfg(unix)]
fn process_identity(pid: u32) -> Result<Option<String>, ErrorInput> {
    let output = process_identity_command(pid)
        .output()
        .map_err(ErrorInput::from)?;
    if !output.status.success() {
        if output.status.code() == Some(1) && output.stdout.is_empty() {
            return Ok(None);
        }
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Cannot verify Tilt process: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(Some(
        String::from_utf8_lossy(&output.stdout).trim().to_string(),
    ))
}
#[cfg(unix)]
pub(super) fn wait_group_stopped_until(pid: u32, deadline: Instant) -> Result<bool, ErrorInput> {
    #[cfg(unix)]
    {
        loop {
            let alive = unsafe { libc::kill(-(pid as i32), 0) } == 0;
            if !alive {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(ErrorInput::from(error));
                }
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[cfg(windows)]
fn windows_group(store: &Store, pid: u32) -> Result<Option<process_supervisor::Group>, ErrorInput> {
    let owner = store.verified_snapshot().map_err(ErrorInput::from)?.value;
    if owner.pid != Some(pid) {
        return Err("Unexpected Tilt process owner".into());
    }
    let job = owner.job.ok_or("Missing Windows Tilt Job receipt")?;
    if job.host != std::process::id()
        && process_supervisor::live_birth(job.host)? == Some(job.birth)
    {
        return Err("Tilt is owned by another live Host".into());
    }
    process_supervisor::Group::reopen(pid, &job.receipt, true).map_err(ErrorInput::from)
}

#[cfg(windows)]
pub(super) fn close_windows(
    store: &Store,
    pid: u32,
    mode: CloseMode,
    deadline: Instant,
) -> Result<bool, ErrorInput> {
    let Some(group) = windows_group(store, pid)? else {
        return Ok(true);
    };
    // Normal retirement is admitted only after all resources were disabled
    // and settled. A healthy idle Tilt daemon otherwise never exits on Windows.
    if mode == CloseMode::Normal {
        let grace = deadline.min(Instant::now() + Duration::from_secs(1));
        while Instant::now() < grace {
            if group.is_empty()? {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    group.force(deadline).map_err(ErrorInput::from)
}
fn recover(spec: &RunSpec, store: &Store) -> Result<(), ErrorInput> {
    if recover_mode(spec, store, CloseMode::Explicit)? {
        Ok(())
    } else {
        Err("Tilt descendants remain; ownership receipt retained".into())
    }
}
pub(super) fn recover_mode(
    spec: &RunSpec,
    store: &Store,
    mode: CloseMode,
) -> Result<bool, ErrorInput> {
    let owner = store.verified_snapshot().map_err(ErrorInput::from)?.value;
    if owner.phase == Phase::Stopped {
        return Ok(true);
    }
    let first = spec.bindings.first().ok_or("Missing Attempt scope")?;
    let directory = owner.tiltfile.parent().ok_or("Invalid Tiltfile path")?;
    if owner.attempt_id != first.attempt_id.as_str()
        || store.path() != owner_path(&spec.runtime_root, first)
        || directory.parent() != store.path().parent()
    {
        return Err("Tilt ownership scope mismatch; recovery refused".into());
    }
    let prior: RunSpec =
        serde_json::from_slice(&fs::read(directory.join("run.json")).map_err(ErrorInput::from)?)
            .map_err(ErrorInput::from)?;
    if prior.directory != directory
        || prior.runtime_root != spec.runtime_root
        || prior.bindings.is_empty()
        || prior.bindings.iter().any(|binding| {
            binding.project_id != first.project_id
                || binding.attempt_id != first.attempt_id
                || binding.worktree_path != first.worktree_path
        })
    {
        return Err("Tilt generation does not match this Attempt workspace".into());
    }
    if owner.phase == Phase::Prepared {
        return stopped(store).map(|_| true);
    }
    let config = crate::application_configuration::ApplicationConfiguration::embedded()
        .map_err(ErrorInput::from)?;
    #[cfg(windows)]
    let pid = owner.pid.ok_or("Missing Tilt process identity")?;
    #[cfg(windows)]
    let _verified = windows_group(store, pid)?;
    let mut errors = Vec::new();
    let mut pending = false;
    if mode == CloseMode::Normal {
        let providers = crate::preview_provider::PreviewProviderRegistry::new(
            prior.runtime_root.clone(),
            config.delivery.preview(config.environment),
        );
        for binding in prior.bindings.iter().rev() {
            match providers.stop_for_exit(binding, false) {
                Ok(closed) => pending |= !closed,
                Err(error) => errors.push(error),
            }
        }
        #[cfg(windows)]
        if pending && errors.is_empty() {
            // No in-memory Session remains to run Tilt disable. The caller
            // admitted shutdown and the original Host has gone away. Keep the
            // exact generation and recheck the owner before escalation.
            std::thread::sleep(Duration::from_secs(1));
            let _rechecked = windows_group(store, pid)?;
            pending = false;
            for binding in prior.bindings.iter().rev() {
                match providers.stop_for_exit(binding, true) {
                    Ok(closed) => pending |= !closed,
                    Err(error) => errors.push(error),
                }
            }
        }
        if pending && errors.is_empty() {
            return Ok(false);
        }
    }
    #[cfg(windows)]
    if mode == CloseMode::Normal && !errors.is_empty() {
        return Err(ErrorInput::combined(
            "Tilt cleanup could not verify all resources",
            errors,
        ));
    }
    #[cfg(windows)]
    let engine = close_windows(
        store,
        owner.pid.ok_or("Missing Tilt process identity")?,
        mode,
        Instant::now() + mode.budget(),
    );
    #[cfg(unix)]
    let engine = (|| {
        let pid = owner.pid.ok_or("Missing Tilt process identity")?;
        if let Some(observed) = process_identity(pid)? {
            let fields = observed.split_whitespace().collect::<Vec<_>>();
            let suffix = format!(" --file {}", owner.tiltfile.display());
            let tilt_prefix = format!(
                "{} up --stream --host 127.0.0.1 --port ",
                prior.tilt_binary.display()
            );
            let gate_prefix = format!(
                "/bin/sh -c {} sdable-tilt-gate {}",
                launch::GATE,
                tilt_prefix
            );
            let command = fields.get(7..).unwrap_or_default().join(" ");
            let port = command
                .strip_prefix(&tilt_prefix)
                .or_else(|| command.strip_prefix(&gate_prefix))
                .and_then(|v| v.strip_suffix(&suffix))
                .and_then(|v| v.parse::<u16>().ok());
            if fields.first() != Some(&"1")
                || fields.get(1).and_then(|v| v.parse::<u32>().ok()) != Some(pid)
                || port.is_none_or(|v| v == 0)
            {
                return Err("Tilt is owned by another live Host or its process identity changed; recovery refused".into());
            }
            if process_identity(pid)?.as_deref() != Some(&observed) {
                return Err("Tilt identity changed before cleanup".into());
            }
            #[cfg(unix)]
            if unsafe {
                libc::kill(
                    -(pid as i32),
                    if mode == CloseMode::Force {
                        libc::SIGKILL
                    } else {
                        libc::SIGINT
                    },
                )
            } != 0
            {
                return Err(ErrorInput::from(std::io::Error::last_os_error()));
            }
            let deadline = Instant::now() + mode.budget();
            while process_identity(pid)?.is_some() {
                if Instant::now() >= deadline {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if !wait_group_stopped_until(pid, Instant::now() + mode.budget())? {
            return Ok(false);
        }
        Ok(true)
    })();
    match engine {
        Ok(closed) => pending |= !closed,
        Err(error) => errors.push(error),
    }
    if mode != CloseMode::Normal {
        let providers = crate::preview_provider::PreviewProviderRegistry::new(
            prior.runtime_root.clone(),
            config.delivery.preview(config.environment),
        );
        for binding in prior.bindings.iter().rev() {
            let closed = if mode == CloseMode::Force {
                providers.stop_for_exit(binding, true)
            } else {
                providers.stop(binding).map(|_| true)
            };
            match closed {
                Ok(closed) => pending |= !closed,
                Err(error) => errors.push(error),
            }
        }
    }
    if !super::close::outcome(pending, errors)? {
        return Ok(false);
    }
    stopped(store).map(|_| true)
}
#[cfg(test)]
mod tests;
