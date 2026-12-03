use super::*;

struct HistoryRequest {
    provider_session_id: String,
    sdable_session_id: String,
}

#[derive(Default)]
struct State {
    requests: BTreeMap<i64, HistoryRequest>,
    last_finished: Option<Instant>,
}

pub(in crate::agent_runtime) struct HistoryRequests {
    state: Mutex<State>,
    pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
    sessions: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
    replaying: Arc<Mutex<BTreeSet<String>>>,
    alive: Arc<AtomicBool>,
}

impl HistoryRequests {
    pub(in crate::agent_runtime) fn new(
        pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
        sessions: Arc<Mutex<BTreeMap<String, mpsc::Sender<Value>>>>,
        replaying: Arc<Mutex<BTreeSet<String>>>,
        alive: Arc<AtomicBool>,
    ) -> Self {
        Self {
            state: Mutex::new(State::default()),
            pending,
            sessions,
            replaying,
            alive,
        }
    }

    pub(super) fn begin(
        &self,
        id: i64,
        sdable_session: &str,
        provider_session: &str,
    ) -> Result<(HistoryReceiver<'_>, mpsc::Receiver<Value>), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP history request owner lock poisoned")?;
        if !self.alive.load(Ordering::Acquire) {
            return Err("ACP response reader is closed; history request rejected".into());
        }
        if !state.requests.is_empty() {
            return Err("Original ACP history request has not finished; retry after its actual response or transport close".into());
        }
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP session routing lock poisoned")?;
        if sessions.contains_key(provider_session) {
            return Err("ACP session already has an active receiver".into());
        }
        let mut replaying = self
            .replaying
            .lock()
            .map_err(|_| "ACP replay lock poisoned")?;
        let mut pending = self
            .pending
            .lock()
            .map_err(|_| "ACP request lock poisoned")?;
        let (sender, receiver) = mpsc::channel();
        sessions.insert(provider_session.to_owned(), sender.clone());
        replaying.insert(provider_session.to_owned());
        pending.insert(id, sender);
        mcp_registry::begin_history_read(sdable_session);
        state.requests.insert(
            id,
            HistoryRequest {
                provider_session_id: provider_session.to_owned(),
                sdable_session_id: sdable_session.to_owned(),
            },
        );
        Ok((
            HistoryReceiver {
                owner: self,
                request_id: id,
                dispatched: false,
            },
            receiver,
        ))
    }

    pub(in crate::agent_runtime) fn allow_request(
        &self,
        id: Option<i64>,
    ) -> Result<(), ErrorInput> {
        let state = self
            .state
            .lock()
            .map_err(|_| "ACP history request owner lock poisoned")?;
        if state.requests.is_empty() || id.is_some_and(|id| state.requests.contains_key(&id)) {
            Ok(())
        } else {
            Err("Original ACP history request has not finished; new Session work must wait for its actual response or transport close".into())
        }
    }

    pub(in crate::agent_runtime) fn last_finished(&self) -> Result<Option<Instant>, ErrorInput> {
        Ok(self
            .state
            .lock()
            .map_err(|_| "ACP history request owner lock poisoned")?
            .last_finished)
    }

    pub(in crate::agent_runtime) fn complete(&self, id: i64) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.release(&mut state, id, true);
    }

    pub(in crate::agent_runtime) fn close(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.alive.store(false, Ordering::Release);
        for id in state.requests.keys().copied().collect::<Vec<_>>() {
            self.release(&mut state, id, true);
        }
    }

    fn release(&self, state: &mut State, id: i64, finished: bool) {
        let Some(request) = state.requests.remove(&id) else {
            return;
        };
        self.sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&request.provider_session_id);
        self.replaying
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&request.provider_session_id);
        mcp_registry::end_history_read(&request.sdable_session_id);
        if finished {
            state.last_finished = Some(Instant::now());
        }
    }
}

pub(super) struct HistoryReceiver<'a> {
    owner: &'a HistoryRequests,
    request_id: i64,
    dispatched: bool,
}

impl HistoryReceiver<'_> {
    pub(super) fn dispatch(&mut self) {
        self.dispatched = true;
    }
    pub(super) fn unwritten(&mut self) {
        self.dispatched = false;
    }
}

impl Drop for HistoryReceiver<'_> {
    fn drop(&mut self) {
        if !self.dispatched {
            let mut state = self
                .owner
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.owner
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&self.request_id);
            self.owner.release(&mut state, self.request_id, false);
        }
    }
}

impl AcpServer {
    pub(in crate::agent_runtime) fn require_history_request_idle(&self) -> Result<(), ErrorInput> {
        self.history_requests.allow_request(None)
    }
    pub(in crate::agent_runtime) fn last_history_request_finished(
        &self,
    ) -> Result<Option<Instant>, ErrorInput> {
        self.history_requests.last_finished()
    }
}
