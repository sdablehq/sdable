use super::*;
use sdable_core::command_execution::CommandObserver;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const WARNING_NS: u64 = 60_000_000_000;
const STOP_NS: u64 = 180_000_000_000;
const FRAME_LIMIT: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CleanupStage {
    WaitingUsers,
    Queued,
    Qualification,
    Deleting,
    GitFinalization,
    Verification,
    Complete,
}
#[derive(Clone, Debug)]
pub(crate) struct CleanupSnapshot {
    pub stage: CleanupStage,
    pub count: u64,
    pub last_success_ms: Option<u64>,
    pub observed_ms: u64,
    pub elapsed_ms: u64,
    pub total_ms: u64,
    pub warning: bool,
    pub stopping: bool,
    pub failure: Option<sdable_core::error::ScopedError>,
}
struct State {
    stage: CleanupStage,
    stage_started_ns: u64,
    count: u64,
    success_ns: Option<u64>,
    success_ms: Option<u64>,
    pending: Vec<u8>,
    warning: bool,
    observed_ms: u64,
    failure: Option<ErrorInput>,
    stopped: bool,
}
pub(crate) struct CleanupProgress {
    started: Instant,
    deadline: Instant,
    deadline_reason: &'static str,
    state: Mutex<State>,
    notify: Option<Arc<tokio::sync::Notify>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    successful_deletions: u64,
    last_success_monotonic_ns: u64,
}

#[cfg(unix)]
fn monotonic_ns() -> Result<u64, ErrorInput> {
    let mut value = std::mem::MaybeUninit::<libc::timespec>::uninit();
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, value.as_mut_ptr()) } != 0 {
        return Err(ErrorInput::source(std::io::Error::last_os_error()));
    }
    let value = unsafe { value.assume_init() };
    Ok((value.tv_sec as u64) * 1_000_000_000 + value.tv_nsec as u64)
}
#[cfg(not(unix))]
fn monotonic_ns() -> Result<u64, ErrorInput> {
    Err(ErrorInput::message("cleanup clock is unavailable"))
}
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn failure(reason: &'static str, detail: &str, stage: CleanupStage) -> ErrorInput {
    let mut error = sdable_core::error::ErrorScope::named("gitOperationTimedOut").message(detail);
    error.context["cleanupReason"] = serde_json::json!(reason);
    error.context["cleanupStage"] = serde_json::json!(format!("{stage:?}"));
    error.into()
}
impl CleanupProgress {
    fn store_failure(state: &mut State, error: ErrorInput) -> ErrorInput {
        let scope = sdable_core::error::ErrorScope::named("gitOperationFailed");
        let error: ErrorInput = match state.failure.take() {
            Some(previous) => {
                let mut primary = scope.capture(previous);
                primary.handling_failed(scope.capture(error));
                primary.into()
            }
            None => scope.capture(error).into(),
        };
        state.failure = Some(error.clone());
        error
    }
    pub(crate) fn classify_timeout(&self, error: ErrorInput) -> ErrorInput {
        let scope =
            sdable_core::error::ErrorScope::named("processTaskFailed").capture(error.clone());
        if scope.code
            != sdable_core::error::ErrorScope::named("processExecutionTimedOut")
                .descriptor()
                .code
        {
            return error;
        }
        match self.check() {
            Ok(()) => error,
            Err(primary) => {
                let mut primary =
                    sdable_core::error::ErrorScope::named("gitOperationTimedOut").capture(primary);
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
                );
                primary.into()
            }
        }
    }
    pub(crate) fn new(
        started: Instant,
        deadline: Instant,
        caller_deadline: bool,
        notify: Option<Arc<tokio::sync::Notify>>,
    ) -> Result<Arc<Self>, ErrorInput> {
        Ok(Arc::new(Self {
            started,
            deadline,
            deadline_reason: if caller_deadline {
                "callerDeadline"
            } else {
                "cleanupDeadline"
            },
            state: Mutex::new(State {
                stage: CleanupStage::Queued,
                stage_started_ns: monotonic_ns()?,
                count: 0,
                success_ns: None,
                success_ms: None,
                pending: Vec::new(),
                warning: false,
                observed_ms: wall_ms(),
                failure: None,
                stopped: false,
            }),
            notify,
        }))
    }
    pub(crate) fn stage(&self, stage: CleanupStage) -> Result<(), ErrorInput> {
        self.check()?;
        let now = monotonic_ns()?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        state.stage = stage;
        state.stage_started_ns = now;
        state.warning = false;
        state.observed_ms = wall_ms();
        if let Some(notify) = &self.notify {
            notify.notify_one();
        }
        Ok(())
    }
    pub(crate) fn finish_deletion(&self) -> Result<(), ErrorInput> {
        let now = monotonic_ns()?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        if let Some(error) = &state.failure {
            return Err(error.clone());
        }
        if state.stopped {
            return Err(ErrorInput::message("工作区清理已停止"));
        }
        if Instant::now() >= self.deadline {
            let error = failure(self.deadline_reason, "工作区清理总期限已到", state.stage);
            let error = Self::store_failure(&mut state, error);
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        state.stage = CleanupStage::GitFinalization;
        state.stage_started_ns = now;
        state.warning = false;
        state.observed_ms = wall_ms();
        if let Some(notify) = &self.notify {
            notify.notify_one();
        }
        Ok(())
    }
    pub(crate) fn stop(&self, error: ErrorInput) -> ErrorInput {
        match self.state.lock() {
            Ok(mut state) => {
                state.stopped = true;
                state.observed_ms = wall_ms();
                let error = Self::store_failure(&mut state, error);
                if let Some(notify) = &self.notify {
                    notify.notify_one();
                }
                error
            }
            Err(_) => error,
        }
    }
    pub(crate) fn snapshot(&self) -> Result<CleanupSnapshot, ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        Ok(CleanupSnapshot {
            stage: state.stage,
            count: state.count,
            last_success_ms: state.success_ms,
            observed_ms: state.observed_ms,
            elapsed_ms: self.started.elapsed().as_millis() as u64,
            total_ms: self
                .deadline
                .saturating_duration_since(self.started)
                .as_millis() as u64,
            warning: state.warning,
            stopping: state.stopped,
            failure: state.failure.as_ref().map(|error| {
                sdable_core::error::ErrorScope::named("gitOperationFailed").capture(error.clone())
            }),
        })
    }
    fn sample(state: &mut State, sample: Sample, now: u64, wall: u64) -> Result<(), ErrorInput> {
        if sample.successful_deletions == 0 || sample.last_success_monotonic_ns > now {
            return Err(ErrorInput::message("invalid cleanup progress sample"));
        }
        if sample.successful_deletions <= state.count
            || state
                .success_ns
                .is_some_and(|last| sample.last_success_monotonic_ns <= last)
        {
            return Ok(());
        }
        if sample.last_success_monotonic_ns < state.stage_started_ns {
            return Err(ErrorInput::message(
                "cleanup sample predates deletion stage",
            ));
        }
        Self::check_idle(state, sample.last_success_monotonic_ns)?;
        state.count = sample.successful_deletions;
        state.success_ns = Some(sample.last_success_monotonic_ns);
        state.success_ms =
            Some(wall.saturating_sub((now - sample.last_success_monotonic_ns) / 1_000_000));
        state.warning = false;
        state.observed_ms = wall;
        Ok(())
    }
    fn check_idle(state: &mut State, now: u64) -> Result<(), ErrorInput> {
        if state.stage == CleanupStage::Deleting {
            let elapsed = now.saturating_sub(state.success_ns.unwrap_or(state.stage_started_ns));
            let warning = elapsed >= WARNING_NS;
            if warning != state.warning {
                state.observed_ms = wall_ms();
            }
            state.warning = warning;
            if elapsed >= STOP_NS {
                let mut error = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
                    .message("文件删除阶段连续 180 秒未观察到成功删除");
                error.context = serde_json::json!({"cleanupReason":"noProgress", "cleanupStage":"deleting", "limitMs":180000, "lastSuccessMs":state.success_ms, "observedMs":wall_ms(), "successfulDeletions":state.count});
                return Err(error.into());
            }
        }
        Ok(())
    }
}
impl CommandObserver for CleanupProgress {
    fn observe(&self, bytes: &[u8]) -> Result<(), ErrorInput> {
        if self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?
            .stopped
        {
            return Ok(());
        }
        let now = monotonic_ns().map_err(|error| self.stop(error))?;
        let wall = wall_ms();
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        if state.stopped {
            return Ok(());
        }
        if Instant::now() >= self.deadline {
            let error = failure(self.deadline_reason, "工作区清理总期限已到", state.stage);
            let error = Self::store_failure(&mut state, error);
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        for byte in bytes {
            if *byte == b'\n' {
                #[cfg(test)]
                if state.pending.is_empty() || state.pending == b"running 1 test" {
                    state.pending.clear();
                    continue;
                }
                let sample: Sample = match serde_json::from_slice(&state.pending) {
                    Ok(sample) => sample,
                    Err(error) => {
                        let error = Self::store_failure(&mut state, ErrorInput::source(error));
                        state.stopped = true;
                        if let Some(notify) = &self.notify {
                            notify.notify_one();
                        }
                        return Err(error);
                    }
                };
                state.pending.clear();
                let old_warning = state.warning;
                if let Err(error) = Self::sample(&mut state, sample, now, wall) {
                    let error = Self::store_failure(&mut state, error);
                    state.stopped = true;
                    if let Some(notify) = &self.notify {
                        notify.notify_one();
                    }
                    return Err(error);
                }
                if old_warning != state.warning {
                    if let Some(notify) = &self.notify {
                        notify.notify_one();
                    }
                }
            } else {
                if state.pending.len() >= FRAME_LIMIT {
                    let error = Self::store_failure(
                        &mut state,
                        ErrorInput::message("cleanup progress frame exceeds limit"),
                    );
                    state.stopped = true;
                    if let Some(notify) = &self.notify {
                        notify.notify_one();
                    }
                    return Err(error);
                }
                state.pending.push(*byte);
            }
        }
        let old_warning = state.warning;
        let idle = Self::check_idle(&mut state, now);
        if state.warning != old_warning {
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
        }
        if let Err(error) = idle {
            let error = Self::store_failure(&mut state, error);
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        Ok(())
    }
    fn check(&self) -> Result<(), ErrorInput> {
        let now = monotonic_ns().map_err(|error| self.stop(error))?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        if let Some(error) = &state.failure {
            return Err(error.clone());
        }
        if Instant::now() >= self.deadline {
            let error = failure(self.deadline_reason, "工作区清理总期限已到", state.stage);
            let error = Self::store_failure(&mut state, error);
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        let old_warning = state.warning;
        let idle = Self::check_idle(&mut state, now);
        if state.warning != old_warning {
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
        }
        if let Err(error) = idle {
            let error = Self::store_failure(&mut state, error);
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        Ok(())
    }
    fn stopped(&self, error: &ErrorInput) -> ErrorInput {
        let signal =
            sdable_core::error::ErrorScope::named("processTaskFailed").capture(error.clone());
        if signal.context["observedCancellationSignal"] == true {
            if let Ok(mut state) = self.state.lock() {
                state.stopped = true;
                state.observed_ms = wall_ms();
                let result = if state.failure.is_some() {
                    Self::store_failure(&mut state, error.clone())
                } else {
                    error.clone()
                };
                if let Some(notify) = &self.notify {
                    notify.notify_one();
                }
                return result;
            }
            return error.clone();
        }
        self.stop(self.classify_timeout(error.clone()))
    }
    fn finish(&self) -> Result<(), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| ErrorInput::message("cleanup observation lock failed"))?;
        if !state.stopped && !state.pending.is_empty() {
            let error = Self::store_failure(
                &mut state,
                ErrorInput::message("cleanup progress ended with an incomplete frame"),
            );
            state.stopped = true;
            if let Some(notify) = &self.notify {
                notify.notify_one();
            }
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "cleanup_progress/tests.rs"]
mod tests;
