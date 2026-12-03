use super::*;
use sdable_core::error::{ErrorScope, ScopedError};
use std::panic::UnwindSafe;

struct Worker {
    operation: &'static str,
    reader: bool,
    handle: thread::JoinHandle<()>,
}

pub(super) struct ProcessWorkers {
    label: String,
    session_id: String,
    handles: Mutex<Vec<Worker>>,
    failure: Mutex<Option<ScopedError>>,
}

impl ProcessWorkers {
    pub(super) fn new(label: &str, session_id: &str) -> Self {
        Self {
            label: label.into(),
            session_id: session_id.into(),
            handles: Mutex::new(Vec::new()),
            failure: Mutex::new(None),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "ACP process owner registers and receives reader/retirement threads before execution"
    )]
    pub(super) fn start(
        self: &Arc<Self>,
        operation: &'static str,
        reader: bool,
        work: impl FnOnce() -> Result<(), ErrorInput> + Send + UnwindSafe + 'static,
        finish: impl FnOnce(Option<&ScopedError>) + Send + UnwindSafe + 'static,
    ) -> Result<(), ErrorInput> {
        let mut handles = self
            .handles
            .lock()
            .map_err(|_| "ACP worker ownership lock poisoned")?;
        self.reap(&mut handles);
        let owner = Arc::clone(self);
        let (release, registered) = mpsc::channel();
        let handle = thread::Builder::new()
            .name(operation.into())
            .spawn(move || {
                if registered.recv().is_err() {
                    return;
                }
                let mut failure = crate::response::unwind::sync(operation, move || {
                    work().map_err(|error| ErrorScope::named("agentTransportFailed").capture(error))
                })
                .and_then(std::convert::identity)
                .err();
                if let Some(error) = failure.as_mut() {
                    if reader {
                        owner.retain_reader_failure(error);
                    }
                    owner.record(operation, error);
                }
                let observed = std::panic::AssertUnwindSafe(failure.as_ref());
                if let Err(error) =
                    crate::response::unwind::sync("acpWorkerSettlement", move || finish(*observed))
                {
                    if let Some(primary) = failure.as_mut() {
                        primary.handling_failed(error);
                    } else {
                        failure = Some(error);
                    }
                    if let Some(error) = failure.as_mut() {
                        if reader {
                            owner.retain_reader_failure(error);
                        }
                        owner.record(operation, error);
                    }
                }
            })
            .map_err(ErrorInput::from)?;
        handles.push(Worker {
            operation,
            reader,
            handle,
        });
        release.send(()).map_err(ErrorInput::source)?;
        Ok(())
    }

    pub(super) fn record(&self, operation: &str, error: &mut ScopedError) {
        if let Some(context) = error.context.as_object_mut() {
            context
                .entry("operation")
                .or_insert_with(|| operation.into());
            context.insert("connection".into(), self.label.clone().into());
            if !self.session_id.is_empty() {
                context.insert("sessionId".into(), self.session_id.clone().into());
            }
        }
        crate::runtime_log::host_diagnostics::record(error);
    }

    fn retain_reader_failure(&self, error: &ScopedError) {
        if let Ok(mut failure) = self.failure.lock() {
            if let Some(primary) = failure.as_mut() {
                primary.handling_failed(error.clone());
            } else {
                *failure = Some(error.clone());
            }
        }
    }

    pub(super) fn failure(&self) -> Option<ScopedError> {
        self.failure.lock().ok().and_then(|failure| failure.clone())
    }

    pub(super) fn acknowledge_completed_failure(&self) {
        if self.readers_complete()
            && let Ok(mut failure) = self.failure.lock()
        {
            failure.take();
        }
    }

    fn reap(&self, handles: &mut Vec<Worker>) {
        let mut index = 0;
        while index < handles.len() {
            if handles[index].handle.is_finished() {
                let worker = handles.swap_remove(index);
                if let Err(payload) = worker.handle.join() {
                    let mut error =
                        crate::response::unwind::panic_failure(worker.operation, payload);
                    self.record(worker.operation, &mut error);
                }
            } else {
                index += 1;
            }
        }
    }

    pub(super) fn readers_complete(&self) -> bool {
        let mut handles = self
            .handles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.reap(&mut handles);
        !handles.iter().any(|worker| worker.reader)
    }

    #[cfg(test)]
    pub(super) fn wait_readers_until(&self, deadline: Instant) -> bool {
        loop {
            if self.readers_complete() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests;
