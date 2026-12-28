use super::*;
use crate::control_plane::process::ProcessActivityGuard;
#[cfg(unix)]
use crate::control_plane::process::spawn_protocol_owned;
use sdable_core::managed_storage::Snapshot;
use sha2::{Digest, Sha256};
use std::{ffi::OsStr, process::Child};

#[cfg(windows)]
pub(crate) fn protocol_command(program: &OsStr) -> Command {
    Command::new(program)
}

#[cfg(unix)]
pub(crate) fn protocol_command(program: &OsStr) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", GATE, "sdable-preview-protocol-gate"])
        .arg(program);
    command
}

pub(super) fn valid_helper_path(path: &Path, run_directory: &Path) -> bool {
    if path.parent() != Some(run_directory.join("resource-owners").as_path()) {
        return false;
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let Some((pid, digest)) = name
        .strip_suffix(".json")
        .and_then(|name| name.split_once('-'))
    else {
        return false;
    };
    pid.parse::<u32>().is_ok_and(|pid| pid > 1)
        && digest.len() == 32
        && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn run_directory_for(record_path: &Path) -> Result<&Path, ErrorInput> {
    let parent = record_path.parent().ok_or("Invalid resource ticket path")?;
    if parent.file_name().and_then(|name| name.to_str()) == Some("resource-owners") {
        parent
            .parent()
            .ok_or_else(|| "Invalid helper resource ticket path".into())
    } else {
        Ok(parent)
    }
}

pub(super) fn helper_path(scope: &ResourceScope, process: &ProcessIdentity) -> PathBuf {
    let digest = Sha256::digest(process.supervisor_started_at.as_bytes());
    let hash = digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    scope
        .run_directory
        .join("resource-owners")
        .join(format!("{}-{hash}.json", process.supervisor_pid))
}

pub(super) fn helper_records(run_directory: &Path) -> Result<Vec<ResourceRecord>, ErrorInput> {
    helper_record_outcomes(run_directory)?.into_iter().collect()
}

pub(super) fn helper_record_outcomes(
    run_directory: &Path,
) -> Result<Vec<Result<ResourceRecord, ErrorInput>>, ErrorInput> {
    Ok(helper_snapshot_outcomes(run_directory)?
        .into_iter()
        .map(|outcome| outcome.map(|snapshot| snapshot.value))
        .collect())
}

pub(super) fn helper_snapshot_outcomes(
    run_directory: &Path,
) -> Result<Vec<Result<Snapshot<ResourceRecord>, ErrorInput>>, ErrorInput> {
    let directory = run_directory.join("resource-owners");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(ErrorInput::from(error)),
    };
    let key = run_directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Preview run directory")?;
    let mut paths = Vec::new();
    let mut outcomes = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
                    paths.push(path);
                }
            }
            Err(error) => outcomes.push(Err(error.into())),
        }
    }
    paths.sort();
    outcomes.extend(paths.into_iter().map(|path| {
        if !valid_helper_path(&path, run_directory) {
            return Err("Unknown Preview helper resource record".into());
        }
        let snapshot = read_current(&path, &Identity::runtime(KIND, key, SCHEMA_VERSION), valid)
            .map_err(ErrorInput::from)?;
        let record = &snapshot.value;
        if record.scope.run_directory != run_directory || record.scope.record_path != path {
            return Err("Preview helper record scope mismatch".into());
        }
        Ok(snapshot)
    }));
    Ok(outcomes)
}

pub(super) fn helpers_settled(run_directory: &Path) -> Result<bool, ErrorInput> {
    Ok(helper_records(run_directory)?
        .iter()
        .all(|record| record.phase == ResourcePhase::Stopped))
}

pub(crate) fn run_settled(run_directory: &Path) -> Result<bool, ErrorInput> {
    api::owned(run_settled_raw(run_directory))
}

fn run_settled_raw(run_directory: &Path) -> Result<bool, ErrorInput> {
    let main = run_directory.join("resource-owner.json");
    let key = run_directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Preview run directory")?;
    let record = read_current(&main, &Identity::runtime(KIND, key, SCHEMA_VERSION), valid)
        .map_err(ErrorInput::from)?
        .value;
    let ticket = ResourceTicket {
        record_path: main,
        generation: record.generation,
    };
    let owner = open(&ticket)?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    if current.value.phase != ResourcePhase::Stopped || !isolation_settled(run_directory)? {
        return Ok(false);
    }
    Ok(records_settled(
        &current.value,
        helper_records(run_directory)?.iter(),
    ))
}

pub(super) fn validate_helper_scope(
    main: &ResourceRecord,
    helper: &ResourceRecord,
) -> Result<(), ErrorInput> {
    if helper.generation == main.generation {
        let mut expected = main.scope.clone();
        expected.record_path = helper.scope.record_path.clone();
        if helper.scope != expected {
            return Err("Preview helper owner scope differs from the main resource".into());
        }
    }
    Ok(())
}

pub(super) fn records_settled<'a>(
    main: &ResourceRecord,
    mut helpers: impl Iterator<Item = &'a ResourceRecord>,
) -> bool {
    main.phase == ResourcePhase::Stopped
        && helpers.all(|record| record.phase == ResourcePhase::Stopped)
}

pub(crate) fn close_helpers(scope: &ResourceScope, mode: CloseMode) -> Result<bool, ErrorInput> {
    api::owned(close_helpers_raw(scope, mode))
}

fn close_helpers_raw(scope: &ResourceScope, mode: CloseMode) -> Result<bool, ErrorInput> {
    let ticket = ticket_for_scope_raw(scope)?;
    let owner = open(&ticket)?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    let records = helper_records(&scope.run_directory)?;
    settle_helpers(&current.value, records, mode)
}

fn settle_helpers(
    main: &ResourceRecord,
    records: Vec<ResourceRecord>,
    mode: CloseMode,
) -> Result<bool, ErrorInput> {
    for record in &records {
        validate_helper_scope(main, record)?;
    }
    if records.iter().any(|record| {
        record.generation != main.generation && record.phase != ResourcePhase::Stopped
    }) {
        return Err("Previous Preview helper generation is unsettled".into());
    }
    let mut settled = true;
    let mut failures = Vec::new();
    for record in records {
        if record.generation != main.generation {
            continue;
        }
        match super::stop_raw(
            &ResourceTicket {
                record_path: record.scope.record_path,
                generation: record.generation,
            },
            mode,
        ) {
            Ok(true) => {}
            Ok(false) => settled = false,
            Err(error) => failures.push(error),
        }
    }
    if !failures.is_empty() {
        return Err(ErrorInput::combined(
            "One or more Preview protocol helpers could not be settled",
            failures,
        ));
    }
    Ok(settled)
}

pub(crate) fn spawn_protocol(
    command: &mut Command,
    scope: &ResourceScope,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    api::owned(spawn_protocol_raw(command, scope))
}

fn spawn_protocol_raw(
    command: &mut Command,
    scope: &ResourceScope,
) -> Result<(Child, ProcessActivityGuard), ErrorInput> {
    scope.validate()?;
    if scope.record_path != scope.run_directory.join("resource-owner.json") {
        return Err("Protocol helper requires a main Preview scope".into());
    }
    let owner = open(&scope.ticket())?;
    let current = owner.verified_snapshot().map_err(ErrorInput::from)?;
    if current.value.scope != *scope || current.value.phase == ResourcePhase::Stopped {
        return Err("Preview resource is not active for a protocol helper".into());
    }
    command.stdin(Stdio::piped());
    #[cfg(unix)]
    let (mut child, activity) = spawn_protocol_owned(command)?;
    #[cfg(windows)]
    let (mut child, activity, activation) =
        crate::control_plane::process::spawn_protocol_suspended(command)?;
    let mut helper_ticket = None;
    let result = (|| -> Result<(), ErrorInput> {
        let pid = child.id();
        let identity = process_identity(pid)?;
        let mut helper_scope = scope.clone();
        helper_scope.record_path = helper_path(scope, &identity);
        fs::create_dir_all(
            helper_scope
                .record_path
                .parent()
                .ok_or("Invalid helper path")?,
        )
        .map_err(ErrorInput::from)?;
        let ticket = helper_scope.ticket();
        let record = ResourceRecord {
            scope: helper_scope.clone(),
            generation: ticket.generation.clone(),
            phase: ResourcePhase::Spawned,
            process: Some(identity),
        };
        ManagedJson::create_typed(
            &helper_scope.record_path,
            helper_scope.identity()?,
            record,
            valid,
        )
        .map_err(ErrorInput::from)?;
        helper_ticket = Some(ticket);
        #[cfg(windows)]
        return activation.resume().map_err(ErrorInput::from);
        #[cfg(unix)]
        let gate = child
            .stdin
            .as_mut()
            .ok_or("Preview protocol gate is unavailable")?;
        #[cfg(unix)]
        gate.write_all(b"GO\n").map_err(ErrorInput::from)
    })();
    match result {
        Ok(()) => Ok((child, activity)),
        Err(primary) => {
            let mut failures = vec![crate::control_plane::process::rollback_launch(
                child, primary,
            )];
            if let Some(ticket) = helper_ticket {
                if let Err(error) = super::stop_raw(&ticket, CloseMode::Explicit) {
                    failures.push(error);
                }
            }
            drop(activity);
            if failures.len() == 1 {
                Err(failures.remove(0))
            } else {
                Err(ErrorInput::combined(
                    "Preview protocol registration failed and cleanup also failed",
                    failures,
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::os_process::processes;
    use super::*;
    #[cfg(windows)]
    use std::io::Write;
    use std::{io::Read, time::Duration};

    fn fixture(shell: &str, node: &str) -> Command {
        #[cfg(unix)]
        {
            let _ = node;
            let mut command = protocol_command(OsStr::new("/bin/sh"));
            command.args(["-c", shell]);
            command
        }
        #[cfg(windows)]
        {
            let _ = shell;
            let program = std::env::var_os("SDABLE_TEST_NODE").unwrap_or_else(|| "node.exe".into());
            let mut command = protocol_command(&program);
            command.args(["-e", node]);
            command
        }
    }

    fn sleeper() -> Command {
        fixture("exec /bin/sleep 30", "setTimeout(() => {}, 30000)")
    }

    fn scope(root: &Path) -> ResourceScope {
        let workspace = root.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        let run_directory = root
            .join("runtime/attempts")
            .join(native_filesystem::run_component("attempt::service"));
        ResourceScope {
            record_path: run_directory.join("resource-owner.json"),
            run_directory,
            workspace,
            project_id: "project".into(),
            attempt_id: "attempt".into(),
            service_id: "service".into(),
            runtime_revision: 1,
            orchestration_directory: None,
            run_generation: Some("run".into()),
        }
    }

    #[test]
    fn protocol_gate_preserves_stdin_after_durable_registration() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        prepare(scope.clone()).unwrap();
        let mut command = fixture(
            r#"read -r value; printf '%s' "$value""#,
            "process.stdout.write(require('node:fs').readFileSync(0, 'utf8').trimEnd())",
        );
        command.stdout(Stdio::piped());
        let (mut child, activity) = spawn_protocol(&mut command, &scope).unwrap();
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(b"message\n")
            .unwrap();
        child.stdin.take();
        let mut output = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        assert_eq!(output, "message");
        child.wait().unwrap();
        drop(activity);
        assert!(close_helpers(&scope, CloseMode::Explicit).unwrap());
        assert!(!run_settled(&scope.run_directory).unwrap());
        stop(&scope.ticket(), CloseMode::Explicit).unwrap();
        assert!(run_settled(&scope.run_directory).unwrap());
    }

    #[test]
    fn helper_recovers_after_volatile_activity_is_lost() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        prepare(scope.clone()).unwrap();
        let mut command = sleeper();
        let (child, activity) = spawn_protocol(&mut command, &scope).unwrap();
        let pid = child.id();
        drop(child);
        drop(activity);
        std::thread::sleep(Duration::from_millis(100));
        #[cfg(unix)]
        assert!(processes().unwrap().iter().any(|entry| entry.pid == pid));
        #[cfg(windows)]
        assert!(process_supervisor::live_birth(pid).unwrap().is_some());
        stop(&scope.ticket(), CloseMode::Explicit).unwrap();
        let mut next = scope.clone();
        next.run_generation = Some("next".into());
        assert!(prepare(next.clone()).is_err());
        assert!(close_helpers(&scope, CloseMode::Explicit).unwrap());
        assert!(run_settled(&scope.run_directory).unwrap());
        assert_eq!(prepare(next.clone()).unwrap(), next.ticket());
        let mut next_command = sleeper();
        let (next_child, next_activity) = spawn_protocol(&mut next_command, &next).unwrap();
        drop(next_child);
        drop(next_activity);
        assert!(close_helpers(&next, CloseMode::Explicit).unwrap());
        stop(&next.ticket(), CloseMode::Explicit).unwrap();
        assert!(run_settled(&next.run_directory).unwrap());
    }

    #[test]
    fn one_helper_identity_failure_does_not_skip_independent_cleanup() {
        let root = tempfile::tempdir().unwrap();
        let scope = scope(root.path());
        prepare(scope.clone()).unwrap();
        let mut command = sleeper();
        let (child, activity) = spawn_protocol(&mut command, &scope).unwrap();
        let child_pid = child.id();
        drop(child);
        drop(activity);

        let mismatched = ProcessIdentity {
            supervisor_pid: std::process::id(),
            supervisor_started_at: "wrong-process-birth".into(),
        };
        let mut foreign_scope = scope.clone();
        foreign_scope.record_path = helper_path(&scope, &mismatched);
        let owner = ManagedJson::create_typed(
            &foreign_scope.record_path,
            foreign_scope.identity().unwrap(),
            ResourceRecord {
                generation: foreign_scope.generation(),
                scope: foreign_scope.clone(),
                phase: ResourcePhase::Spawned,
                process: Some(mismatched),
            },
            valid,
        )
        .unwrap();
        drop(owner);

        let mut records = helper_records(&scope.run_directory).unwrap();
        records.sort_by_key(|item| item.scope.record_path != foreign_scope.record_path);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].scope.record_path, foreign_scope.record_path);
        let main = open(&scope.ticket()).unwrap().verified_snapshot().unwrap();
        let error = settle_helpers(&main.value, records, CloseMode::Explicit).unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("could not be settled")
        );
        #[cfg(windows)]
        assert_eq!(process_supervisor::live_birth(child_pid).unwrap(), None);
        #[cfg(unix)]
        assert!(
            processes()
                .unwrap()
                .iter()
                .all(|member| member.pid != child_pid || member.status.starts_with('Z'))
        );
        assert!(!run_settled(&scope.run_directory).unwrap());
        stop(&scope.ticket(), CloseMode::Explicit).unwrap();
        assert!(!run_settled(&scope.run_directory).unwrap());
    }
}
