use crate::control_plane;
use sdable_core::command_execution::CommandExecutor;
use sdable_core::error::ErrorInput;
use std::{
    process::{Command, Output},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[cfg(unix)]
const GATE: &str = "IFS= read -r decision && [ \"$decision\" = GO ] || exit 125\nsdable_input_fd=$1\nshift\nexec \"$@\" <&\"$sdable_input_fd\"";

pub(crate) trait EffectOwner: Send + Sync {
    fn check(&self) -> Result<(), ErrorInput>;
    fn process(
        &self,
        identity: Option<crate::resource_owner::ProcessIdentity>,
    ) -> Result<bool, ErrorInput>;
    fn process_settled(&self) -> Result<(), ErrorInput> {
        self.process(None).map(|_| ())
    }
    fn handling_failed(&self, failure: sdable_core::error::ScopedError) {
        super::report_failure(failure);
    }
    fn cancellation(&self) -> Option<sdable_core::command_execution::Cancellation<ErrorInput>> {
        None
    }
    fn unsettled(&self) -> ErrorInput;
    fn policy(&self) -> (&'static str, sdable_core::error::ErrorScope);
}

struct Executor {
    owner: Arc<dyn EffectOwner>,
}

pub(crate) fn executor(owner: Arc<dyn EffectOwner>) -> Arc<dyn CommandExecutor> {
    Arc::new(Executor { owner })
}

struct Lease {
    owner: Arc<dyn EffectOwner>,
    registered: Arc<AtomicBool>,
    settled: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<ErrorInput>>>,
    exclusion: Option<Box<dyn Send>>,
    #[cfg(unix)]
    _input: Arc<std::fs::File>,
}

impl Drop for Lease {
    #[expect(
        clippy::disallowed_methods,
        reason = "This synchronous resource-release boundary settles the original process owner before releasing its lease and reports failure to that owner."
    )]
    fn drop(&mut self) {
        drop(self.exclusion.take());
        if self.registered.load(Ordering::Acquire) {
            if let Err(error) = tokio::task::block_in_place(|| self.owner.process_settled()) {
                let failure =
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error);
                if let Ok(mut pending) = self.failure.lock() {
                    *pending = Some(failure.clone().into());
                }
                self.owner.handling_failed(failure);
            }
        }
        self.settled.store(true, Ordering::Release);
    }
}

impl CommandExecutor for Executor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        exclusion: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        self.execute(command, input, timeout, exclusion, None, false)
    }
    fn output_cleanup(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        exclusion: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.execute(command, input, timeout, exclusion, Some(observer), false)
    }
    fn output_observed(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        exclusion: Box<dyn Send>,
        observer: Arc<dyn sdable_core::command_execution::CommandObserver>,
    ) -> Result<Output, ErrorInput> {
        self.execute(command, input, timeout, exclusion, Some(observer), true)
    }
}
impl Executor {
    #[expect(
        clippy::disallowed_methods,
        reason = "Synchronous owners delegate process ownership to the existing Host runtime."
    )]
    fn execute(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        exclusion: Box<dyn Send>,
        observer: Option<Arc<dyn sdable_core::command_execution::CommandObserver>>,
        observe_stdout: bool,
    ) -> Result<Output, ErrorInput> {
        self.owner.check()?;
        #[cfg(windows)]
        let (gated, payload) = (command, input);
        #[cfg(unix)]
        let (gated, payload, input_file) = {
            use std::io::{Seek, Write};
            let mut input_file = tempfile::tempfile().map_err(ErrorInput::from)?;
            if let Some(input) = input {
                input_file.write_all(&input).map_err(ErrorInput::from)?;
            }
            input_file.rewind().map_err(ErrorInput::from)?;
            let input_file = Arc::new(input_file);
            let mut gated = Command::new("/bin/sh");
            #[cfg(unix)]
            {
                use std::os::{fd::AsRawFd, unix::process::CommandExt};
                let held = input_file.clone();
                let fd = held.as_raw_fd();
                gated.args(["-c", GATE, "sdable-effect", &fd.to_string()]);
                unsafe {
                    gated.pre_exec(move || {
                        let flags = libc::fcntl(held.as_raw_fd(), libc::F_GETFD);
                        if flags < 0
                            || libc::fcntl(
                                held.as_raw_fd(),
                                libc::F_SETFD,
                                flags & !libc::FD_CLOEXEC,
                            ) < 0
                        {
                            return Err(std::io::Error::last_os_error());
                        }
                        Ok(())
                    });
                }
            }
            gated.arg(command.get_program()).args(command.get_args());
            if let Some(cwd) = command.get_current_dir() {
                gated.current_dir(cwd);
            }
            for (key, value) in command.get_envs() {
                match value {
                    Some(value) => {
                        gated.env(key, value);
                    }
                    None => {
                        gated.env_remove(key);
                    }
                }
            }
            (gated, Some(b"GO\n".to_vec()), input_file)
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = cancelled.clone();
        let _registration = self.owner.cancellation().map(|cancellation| {
            cancellation.on_cancel(move || cancel.store(true, Ordering::Release))
        });
        let settled = Arc::new(AtomicBool::new(false));
        let registered = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let lease = Lease {
            owner: self.owner.clone(),
            registered: registered.clone(),
            settled: settled.clone(),
            failure: failure.clone(),
            exclusion: Some(exclusion),
            #[cfg(unix)]
            _input: input_file,
        };
        let owner = self.owner.clone();
        let watch_owner = self.owner.clone();
        let watched_cancel = cancelled.clone();
        let observing = observer.is_some();
        let policy = self.owner.policy();
        let result = super::wait_for_owned_output(async move {
            let register = Box::new(move |pid| {
                owner.check()?;
                let identity = crate::resource_owner::process_identity(pid)?;
                registered.store(owner.process(Some(identity))?, Ordering::Release);
                Ok(())
            });
            let work = async move {
                if let Some(observer) = observer {
                    control_plane::process::output_cleanup_controlled(
                        gated,
                        payload,
                        std::time::Instant::now(),
                        timeout,
                        cancelled,
                        lease,
                        Some(register),
                        observer,
                        false,
                        observe_stdout,
                    )
                    .await
                } else {
                    super::output::run_controlled_effect(
                        gated,
                        payload,
                        std::time::Instant::now(),
                        timeout,
                        (cancelled, policy),
                        lease,
                        Some(register),
                    )
                    .await
                }
            };
            tokio::pin!(work);
            let mut primary = None;
            let result = loop {
                tokio::select! {
                    result = &mut work => break result,
                    _ = tokio::time::sleep(Duration::from_millis(50)), if primary.is_none() => {
                        if let Err(error) = watch_owner.check() {
                            if observing { primary = Some(error); }
                            watched_cancel.store(true, Ordering::Release);
                        }
                    }
                }
            };
            let primary = primary.or_else(|| {
                (observing
                    && watched_cancel.load(Ordering::Acquire)
                    && super::observed_cancellation_signal(&result))
                .then(|| watch_owner.check().err())
                .flatten()
            });
            match (primary, result) {
                (None, result) => result,
                (Some(primary), Ok(_)) => Err(primary),
                (Some(primary), Err(secondary)) => {
                    let mut error =
                        sdable_core::error::ErrorScope::named("processTaskFailed").capture(primary);
                    error.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .capture(secondary),
                    );
                    Err(error.into())
                }
            }
        });
        if !settled.load(Ordering::Acquire) {
            return match result {
                Err(primary) => {
                    let detail =
                        format!("{}; original process remains unsettled", primary.as_error());
                    Err(primary.context(detail))
                }
                Ok(_) => Err(self.owner.unsettled()),
            };
        }
        let cleanup = failure
            .lock()
            .map_err(|_| "Process receipt lock is unavailable")?
            .take();
        match (result, cleanup) {
            (Ok(output), None) => Ok(output),
            (Err(error), None) | (Ok(_), Some(error)) => Err(error),
            (Err(primary), Some(secondary)) => {
                let mut error =
                    sdable_core::error::ErrorScope::named("processTaskFailed").capture(primary);
                error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(secondary),
                );
                Err(error.into())
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests;
