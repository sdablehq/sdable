use super::*;

pub(in crate::agent_runtime) struct CloseProtocol {
    supported: bool,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
    next_id: Arc<AtomicU64>,
    sessions: BTreeMap<String, SessionClose>,
}
enum SessionClose {
    Open,
    Waiting {
        id: i64,
        response: mpsc::Receiver<Value>,
    },
    Closed,
    Failed(ScopedError),
}
impl CloseProtocol {
    pub(in crate::agent_runtime) fn new(
        supported: bool,
        stdin: Arc<Mutex<Option<ChildStdin>>>,
        pending: Arc<Mutex<BTreeMap<i64, mpsc::Sender<Value>>>>,
        next_id: Arc<AtomicU64>,
    ) -> Self {
        Self {
            supported,
            stdin,
            pending,
            next_id,
            sessions: BTreeMap::new(),
        }
    }
    pub(super) fn register(&mut self, session: &str) {
        self.sessions
            .entry(session.to_owned())
            .or_insert(SessionClose::Open);
    }
    pub(super) fn activate(&mut self, session: &str) -> bool {
        let acquired = !matches!(self.sessions.get(session), Some(SessionClose::Open));
        self.sessions.insert(session.to_owned(), SessionClose::Open);
        acquired
    }
    pub(super) fn retry_failed(&mut self) {
        self.retry_failed_for(None);
    }
    pub(super) fn retry_failed_for(&mut self, target: Option<&str>) {
        for (session, close) in &mut self.sessions {
            if target.is_some_and(|target| session != target) {
                continue;
            }
            if matches!(close, SessionClose::Failed(_)) {
                *close = SessionClose::Open;
            }
        }
    }
    pub(super) fn contains(&self, session: &str) -> bool {
        self.sessions.contains_key(session)
    }
    pub(super) fn is_closed(&self, session: &str) -> bool {
        matches!(self.sessions.get(session), Some(SessionClose::Closed))
    }
    #[cfg(unix)]
    pub(super) fn has_unsent_notifications_only(&self) -> bool {
        self.supported
            && self
                .sessions
                .values()
                .any(|close| matches!(close, SessionClose::Open))
            && self
                .sessions
                .values()
                .all(|close| matches!(close, SessionClose::Open | SessionClose::Closed))
    }
    pub(super) fn notify(&mut self) -> Result<bool, ErrorInput> {
        self.notify_for(None)
    }
    pub(super) fn notify_for(&mut self, target: Option<&str>) -> Result<bool, ErrorInput> {
        if !self.supported {
            return Ok(true);
        }
        for (session, close) in &mut self.sessions {
            if target.is_some_and(|target| session != target) {
                continue;
            }
            if !matches!(close, SessionClose::Open) {
                continue;
            }
            let mut input = match self.stdin.try_lock() {
                Ok(input) => input,
                Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
                Err(_) => return Err("ACP stdin lock poisoned".into()),
            };
            let input = input
                .as_mut()
                .ok_or("ACP input closed before negotiated Session release")?;
            let id = self.next_id.fetch_add(1, Ordering::Relaxed) as i64;
            let (sender, response) = mpsc::channel();
            self.pending
                .lock()
                .map_err(|_| "ACP request lock poisoned")?
                .insert(id, sender);
            let frame = json!({"jsonrpc":"2.0", "id":id, "method":"session/close", "params":{"sessionId":session}});
            match atomic_close_write(input, frame) {
                Ok(true) => {}
                Ok(false) => {
                    self.pending
                        .lock()
                        .map_err(|_| "ACP request lock poisoned")?
                        .remove(&id);
                    return Ok(false);
                }
                Err(error) => {
                    self.pending
                        .lock()
                        .map_err(|_| "ACP request lock poisoned")?
                        .remove(&id);
                    return Err(error);
                }
            }
            *close = SessionClose::Waiting { id, response };
        }
        Ok(true)
    }
    pub(super) fn observe(&mut self) -> Result<bool, ErrorInput> {
        self.observe_for(None)
    }
    pub(super) fn observe_for(&mut self, target: Option<&str>) -> Result<bool, ErrorInput> {
        if !self.supported {
            return Ok(true);
        }
        let mut complete = true;
        for (session, close) in &mut self.sessions {
            if target.is_some_and(|target| session != target) {
                continue;
            }
            match close {
                SessionClose::Closed => {}
                SessionClose::Failed(error) => return Err(error.clone().into()),
                SessionClose::Open => complete = false,
                SessionClose::Waiting { id, response } => match response.try_recv() {
                    Ok(value) => {
                        let result = agents::rpc_response(&value, *id)
                            .ok_or("ACP Session release ended without a protocol response")?;
                        match result {
                            Ok(_) => *close = SessionClose::Closed,
                            Err(input) => {
                                let error =
                                    ErrorScope::named("agentTransportFailed").capture(input);
                                *close = SessionClose::Failed(error.clone());
                                return Err(error.into());
                            }
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => complete = false,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        return Err("ACP Session release response reader ended".into());
                    }
                },
            }
        }
        Ok(complete)
    }
}

fn atomic_close_write(input: &mut ChildStdin, frame: Value) -> Result<bool, ErrorInput> {
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        let fd = input.as_raw_fd();
        let mut bytes = serde_json::to_vec(&frame).map_err(ErrorInput::from)?;
        bytes.push(b'\n');
        let bound = unsafe { libc::fpathconf(fd, libc::_PC_PIPE_BUF) };
        if bound < 1 {
            return Err(ErrorInput::source(std::io::Error::last_os_error())
                .context("Cannot establish ACP atomic pipe write bound"));
        }
        if bytes.len() > bound as usize {
            return Err("ACP lifecycle request exceeds the supported atomic pipe frame bound; input remains unchanged".into());
        }
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 {
            return Err(ErrorInput::source(std::io::Error::last_os_error()));
        }
        if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(ErrorInput::source(std::io::Error::last_os_error()));
        }
        let written = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        let result = if written == bytes.len() as isize {
            Ok(true)
        } else if written < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::WouldBlock {
                Ok(false)
            } else {
                Err(ErrorInput::source(error))
            }
        } else {
            Err("ACP lifecycle pipe violated its atomic write bound; partial protocol outcome retained".into())
        };
        if unsafe { libc::fcntl(fd, libc::F_SETFL, flags) } < 0 {
            let restore = ErrorScope::named("agentTransportFailed").capture(
                ErrorInput::source(std::io::Error::last_os_error())
                    .context("Could not restore ACP input pipe flags"),
            );
            return Err(match result {
                Err(input) => {
                    let mut primary = ErrorScope::named("agentTransportFailed").capture(input);
                    primary.handling_failed(restore);
                    primary.into()
                }
                Ok(_) => restore.into(),
            });
        }
        result
    }
    #[cfg(not(unix))]
    {
        let _ = (input, frame);
        Err("Bounded ACP lifecycle writes are unavailable on this platform".into())
    }
}
