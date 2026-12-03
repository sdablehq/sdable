use super::*;
use sdable_core::error::{ErrorScope, ScopedError};
use std::panic::UnwindSafe;

#[derive(Debug)]
struct Worker {
    operation: &'static str,
    handle: thread::JoinHandle<()>,
    finished: mpsc::Receiver<()>,
}

#[derive(Debug, Default)]
struct RequestActivity {
    active: usize,
    last_finished: Option<Instant>,
}

#[derive(Debug)]
pub(super) struct BridgeThreads {
    session_id: String,
    running: AtomicBool,
    clients: Mutex<Vec<Arc<Connection>>>,
    handles: Mutex<Vec<Worker>>,
    closing: Mutex<()>,
    failure: Mutex<Option<ScopedError>>,
    incomplete: Mutex<Option<ScopedError>>,
    instance_id: u64,
    shutdown: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    requests: Mutex<RequestActivity>,
}

impl BridgeThreads {
    pub(super) fn new(session_id: String) -> Self {
        Self {
            session_id,
            running: AtomicBool::new(true),
            clients: Mutex::new(Vec::new()),
            handles: Mutex::new(Vec::new()),
            closing: Mutex::new(()),
            failure: Mutex::new(None),
            incomplete: Mutex::new(None),
            instance_id: {
                static NEXT_BRIDGE: AtomicU64 = AtomicU64::new(1);
                NEXT_BRIDGE.fetch_add(1, Ordering::Relaxed)
            },
            shutdown: Mutex::new(None),
            requests: Mutex::new(RequestActivity::default()),
        }
    }

    #[cfg(test)]
    pub(super) fn handles_empty(&self) -> bool {
        self.handles.lock().unwrap().is_empty()
    }

    pub(super) fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }
    pub(super) fn running(&self) -> &AtomicBool {
        &self.running
    }

    pub(super) fn install_shutdown(&self, shutdown: tokio::sync::oneshot::Sender<()>) {
        let mut signal = self
            .shutdown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.is_running() {
            *signal = Some(shutdown);
        } else {
            let _ = shutdown.send(());
        }
    }

    pub(super) fn admit_request(self: &Arc<Self>) -> Result<RequestUse, ErrorInput> {
        let _admission = self
            .clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !self.is_running() {
            return Err(self.closed_admission());
        }
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active += 1;
        Ok(RequestUse(Arc::clone(self)))
    }

    pub(super) fn request_activity(&self) -> (usize, Option<Instant>) {
        let requests = self
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (requests.active, requests.last_finished)
    }

    pub(super) fn start(
        self: &Arc<Self>,
        operation: &'static str,
        essential: bool,
        work: impl FnOnce() -> Result<(), ErrorInput> + Send + UnwindSafe + 'static,
    ) -> Result<(), ErrorInput> {
        self.start_inner(operation, essential, None, work)
    }

    pub(super) fn start_client(
        self: &Arc<Self>,
        connection: Arc<Connection>,
        work: impl FnOnce() -> Result<(), ErrorInput> + Send + UnwindSafe + 'static,
    ) -> Result<(), ErrorInput> {
        self.start_inner("mcpClient", false, Some(connection), work)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "Session MCP owner registers and receives each thread before its work starts"
    )]
    fn start_inner(
        self: &Arc<Self>,
        operation: &'static str,
        essential: bool,
        connection: Option<Arc<Connection>>,
        work: impl FnOnce() -> Result<(), ErrorInput> + Send + UnwindSafe + 'static,
    ) -> Result<(), ErrorInput> {
        let mut handles = self
            .handles
            .lock()
            .map_err(|_| "MCP thread ownership lock poisoned")?;
        let mut index = 0;
        while index < handles.len() {
            if handles[index].handle.is_finished() {
                let worker = handles.swap_remove(index);
                self.receive_join(worker.handle.join());
            } else {
                index += 1;
            }
        }
        let mut clients = self
            .clients
            .lock()
            .map_err(|_| "MCP client ownership lock poisoned")?;
        if !self.is_running() {
            return Err(self.closed_admission());
        }
        let owner = Arc::clone(self);
        let cleanup_connection = connection.clone();
        let (start, ready) = mpsc::channel();
        let (complete, finished) = mpsc::channel::<()>();
        let handle = thread::Builder::new()
            .name(operation.into())
            .spawn(move || {
                let _complete = complete;
                if ready.recv().is_err() {
                    return;
                }
                let outcome = crate::response::unwind::sync(operation, move || {
                    work().map_err(|error| ErrorScope::named("agentTransportFailed").capture(error))
                })
                .and_then(std::convert::identity);
                if let Some(connection) = cleanup_connection {
                    owner.close_client(&connection);
                }
                if let Err(mut error) = outcome {
                    owner.record(operation, &mut error);
                    if essential {
                        owner.retain_failure(error);
                        owner.stop();
                    }
                }
            })
            .map_err(ErrorInput::from)?;
        if let Some(connection) = connection {
            clients.push(connection);
        }
        handles.push(Worker {
            operation,
            handle,
            finished,
        });
        start.send(()).map_err(ErrorInput::source)?;
        Ok(())
    }

    fn close_client(&self, connection: &Arc<Connection>) {
        match connection.close() {
            Ok(()) => {
                self.clients
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .retain(|entry| !Arc::ptr_eq(entry, connection));
            }
            Err(error) => {
                let mut error = ErrorScope::named("agentTransportFailed").capture(error);
                self.record("mcpClientShutdown", &mut error);
                self.retain_failure(error);
            }
        }
    }

    pub(super) fn broadcast_tools_changed(&self) {
        let clients = self
            .clients
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for connection in clients {
            if let Err(error) = connection.send(&json!({"event":"toolsChanged"})) {
                let mut error = ErrorScope::named("agentTransportFailed").capture(error);
                self.record("mcpToolsChanged", &mut error);
                self.close_client(&connection);
            }
        }
    }

    fn record(&self, operation: &str, error: &mut ScopedError) {
        if let Some(context) = error.context.as_object_mut() {
            context.insert("sessionId".into(), self.session_id.clone().into());
            context.insert("bridgeInstance".into(), self.instance_id.into());
            context.insert("operation".into(), operation.into());
        }
        crate::runtime_log::host_diagnostics::record(error);
    }

    pub(super) fn fail_listener(&self, mut error: ScopedError) {
        self.record("mcpListener", &mut error);
        self.retain_failure(error);
        self.stop();
    }

    fn retain_failure(&self, error: ScopedError) {
        let mut failure = self
            .failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(primary) = failure.as_mut() {
            if primary.error_id() != error.error_id() {
                primary.handling_failed(error);
            }
        } else {
            *failure = Some(error);
        }
    }

    fn closed_admission(&self) -> ErrorInput {
        ErrorInput::source(sdable_core::error::OperationRejection {
            message: "MCP bridge is closing".into(),
            data: Some(json!({"sessionId": self.session_id, "bridgeInstance": self.instance_id})),
            source: None,
        })
    }

    fn closing_error(&self, detail: &str) -> ScopedError {
        let mut error = ErrorScope::named("agentTransportFailed").message(detail);
        if let Some(context) = error.context.as_object_mut() {
            context.insert("sessionId".into(), self.session_id.clone().into());
            context.insert("bridgeInstance".into(), self.instance_id.into());
            context.insert("operation".into(), "mcpClose".into());
        }
        error
    }

    fn receive_join(&self, outcome: thread::Result<()>) {
        if let Err(payload) = outcome {
            let mut error = crate::response::unwind::panic_failure("mcpThreadCompletion", payload);
            self.record("mcpThreadCompletion", &mut error);
            self.retain_failure(error);
        }
    }

    fn stop(&self) {
        let clients = {
            let clients = self
                .clients
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.running.store(false, Ordering::Release);
            clients.clone()
        };
        if let Some(shutdown) = self
            .shutdown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            let _ = shutdown.send(());
        }
        mcp_registry::wake();
        for connection in clients {
            self.close_client(&connection);
        }
    }

    pub(super) fn try_begin_idle_close(&self, selected_at: Instant) -> Result<bool, ErrorInput> {
        let _clients = self
            .clients
            .lock()
            .map_err(|_| "MCP client ownership lock poisoned")?;
        let requests = self
            .requests
            .lock()
            .map_err(|_| "MCP activity lock poisoned")?;
        if requests.active != 0 || requests.last_finished.is_some_and(|at| at > selected_at) {
            return Ok(false);
        }
        self.running.store(false, Ordering::Release);
        Ok(true)
    }

    #[cfg(test)]
    pub(super) fn try_close_idle(&self, selected_at: Instant) -> Result<bool, ErrorInput> {
        if !self.try_begin_idle_close(selected_at)? {
            return Ok(false);
        }
        self.close().map(|()| true)
    }

    pub(super) fn close(&self) -> Result<(), ErrorInput> {
        self.close_until(Instant::now() + Duration::from_secs(2))
    }

    pub(super) fn retry_close(&self) -> Result<(), ErrorInput> {
        self.retry_close_until(Instant::now() + Duration::from_secs(2))
    }

    pub(super) fn retry_close_until(&self, deadline: Instant) -> Result<(), ErrorInput> {
        let _closing = self
            .closing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = self
            .failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match self.finish_close(deadline) {
            Ok(()) => Ok(()),
            Err(error) => {
                let Some(mut previous) = previous else {
                    return Err(error);
                };
                let remaining: Vec<_> = self
                    .handles
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .iter()
                    .map(|worker| worker.operation)
                    .collect();
                let mut failure = self
                    .failure
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(current) = failure.take() {
                    previous.handling_failed(current);
                }
                drop(error);
                if let Some(context) = previous.context.as_object_mut() {
                    context.insert("remainingWorkers".into(), json!(remaining));
                }
                *failure = Some(previous.clone());
                Err(previous.into())
            }
        }
    }

    pub(super) fn close_until(&self, deadline: Instant) -> Result<(), ErrorInput> {
        let _closing = self
            .closing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.finish_close(deadline)
    }

    fn finish_close(&self, deadline: Instant) -> Result<(), ErrorInput> {
        self.stop();
        let batch = std::mem::take(
            &mut *self
                .handles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        let mut pending = Vec::new();
        for worker in batch {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if matches!(
                worker.finished.recv_timeout(remaining),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                pending.push(worker);
            } else {
                self.receive_join(worker.handle.join());
            }
        }
        let remaining: Vec<_> = pending.iter().map(|worker| worker.operation).collect();
        self.handles
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(pending);
        let failure = self
            .failure
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(mut error) = failure {
            if let Some(context) = error.context.as_object_mut() {
                context.insert("remainingWorkers".into(), json!(remaining));
            }
            return Err(error.into());
        }
        let mut incomplete = self
            .incomplete
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !remaining.is_empty() {
            let error = incomplete
                .get_or_insert_with(|| self.closing_error("MCP bridge work has not finished"));
            if let Some(context) = error.context.as_object_mut() {
                context.insert("remainingWorkers".into(), json!(remaining));
            }
            return Err(error.clone().into());
        }
        drop(incomplete.take());
        Ok(())
    }
}

pub(super) struct RequestUse(Arc<BridgeThreads>);

impl Drop for RequestUse {
    fn drop(&mut self) {
        let mut requests = self
            .0
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        requests.active -= 1;
        if requests.active == 0 {
            requests.last_finished = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests;
