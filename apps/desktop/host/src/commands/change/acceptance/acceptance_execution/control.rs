use sdable_core::error::{ErrorInput, ErrorScope};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub(super) struct ExecutionControl {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) started: Instant,
    budget: Duration,
    finalizing: Mutex<bool>,
}

impl ExecutionControl {
    pub(super) fn new(started: Instant, budget: Duration) -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            started,
            budget,
            finalizing: Mutex::new(false),
        }
    }

    pub(super) fn check(&self) -> Result<(), ErrorInput> {
        if self.started.elapsed() >= self.budget {
            return Err(ErrorScope::named("acceptExecutionTimedOut")
                .message("Acceptance reached its total execution deadline")
                .into());
        }
        if self.stop.load(Ordering::Acquire) {
            return Err(ErrorScope::named("acceptExecutionStopped")
                .message("Human stopped this acceptance execution")
                .into());
        }
        Ok(())
    }

    pub(super) fn check_process_start(&self) -> Result<(), ErrorInput> {
        self.check()
            .map_err(crate::control_plane::process::rejected_before_start)
    }

    pub(super) fn request_stop(&self) -> Result<bool, ErrorInput> {
        let finalizing = self
            .finalizing
            .lock()
            .map_err(|_| "acceptance finalization lock poisoned")?;
        if *finalizing {
            return Ok(false);
        }
        self.stop.store(true, Ordering::Release);
        Ok(true)
    }

    pub(super) fn finalize<T>(&self, work: impl FnOnce() -> T) -> Result<T, ErrorInput> {
        {
            let mut finalizing = self
                .finalizing
                .lock()
                .map_err(|_| "acceptance finalization lock poisoned")?;
            self.check()?;
            if *finalizing {
                return Err("Acceptance finalization has already started".into());
            }
            *finalizing = true;
        }
        Ok(work())
    }

    pub(super) fn check_completion(&self) -> Result<(), ErrorInput> {
        if *self
            .finalizing
            .lock()
            .map_err(|_| "acceptance finalization lock poisoned")?
        {
            Ok(())
        } else {
            self.check()
        }
    }
}

#[cfg(test)]
#[path = "control/tests.rs"]
pub(super) mod tests;
