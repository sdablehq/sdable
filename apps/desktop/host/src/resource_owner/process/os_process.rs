use super::{CloseMode, ProcessIdentity};
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMember {
    pub pid: u32,
    pub group: u32,
    pub status: String,
    pub started: String,
}

#[cfg(unix)]
fn process_table_command() -> Command {
    let mut command = Command::new("/bin/ps");
    command.env("LC_ALL", "C");
    command
}

#[cfg(unix)]
pub(super) fn processes() -> Result<Vec<ProcessMember>, ErrorInput> {
    let output = process_table_command()
        .args(["-axo", "pid=,pgid=,stat=,lstart="])
        .output()
        .map_err(ErrorInput::from)?;
    if !output.status.success() {
        return Err("Cannot inspect owned process identities".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 8 {
                return None;
            }
            Some(ProcessMember {
                pid: fields[0].parse().ok()?,
                group: fields[1].parse().ok()?,
                status: fields[2].into(),
                started: fields[3..8].join(" "),
            })
        })
        .collect())
}

#[cfg(unix)]
pub(crate) fn group_members(identity: &ProcessIdentity) -> Result<Vec<ProcessMember>, ErrorInput> {
    group_members_in(identity, &processes()?)
}

#[cfg(windows)]
pub(crate) fn process_identity(pid: u32) -> Result<ProcessIdentity, ErrorInput> {
    let started = crate::control_plane::process::owned_job_receipt(pid)?;
    Ok(ProcessIdentity {
        supervisor_pid: pid,
        supervisor_started_at: started,
    })
}

#[cfg(unix)]
pub(crate) fn process_identity(pid: u32) -> Result<ProcessIdentity, ErrorInput> {
    let member = processes()?
        .into_iter()
        .find(|member| member.pid == pid && member.group == pid)
        .ok_or("Owned command exited before its process identity was registered")?;
    Ok(ProcessIdentity {
        supervisor_pid: member.pid,
        supervisor_started_at: member.started,
    })
}

pub(crate) fn group_members_in(
    identity: &ProcessIdentity,
    all: &[ProcessMember],
) -> Result<Vec<ProcessMember>, ErrorInput> {
    if identity.supervisor_pid < 2 || identity.supervisor_started_at.is_empty() {
        return Err("Invalid owned process identity".into());
    }
    if all.iter().any(|member| {
        member.pid == identity.supervisor_pid && member.started != identity.supervisor_started_at
    }) {
        return Err("Owned process identity changed; refusing to attribute reused PID".into());
    }
    Ok(all
        .iter()
        .filter(|member| member.group == identity.supervisor_pid && !member.status.starts_with('Z'))
        .cloned()
        .collect())
}

#[cfg(unix)]
pub(crate) fn stop_group(identity: &ProcessIdentity, mode: CloseMode) -> Result<bool, ErrorInput> {
    let signals = if mode == CloseMode::Normal {
        vec![(libc::SIGTERM, Duration::from_secs(3))]
    } else {
        vec![
            (libc::SIGTERM, Duration::from_secs(3)),
            (libc::SIGKILL, Duration::from_secs(5)),
        ]
    };
    for (signal, budget) in signals {
        if group_members(identity)?.is_empty() {
            return Ok(true);
        }
        let result = unsafe { libc::kill(-(identity.supervisor_pid as i32), signal) };
        if result != 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(ErrorInput::from(error));
            }
        }
        let deadline = Instant::now() + budget;
        loop {
            if group_members(identity)?.is_empty() {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    if mode == CloseMode::Normal {
        Ok(false)
    } else {
        Err("Owned process group did not stop; retaining resource owner".into())
    }
}

#[cfg(windows)]
fn reopen(
    identity: &ProcessIdentity,
    stop: bool,
) -> Result<Option<process_supervisor::Group>, ErrorInput> {
    process_supervisor::Group::reopen(
        identity.supervisor_pid,
        &identity.supervisor_started_at,
        stop,
    )
    .map_err(ErrorInput::from)
}

#[cfg(windows)]
pub(crate) fn group_members(identity: &ProcessIdentity) -> Result<Vec<ProcessMember>, ErrorInput> {
    let Some(group) = reopen(identity, false)? else {
        return Ok(Vec::new());
    };
    Ok(group
        .members()?
        .into_iter()
        .map(|(pid, start)| ProcessMember {
            pid,
            group: identity.supervisor_pid,
            status: "running".into(),
            started: if pid == identity.supervisor_pid {
                identity.supervisor_started_at.clone()
            } else {
                start.to_string()
            },
        })
        .collect())
}

#[cfg(windows)]
pub(crate) fn stop_group(identity: &ProcessIdentity, mode: CloseMode) -> Result<bool, ErrorInput> {
    let Some(group) = reopen(identity, mode == CloseMode::Explicit)? else {
        return Ok(true);
    };
    if mode == CloseMode::Normal {
        return group.is_empty().map_err(ErrorInput::from);
    }
    group
        .force(Instant::now() + Duration::from_secs(5))
        .map_err(ErrorInput::from)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn process_table_pins_c_locale_and_keeps_birth_columns() {
        let command = process_table_command();
        assert!(
            command.get_envs().any(|(key, value)| {
                key == std::ffi::OsStr::new("LC_ALL") && value == Some(std::ffi::OsStr::new("C"))
            }),
            "process identities must not follow the user's locale"
        );
        let members = processes().unwrap();
        let current = members
            .iter()
            .find(|member| member.pid == std::process::id())
            .expect("the current test process must be observable");
        assert_eq!(current.started.split_whitespace().count(), 5);
    }
}
