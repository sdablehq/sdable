use super::*;
use std::future::Future;
use std::io::{Cursor, Read};
use std::net::SocketAddr;
use std::sync::Weak;
use tokio::io::{AsyncBufReadExt, AsyncReadExt};
use tokio::sync::oneshot;

type Accepted = std::io::Result<(tokio::net::TcpStream, SocketAddr)>;
type Routes = Arc<Mutex<BTreeMap<String, Weak<BridgeRoute>>>>;
#[cfg(test)]
pub(super) type InjectedFailure = (std::io::Error, mpsc::Sender<()>);

#[derive(Debug)]
pub(in crate::agent_runtime) struct ProviderMcpListener {
    pub(super) endpoint: String,
    routes: Routes,
    owner: Arc<BridgeThreads>,
    #[cfg(test)]
    failure: Mutex<Option<oneshot::Sender<InjectedFailure>>>,
}

#[derive(Debug)]
pub(super) struct BridgeRoute {
    pub(super) session: String,
    pub(super) owner: Arc<BridgeThreads>,
}

impl ProviderMcpListener {
    #[expect(
        clippy::disallowed_methods,
        reason = "The registered BridgeThreads listener owns this synchronous runtime entry and receives its result and panic."
    )]
    pub(in crate::agent_runtime) fn start(adapter: &str) -> Result<Arc<Self>, ErrorInput> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(ErrorInput::from)?;
        listener.set_nonblocking(true).map_err(ErrorInput::from)?;
        let endpoint = listener.local_addr().map_err(ErrorInput::from)?.to_string();
        let owner = Arc::new(BridgeThreads::new(format!("provider:{adapter}")));
        let routes = Routes::default();
        let worker_routes = Arc::clone(&routes);
        let (shutdown, stopped) = oneshot::channel();
        #[cfg(test)]
        let (failure, injected) = oneshot::channel();
        owner.install_shutdown(shutdown);
        let runtime = tauri::async_runtime::handle();
        let listener_owner = Arc::clone(&owner);
        owner.start(
            "mcpListener",
            true,
            std::panic::AssertUnwindSafe(move || {
                let result = runtime.block_on(run(
                    listener,
                    &worker_routes,
                    stopped,
                    #[cfg(test)]
                    injected,
                ));
                if let Err(error) = result {
                    let failure = sdable_core::error::ErrorScope::named("agentTransportFailed")
                        .capture(error);
                    if let Ok(routes) = worker_routes.lock() {
                        listener_owner.fail_listener(failure.clone());
                        for route in routes.values().filter_map(Weak::upgrade) {
                            route.owner.fail_listener(failure.clone());
                        }
                    }
                    return Err(failure.into());
                }
                Ok(())
            }),
        )?;
        Ok(Arc::new(Self {
            endpoint,
            routes,
            owner,
            #[cfg(test)]
            failure: Mutex::new(Some(failure)),
        }))
    }

    pub(in crate::agent_runtime) fn is_running(&self) -> bool {
        self.owner.is_running()
    }

    pub(super) fn register(
        &self,
        token: String,
        route: &Arc<BridgeRoute>,
    ) -> Result<(), ErrorInput> {
        let mut routes = self
            .routes
            .lock()
            .map_err(|_| "MCP route owner lock poisoned")?;
        if !self.is_running() {
            return Err("Provider MCP listener stopped".into());
        }
        routes.insert(token, Arc::downgrade(route));
        Ok(())
    }

    pub(super) fn unregister(&self, token: &str) {
        if let Ok(mut routes) = self.routes.lock() {
            routes.remove(token);
        }
    }

    pub(in crate::agent_runtime) fn close_until(
        &self,
        deadline: Instant,
        retry: bool,
    ) -> Result<(), ErrorInput> {
        if retry {
            self.owner.retry_close_until(deadline)
        } else {
            self.owner.close_until(deadline)
        }
    }

    #[cfg(test)]
    pub(super) fn close(&self) -> Result<(), ErrorInput> {
        self.owner.close()
    }

    #[cfg(test)]
    pub(super) fn fail_for_test(&self, error: std::io::Error) {
        let (observed, received) = mpsc::channel();
        self.failure
            .lock()
            .unwrap()
            .take()
            .unwrap()
            .send((error, observed))
            .unwrap();
        received.recv_timeout(Duration::from_secs(2)).unwrap();
    }
}

impl Drop for ProviderMcpListener {
    fn drop(&mut self) {
        if let Err(error) = self.owner.close() {
            let mut error =
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
            crate::runtime_log::host_diagnostics::record(&mut error);
        }
    }
}

async fn accept_or_shutdown(
    accept: impl Future<Output = Accepted>,
    shutdown: &mut oneshot::Receiver<()>,
) -> Option<Accepted> {
    tokio::select! {
        biased;
        _ = shutdown => None,
        accepted = accept => Some(accepted),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The Provider listener owns every handshake in this bounded JoinSet and receives or cancels it before closing."
)]
async fn run(
    listener: TcpListener,
    routes: &Routes,
    mut shutdown: oneshot::Receiver<()>,
    #[cfg(test)] mut injected_failure: oneshot::Receiver<InjectedFailure>,
) -> Result<(), ErrorInput> {
    const MAX_HANDSHAKES: usize = 64;
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let mut handshakes = tokio::task::JoinSet::new();
    loop {
        let accept = async {
            #[cfg(test)]
            {
                tokio::select! {
                    failure = &mut injected_failure => {
                        let (error, observed) = failure.map_err(std::io::Error::other)?;
                        let _ = observed.send(());
                        Err(error)
                    },
                    accepted = listener.accept() => accepted,
                }
            }
            #[cfg(not(test))]
            listener.accept().await
        };
        tokio::select! {
            biased;
            joined = handshakes.join_next(), if !handshakes.is_empty() => {
                if let Some(Err(error)) = joined {
                    return Err(ErrorInput::source(error));
                }
            },
            accepted = accept_or_shutdown(accept, &mut shutdown) => {
                let Some(accepted) = accepted else { break };
                let (stream, _) = accepted?;
                if handshakes.len() < MAX_HANDSHAKES {
                    let routes = Arc::clone(routes);
                    handshakes.spawn(async move {
                        let _ = tokio::time::timeout(Duration::from_secs(5), bind_client(stream, routes)).await;
                    });
                }
            }
        }
    }
    handshakes.shutdown().await;
    Ok(())
}

async fn bind_client(stream: tokio::net::TcpStream, routes: Routes) -> Result<(), ErrorInput> {
    const MAX_FIRST_REQUEST: u64 = 16 * 1024 * 1024;
    let mut reader = tokio::io::BufReader::new(stream);
    let mut prefix = Vec::new();
    (&mut reader)
        .take(MAX_FIRST_REQUEST)
        .read_until(b'\n', &mut prefix)
        .await?;
    if prefix.last() != Some(&b'\n') {
        return Ok(());
    }
    let request: Value = serde_json::from_slice(&prefix).map_err(ErrorInput::source)?;
    let Some(token) = request.get("token").and_then(Value::as_str) else {
        return Ok(());
    };
    let route = routes
        .lock()
        .map_err(|_| "MCP route owner lock poisoned")?
        .get(token)
        .and_then(Weak::upgrade);
    let Some(route) = route else { return Ok(()) };
    let token = token.to_owned();
    prefix.extend_from_slice(reader.buffer());
    let stream = reader.into_inner().into_std()?;
    stream.set_nonblocking(false)?;
    let connection = Connection::new(&stream)?;
    let worker_connection = Arc::clone(&connection);
    let owner = Arc::clone(&route.owner);
    let session = route.session.clone();
    route.owner.start_client(
        connection,
        std::panic::AssertUnwindSafe(move || {
            let reader = BufReader::new(Read::chain(Cursor::new(prefix), stream));
            serve_bridge_client(reader, &session, &token, worker_connection, owner)
        }),
    )
}

#[cfg(test)]
mod tests;
