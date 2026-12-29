use crate::json_lines;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, BufRead, Write},
    net::{Shutdown, TcpStream},
    sync::{Arc, Mutex},
};

pub trait Cancellation: Default + Clone {
    fn cancel(&self);
}

pub enum Reply {
    Result(Value),
    InvalidParams(String),
}

impl Reply {
    pub fn frame(&self, id: Value) -> Value {
        match self {
            Self::Result(result) => json!({"id":id, "result":result}),
            Self::InvalidParams(message) => {
                json!({"id":id, "error":{"code":-32602, "message":message}})
            }
        }
    }
}

pub enum Operation<'a> {
    List,
    Call {
        name: &'a str,
        arguments: Option<&'a Value>,
    },
}

pub fn operation(request: &Value) -> Operation<'_> {
    if request.get("list").and_then(Value::as_bool) == Some(true) {
        Operation::List
    } else {
        Operation::Call {
            name: request
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            arguments: request.get("arguments"),
        }
    }
}

#[derive(Debug)]
pub struct Connection<C> {
    writer: Mutex<TcpStream>,
    shutdown: TcpStream,
    shutdown_complete: Mutex<bool>,
    requests: Mutex<Option<BTreeMap<String, C>>>,
}

impl<C: Cancellation> Connection<C> {
    pub fn new(stream: &TcpStream) -> io::Result<Arc<Self>> {
        // Configure the socket before admission. On macOS, setting the timeout
        // after a concurrent shutdown can fail with EINVAL instead of yielding EOF.
        let shutdown = stream.try_clone()?;
        shutdown.set_read_timeout(Some(std::time::Duration::from_millis(200)))?;
        Ok(Arc::new(Self {
            writer: Mutex::new(stream.try_clone()?),
            shutdown,
            shutdown_complete: Mutex::new(false),
            requests: Mutex::new(Some(BTreeMap::new())),
        }))
    }

    // shutdown on a duplicated Windows socket need not wake an already
    // blocked read. Retry below BufReader so timeouts cannot split a frame.
    pub fn reader(&self) -> impl io::Read + '_ {
        struct Reader<'a, C> {
            connection: &'a Connection<C>,
        }
        impl<C: Cancellation> io::Read for Reader<'_, C> {
            fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
                while !self.connection.is_closed() {
                    match (&self.connection.shutdown).read(bytes) {
                        Err(error)
                            if matches!(
                                error.kind(),
                                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                            ) =>
                        {
                            continue;
                        }
                        Err(_) if self.connection.is_closed() => return Ok(0),
                        result => return result,
                    }
                }
                Ok(0)
            }
        }
        Reader { connection: self }
    }

    pub fn requests<'a>(
        &'a self,
        reader: impl BufRead + 'a,
        token: &'a str,
    ) -> impl Iterator<Item = io::Result<(Value, Value)>> + 'a {
        json_lines(reader).filter_map(move |frame| {
            let request = match frame {
                Ok(request) => request,
                Err(error) => return Some(Err(error)),
            };
            if request.get("token").and_then(Value::as_str) != Some(token)
                || request.get("authenticate").and_then(Value::as_bool) == Some(true)
            {
                return None;
            }
            if let Some(cancel) = request.get("cancel") {
                self.cancel(&cancel.to_string());
                return None;
            }
            let id = request.get("id")?;
            if !id.is_string() && !id.is_number() {
                return None;
            }
            Some(Ok((id.clone(), request)))
        })
    }

    pub fn register(self: &Arc<Self>, id: &Value) -> io::Result<Request<C>> {
        let id = id.to_string();
        let mut requests = self
            .requests
            .lock()
            .map_err(|_| io::Error::other("MCP request lock poisoned"))?;
        let requests = requests.as_mut().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotConnected, "MCP connection is closed")
        })?;
        if requests.contains_key(&id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate in-flight MCP request identity",
            ));
        }
        let cancellation = C::default();
        requests.insert(id.clone(), cancellation.clone());
        Ok(Request {
            connection: Arc::clone(self),
            id,
            cancellation,
        })
    }

    fn cancel(&self, id: &str) {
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

    pub fn is_closed(&self) -> bool {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_none()
    }

    pub fn send(&self, message: &Value) -> io::Result<()> {
        let mut writer = self
            .writer
            .lock()
            .map_err(|_| io::Error::other("MCP writer lock poisoned"))?;
        serde_json::to_writer(&mut *writer, message).map_err(io::Error::other)?;
        writer.write_all(b"\n")?;
        writer.flush()
    }

    pub fn close(&self) -> io::Result<()> {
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
                    Err(error) => Err(error),
                }
            }
        };
        if let Some(requests) = requests {
            for (_, request) in requests {
                request.cancel();
            }
        }
        shutdown
    }
}

pub struct Request<C> {
    connection: Arc<Connection<C>>,
    id: String,
    pub cancellation: C,
}

impl<C> Drop for Request<C> {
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
