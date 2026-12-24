//! Cleanup for a child that failed before normal supervision could take over.
//! Only the original Child handle authorizes a retry, never a recorded PID.
use sdable_core::error::ErrorInput;
use std::{
    process::Child,
    time::{Duration, Instant},
};

pub(crate) fn spawn_service(command: &mut std::process::Command) -> std::io::Result<Child> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    process_supervisor::suspend(command);
    command.spawn()
}

static UNCONFIRMED: parking_lot::Mutex<Vec<Child>> = parking_lot::Mutex::new(Vec::new());

fn cancel(child: &mut Child) -> std::io::Result<()> {
    child.stdin.take();
    if child.try_wait()?.is_none() {
        if let Err(error) = child.kill() {
            if child.try_wait()?.is_none() {
                return Err(error);
            }
        }
    }
    Ok(())
}

pub(super) fn pending() -> usize {
    let mut pending = UNCONFIRMED.lock();
    pending.retain_mut(|child| !matches!(child.try_wait(), Ok(Some(_))));
    pending.len()
}

pub(super) fn retry() -> usize {
    let mut pending = UNCONFIRMED.lock();
    pending.retain_mut(|child| cancel(child).is_err() || !matches!(child.try_wait(), Ok(Some(_))));
    pending.len()
}

pub(crate) fn rollback_launch(mut child: Child, primary: ErrorInput) -> ErrorInput {
    let deadline = Instant::now() + Duration::from_secs(2);
    let result = cancel(&mut child).and_then(|()| {
        while child.try_wait()?.is_none() {
            if Instant::now() >= deadline {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    });
    if let Err(error) = result {
        UNCONFIRMED.lock().push(child);
        return ErrorInput::combined(
            "Process launch failed and cleanup remains pending",
            vec![primary, error.into()],
        );
    }
    primary
}

#[cfg(windows)]
const WATCH: &str = "--sdable-job-watch";

#[cfg(windows)]
pub(crate) fn watch_requested() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(WATCH)) {
        return None;
    }
    let key = args
        .next()
        .and_then(|s| s.into_string().ok())
        .unwrap_or_default();
    Some(i32::from(process_supervisor::watch_job(&key).is_err()))
}

#[cfg(windows)]
pub(super) fn retain(group: &process_supervisor::Group) -> Result<String, ErrorInput> {
    #[cfg(not(test))]
    let binary = std::env::current_exe()?;
    #[cfg(test)]
    let binary = std::env::var_os("SDABLE_TEST_WORKSPACE_WORKER")
        .ok_or("Missing linked desktop Job keeper")?;
    let mut keeper = std::process::Command::new(binary);
    keeper.arg(WATCH);
    Ok(group.persistent_receipt(keeper)?)
}

// Durable users persist the receipt according to their domain protocol. They
// must explicitly approve execution after the durable write has succeeded.
#[cfg(windows)]
pub(crate) fn pending_service(
    child: &Child,
) -> Result<(String, process_supervisor::Activation), ErrorInput> {
    use std::os::windows::io::AsHandle;
    let (group, activation) = process_supervisor::bind_suspended(child.as_handle())?;
    Ok((retain(&group)?, activation))
}
