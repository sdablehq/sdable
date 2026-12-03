use super::*;
use std::net::Shutdown;

#[derive(Debug)]
pub(super) struct Connection {
    writer: Mutex<TcpStream>,
    shutdown: TcpStream,
    shutdown_complete: Mutex<bool>,
    requests: Mutex<Option<BTreeMap<String, agents::ToolRequestCancellation>>>,
}

impl Connection {
    pub(super) fn new(stream: &TcpStream) -> Result<Arc<Self>, ErrorInput> {
        Ok(Arc::new(Self {
            writer: Mutex::new(stream.try_clone()?),
            shutdown: stream.try_clone()?,
            shutdown_complete: Mutex::new(false),
            requests: Mutex::new(Some(BTreeMap::new())),
        }))
    }

    pub(super) fn register(self: &Arc<Self>, id: String) -> Result<Request, ErrorInput> {
        let mut requests = self
            .requests
            .lock()
            .map_err(|_| "MCP request lock poisoned")?;
        let requests = requests.as_mut().ok_or("MCP connection is closed")?;
        if requests.contains_key(&id) {
            return Err("Duplicate in-flight MCP request identity".into());
        }
        let cancellation = agents::ToolRequestCancellation::default();
        requests.insert(id.clone(), cancellation.clone());
        Ok(Request {
            connection: Arc::clone(self),
            id,
            cancellation,
        })
    }

    pub(super) fn cancel(&self, id: &str) {
        let request = self
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(|requests| requests.get(id))
            .cloned();
        if let Some(request) = request {
            request.cancel();
        }
    }

    pub(super) fn is_closed(&self) -> bool {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_none()
    }

    pub(super) fn send(&self, message: &Value) -> Result<(), ErrorInput> {
        let mut writer = self.writer.lock().map_err(|_| "MCP writer lock poisoned")?;
        serde_json::to_writer(&mut *writer, message).map_err(ErrorInput::from)?;
        writer.write_all(b"\n")?;
        writer.flush().map_err(ErrorInput::from)
    }

    pub(super) fn close(&self) -> Result<(), ErrorInput> {
        let requests = self
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let shutdown = {
            let mut complete = self
                .shutdown_complete
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if *complete {
                Ok(())
            } else {
                match self.shutdown.shutdown(Shutdown::Both) {
                    Ok(()) => {
                        *complete = true;
                        Ok(())
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotConnected => {
                        *complete = true;
                        Ok(())
                    }
                    Err(error) => Err(ErrorInput::from(error)),
                }
            }
        };
        if let Some(requests) = requests {
            for (_, request) in requests {
                request.cancel();
            }
        }
        shutdown?;
        Ok(())
    }
}

pub(super) struct Request {
    connection: Arc<Connection>,
    id: String,
    pub(super) cancellation: agents::ToolRequestCancellation,
}

impl Drop for Request {
    fn drop(&mut self) {
        if let Some(requests) = self
            .connection
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            requests.remove(&self.id);
        }
    }
}
