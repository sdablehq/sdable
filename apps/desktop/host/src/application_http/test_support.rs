#![cfg(any(test, feature = "native-acceptance-test-support"))]
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex},
    time::Duration,
};

pub(crate) struct Response {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
    body_delay: Duration,
    chunked: bool,
}
impl Response {
    pub(crate) fn body(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            location: None,
            body: body.into(),
            body_delay: Duration::ZERO,
            chunked: false,
        }
    }
    #[cfg(test)]
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            ..Self::body(Vec::new())
        }
    }
    pub(crate) fn redirect(url: impl Into<String>) -> Self {
        Self {
            status: 302,
            location: Some(url.into()),
            ..Self::body(Vec::new())
        }
    }
    pub(crate) fn delayed(mut self, delay: Duration) -> Self {
        self.body_delay = delay;
        self
    }
    pub(crate) fn chunked(mut self) -> Self {
        self.chunked = true;
        self
    }
}

trait Connection: Read + Write {}
impl<T: Read + Write> Connection for T {}

pub(crate) struct Server {
    address: SocketAddr,
    tls: bool,
    requests: Arc<Mutex<Vec<String>>>,
    stopped: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Server {
    pub(crate) fn new(
        tls: bool,
        respond: impl Fn(&str) -> Response + Send + Sync + 'static,
    ) -> Self {
        Self::serve(tls, false, move |path, _| respond(path))
    }

    pub(crate) fn serve(
        tls: bool,
        read_body: bool,
        respond: impl Fn(&str, &[u8]) -> Response + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (stopped, mut stop) = tokio::sync::oneshot::channel();
        let recorded = requests.clone();
        let respond = Arc::new(respond);
        let config = Arc::new(
            rustls::ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![include_bytes!("fixtures/certificate.der").to_vec().into()],
                rustls::pki_types::PrivatePkcs8KeyDer::from(
                    include_bytes!("fixtures/private-key.der").to_vec(),
                )
                .into(),
            )
            .unwrap(),
        );
        let thread = std::thread::spawn(move || {
            let mut handlers = Vec::new();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
                .unwrap();
            #[expect(
                clippy::disallowed_methods,
                reason = "Test-owned TCP listener drives native accept and cancellation on its dedicated thread"
            )]
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    let accepted = tokio::select! {
                        biased;
                        _ = &mut stop => break,
                        accepted = listener.accept() => accepted,
                    };
                    match accepted {
                        Ok((stream, _)) => {
                            let stream = stream.into_std().unwrap();
                            stream.set_nonblocking(false).unwrap();
                            stream
                                .set_read_timeout(Some(Duration::from_secs(2)))
                                .unwrap();
                            stream
                                .set_write_timeout(Some(Duration::from_secs(2)))
                                .unwrap();
                            let config = config.clone();
                            let recorded = recorded.clone();
                            let respond = respond.clone();
                            handlers.push(std::thread::spawn(move || {
                                let mut stream: Box<dyn Connection> = if tls {
                                    Box::new(rustls::StreamOwned::new(
                                        rustls::ServerConnection::new(config).unwrap(),
                                        stream,
                                    ))
                                } else {
                                    Box::new(stream)
                                };
                                let mut bytes = Vec::new();
                                let mut buffer = [0; 1024];
                                while bytes.len() < 8192
                                    && !bytes.windows(4).any(|part| part == b"\r\n\r\n")
                                {
                                    match stream.read(&mut buffer) {
                                        Ok(0) => return,
                                        Err(error) => {
                                            eprintln!("fixture TLS/HTTP read failed: {error}");
                                            return;
                                        }
                                        Ok(n) => bytes.extend_from_slice(&buffer[..n]),
                                    }
                                }
                                let request = String::from_utf8_lossy(&bytes)
                                    .split_whitespace()
                                    .nth(1)
                                    .unwrap_or("")
                                    .to_owned();
                                recorded.lock().unwrap().push(request.clone());
                                let Some(end) = bytes
                                    .windows(4)
                                    .position(|v| v == b"\r\n\r\n")
                                    .map(|n| n + 4)
                                else {
                                    return;
                                };
                                let length = String::from_utf8_lossy(&bytes[..end])
                                    .lines()
                                    .filter_map(|line| line.split_once(':'))
                                    .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
                                    .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                                    .unwrap_or(0);
                                let length = if read_body { length } else { 0 };
                                if length > 1024 * 1024 {
                                    return;
                                }
                                let received = bytes.len();
                                if received < end + length {
                                    bytes.resize(end + length, 0);
                                    if stream.read_exact(&mut bytes[received..]).is_err() {
                                        return;
                                    }
                                }
                                let response = respond(&request, &bytes[end..end + length]);
                                if write!(
                                    stream,
                                    "HTTP/1.1 {} Fixture\r\nConnection: close\r\n",
                                    response.status
                                )
                                .is_err()
                                {
                                    return;
                                }
                                if let Some(location) = response.location {
                                    if write!(stream, "Location: {location}\r\n").is_err() {
                                        return;
                                    }
                                }
                                if response.chunked {
                                    if stream
                                        .write_all(b"Transfer-Encoding: chunked\r\n\r\n")
                                        .is_err()
                                    {
                                        return;
                                    }
                                } else if write!(
                                    stream,
                                    "Content-Length: {}\r\n\r\n",
                                    response.body.len()
                                )
                                .is_err()
                                {
                                    return;
                                }
                                let _ = stream.flush();
                                std::thread::sleep(response.body_delay);
                                if response.chunked {
                                    let _ = write!(stream, "{:x}\r\n", response.body.len());
                                    let _ = stream.write_all(&response.body);
                                    let _ = stream.write_all(b"\r\n0\r\n\r\n");
                                } else {
                                    let _ = stream.write_all(&response.body);
                                }
                                let _ = stream.flush();
                            }));
                        }
                        Err(_) => break,
                    }
                }
            });
            for handler in handlers {
                handler.join().unwrap();
            }
        });
        Self {
            address,
            tls,
            requests,
            stopped: Some(stopped),
            thread: Some(thread),
        }
    }
    pub(crate) fn url(&self, path: &str) -> String {
        format!(
            "{}://{}:{}{path}",
            if self.tls { "https" } else { "http" },
            if self.tls {
                "delivery.invalid"
            } else {
                "127.0.0.1"
            },
            self.address.port()
        )
    }
    pub(crate) fn loopback_url(&self, path: &str) -> String {
        format!(
            "{}://{}{path}",
            if self.tls { "https" } else { "http" },
            self.address
        )
    }
    pub(crate) fn builder(&self) -> reqwest::ClientBuilder {
        reqwest::Client::builder()
            .no_proxy()
            .resolve("delivery.invalid", self.address)
            .add_root_certificate(
                reqwest::Certificate::from_pem(include_bytes!("fixtures/ca.pem")).unwrap(),
            )
    }
    pub(crate) fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(stopped) = self.stopped.take() {
            let _ = stopped.send(());
        }
        self.thread.take().unwrap().join().unwrap();
    }
}
