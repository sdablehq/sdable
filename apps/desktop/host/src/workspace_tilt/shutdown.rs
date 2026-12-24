use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloseMode {
    Explicit,
    Normal,
    Force,
}
impl CloseMode {
    pub(super) fn budget(self) -> Duration {
        Duration::from_secs(if self == Self::Explicit { 35 } else { 5 })
    }
}

pub(super) fn sessions_for_close(
    mode: CloseMode,
) -> Result<Option<std::sync::MutexGuard<'static, BTreeMap<String, Session>>>, ErrorInput> {
    if mode == CloseMode::Explicit {
        return SESSIONS
            .lock()
            .map(Some)
            .map_err(|_| "Tilt session lock poisoned".into());
    }
    let deadline = Instant::now() + mode.budget();
    loop {
        match SESSIONS.try_lock() {
            Ok(sessions) => return Ok(Some(sessions)),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err("Tilt session lock poisoned".into());
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                if mode == CloseMode::Normal || Instant::now() >= deadline {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

pub(crate) fn stop_resource_blocking(binding: &AttemptServiceBinding) -> Result<(), ErrorInput> {
    if stop_resource_mode_blocking(binding, CloseMode::Explicit)? {
        Ok(())
    } else {
        Err("Service worker did not finish cleanup after Tilt disable".into())
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous Tilt child owner waits for cleanup-only process I/O"
)]
pub(super) fn stop_resource_mode_blocking(
    binding: &AttemptServiceBinding,
    mode: CloseMode,
) -> Result<bool, ErrorInput> {
    let attempt = key(binding);
    let selected = {
        let Some(mut sessions) = sessions_for_close(mode)? else {
            return Ok(false);
        };
        match sessions.get_mut(&attempt) {
            Some(session) => {
                if binding.orchestration_directory.as_ref() != Some(&session.directory) {
                    return Err("Preview binding belongs to a different Tilt generation".into());
                }
                Some((
                    session.port,
                    session.tilt_binary.clone(),
                    session.directory.clone(),
                    session
                        .child
                        .try_wait()
                        .map_err(ErrorInput::from)?
                        .is_some(),
                ))
            }
            None => None,
        }
    };
    let Some((port, tilt_binary, directory, exited)) = selected else {
        if binding
            .orchestration_directory
            .as_ref()
            .and_then(|directory| directory.parent())
            .is_some_and(|directory| ownership::recorded(&directory.join("owner.json")))
        {
            return Err("This Host no longer owns the recorded Tilt session. Inspect its Tiltfile and owner receipt before cleanup; automatic replay is blocked.".into());
        }
        return Ok(true);
    };
    if mode == CloseMode::Force {
        let Some(mut sessions) = sessions_for_close(mode)? else {
            return Ok(false);
        };
        if let Some(session) = sessions.get_mut(&attempt) {
            if !close_child(session, mode)? {
                return Ok(false);
            }
        }
    } else if !exited {
        let mut command = Command::new(tilt_binary);
        command.args([
            "disable",
            binding.service_id.as_str(),
            "--port",
            &port.to_string(),
        ]);
        let output = tauri::async_runtime::block_on(
            crate::control_plane::process::output_with_timeout_cleanup_async(
                command,
                Duration::from_secs(30),
                "Tilt disable",
            ),
        )?;
        if !output.status.success() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Tilt disable failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        #[cfg(windows)]
        {
            // Tilt disable can end a Windows worker without a Unix stop signal.
            // Settle the registered service independently of that worker.
            let config = crate::application_configuration::ApplicationConfiguration::embedded()
                .map_err(ErrorInput::from)?;
            let spec: RunSpec = serde_json::from_slice(&fs::read(directory.join("run.json"))?)
                .map_err(ErrorInput::from)?;
            if spec.directory != directory
                || !spec.bindings.iter().any(|current| {
                    current.project_id == binding.project_id
                        && current.attempt_id == binding.attempt_id
                        && current.service_id == binding.service_id
                        && current.runtime_revision == binding.runtime_revision
                })
            {
                return Err("Tilt service generation changed before cleanup".into());
            }
            let providers = crate::preview_provider::PreviewProviderRegistry::new(
                spec.runtime_root,
                config.delivery.preview(config.environment),
            );
            if !providers.stop_for_exit(binding, mode != CloseMode::Normal)? {
                if mode != CloseMode::Normal {
                    return Ok(false);
                }
                // The admitted close has already requested Tilt disable. Give
                // its worker a grace period, then settle only the matching ticket.
                std::thread::sleep(Duration::from_secs(1));
                if !providers.stop_for_exit(binding, true)? {
                    return Ok(false);
                }
            }
        }
        #[cfg(unix)]
        let deadline = Instant::now() + mode.budget();
        #[cfg(unix)]
        loop {
            let observation = read_binding(&directory, binding.service_id.as_str())?;
            if cleanup_complete(&observation)? {
                break;
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let Some(mut sessions) = sessions_for_close(mode)? else {
        return Ok(false);
    };
    let Some(session) = sessions.get_mut(&attempt) else {
        return Ok(true);
    };
    session
        .resources
        .retain(|id| id != binding.service_id.as_str());
    if !session.resources.is_empty() {
        return Ok(true);
    }
    if !close_child(session, mode)? {
        return Ok(false);
    }
    ownership::stopped(&session.owner)?;
    sessions.remove(&attempt);
    Ok(true)
}

pub(super) fn close_child(session: &mut Session, mode: CloseMode) -> Result<bool, ErrorInput> {
    close_child_until(session, mode, Instant::now() + mode.budget())
}

fn close_child_until(
    session: &mut Session,
    mode: CloseMode,
    deadline: Instant,
) -> Result<bool, ErrorInput> {
    #[cfg(windows)]
    if mode == CloseMode::Normal && !session.resources.is_empty() {
        return Ok(false);
    }
    #[cfg(windows)]
    if !ownership::close_windows(&session.owner, session.child.id(), mode, deadline)? {
        return Ok(false);
    }
    #[cfg(unix)]
    let leader_running = session
        .child
        .try_wait()
        .map_err(ErrorInput::from)?
        .is_none();
    #[cfg(unix)]
    {
        let group = -(session.child.id() as i32);
        let group_running = unsafe { libc::kill(group, 0) } == 0;
        if !group_running {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error.into());
            }
        }
        if group_running {
            let signal = if mode == CloseMode::Force {
                libc::SIGKILL
            } else {
                libc::SIGINT
            };
            let target = if mode == CloseMode::Force || !leader_running {
                group
            } else {
                session.child.id() as i32
            };
            if unsafe { libc::kill(target, signal) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(error.into());
                }
            }
        }
    }
    while session
        .child
        .try_wait()
        .map_err(ErrorInput::from)?
        .is_none()
    {
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    #[cfg(unix)]
    if !ownership::wait_group_stopped_until(session.child.id(), deadline)? {
        return Ok(false);
    }
    while !session.poll_readers() {
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(true)
}

#[cfg(test)]
pub(super) fn stop_engine(session: &mut Session) -> Result<(), ErrorInput> {
    if !close_child(session, CloseMode::Explicit)? {
        return Err("Tilt did not exit after all services stopped".into());
    }
    ownership::stopped(&session.owner)
}

#[cfg(test)]
mod tests;
