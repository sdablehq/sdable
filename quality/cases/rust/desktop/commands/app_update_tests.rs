#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the Host runtime"
)]
use super::super::{AppUpdate, UpdateStatus, discovery, download};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::Command,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use tauri::Manager;
use tauri_plugin_updater::UpdaterExt;

fn cli(root: &Path, args: &[&str]) {
    let output = Command::new(root.join("node_modules/.bin/tauri"))
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "temporary signing command failed");
}

#[derive(Clone, Copy)]
enum DownloadResponse {
    Signed,
    Tampered,
    Unavailable,
}

struct ServerState {
    version: Option<&'static str>,
    check_failed: bool,
    download: DownloadResponse,
    hold: Option<&'static str>,
    stopped: bool,
    requests: Vec<String>,
}

struct UpdateServer {
    url: String,
    state: Arc<(Mutex<ServerState>, Condvar)>,
    thread: Option<std::thread::JoinHandle<()>>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl UpdateServer {
    fn new(signature: String, bytes: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new((
            Mutex::new(ServerState {
                version: Some("99.0.0"),
                check_failed: false,
                download: DownloadResponse::Signed,
                hold: None,
                stopped: false,
                requests: Vec::new(),
            }),
            Condvar::new(),
        ));
        let shared = state.clone();
        let base = url.clone();
        let bytes = Arc::new(bytes);
        let (stop, mut stopped) = tokio::sync::oneshot::channel();
        let thread = std::thread::spawn(move || {
            let mut workers = Vec::new();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_io()
                .build()
                .unwrap();
            #[expect(clippy::disallowed_methods, reason = "Test-owned TCP listener drives native accept and cancellation on its dedicated thread")]
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                loop {
                    let accepted = tokio::select! {
                        biased;
                        _ = &mut stopped => break,
                        accepted = listener.accept() => accepted,
                    };
                    match accepted {
                    Ok((stream, _)) => {
                        let mut stream = stream.into_std().unwrap();
                        stream.set_nonblocking(false).unwrap();
                        let shared = shared.clone();
                        let bytes = bytes.clone();
                        let base = base.clone();
                        let signature = signature.clone();
                        workers.push(std::thread::spawn(move || {
                            stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                            let mut buffer = [0; 4096];
                            let size = stream.read(&mut buffer).unwrap();
                            let request = String::from_utf8_lossy(&buffer[..size]);
                            let path = request.split_whitespace().nth(1).unwrap().to_owned();
                            let mut state = shared.0.lock().unwrap();
                            state.requests.push(path.clone());
                            shared.1.notify_all();
                            while state.hold == Some(path.as_str()) && !state.stopped {
                                state = shared.1.wait(state).unwrap();
                            }
                            let (code, body) = if path == "/latest" {
                                if state.check_failed { (503, Vec::new()) }
                                else if let Some(version) = state.version {
                                    (200, serde_json::to_vec(&serde_json::json!({
                                        "version": version, "url": format!("{base}/app"), "signature": signature,
                                    })).unwrap())
                                } else { (204, Vec::new()) }
                            } else {
                                assert_eq!(path, "/app");
                                match state.download {
                                    DownloadResponse::Signed => (200, bytes.as_ref().clone()),
                                    DownloadResponse::Tampered => (200, b"tampered".to_vec()),
                                    DownloadResponse::Unavailable => (503, Vec::new()),
                                }
                            };
                            drop(state);
                            write!(stream, "HTTP/1.1 {code} Response\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                            stream.write_all(&body).unwrap();
                        }));
                    }
                    Err(error) => panic!("local update source: {error}"),
                }
            }
            });
            for worker in workers {
                worker.join().unwrap();
            }
        });
        Self {
            url,
            state,
            thread: Some(thread),
            stop: Some(stop),
        }
    }

    fn change(&self, change: impl FnOnce(&mut ServerState)) {
        change(&mut self.state.0.lock().unwrap());
        self.state.1.notify_all();
    }

    fn count(&self, path: &str) -> usize {
        self.state
            .0
            .lock()
            .unwrap()
            .requests
            .iter()
            .filter(|value| *value == path)
            .count()
    }

    fn wait_for(&self, path: &str, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut state = self.state.0.lock().unwrap();
        while state.requests.iter().filter(|value| *value == path).count() < count {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "request did not arrive: {path}");
            state = self.state.1.wait_timeout(state, remaining).unwrap().0;
        }
    }
}

impl Drop for UpdateServer {
    fn drop(&mut self) {
        self.change(|state| {
            state.stopped = true;
            state.hold = None;
        });
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        self.thread.take().unwrap().join().unwrap();
    }
}

#[test]
fn signed_update_download_and_isolated_install() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let key = temp.path().join("test.key");
    cli(
        root,
        &[
            "signer",
            "generate",
            "--ci",
            "-p",
            "",
            "-w",
            key.to_str().unwrap(),
        ],
    );
    let public_key = std::fs::read_to_string(key.with_extension("key.pub")).unwrap();
    let source = temp.path().join("source/Sdable.app/Contents/MacOS");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("Sdable"), "version-two").unwrap();
    let archive_path = temp.path().join("update.tar.gz");
    let encoder = flate2::write::GzEncoder::new(
        std::fs::File::create(&archive_path).unwrap(),
        flate2::Compression::default(),
    );
    let mut tar = tar::Builder::new(encoder);
    tar.append_dir_all("Sdable.app", source.parent().unwrap().parent().unwrap())
        .unwrap();
    tar.into_inner().unwrap().finish().unwrap();
    cli(
        root,
        &[
            "signer",
            "sign",
            "-p",
            "",
            "-f",
            key.to_str().unwrap(),
            archive_path.to_str().unwrap(),
        ],
    );
    let signature = std::fs::read_to_string(archive_path.with_extension("gz.sig")).unwrap();
    let bytes = std::fs::read(&archive_path).unwrap();
    let installed = temp
        .path()
        .join("installed/Sdable.app/Contents/MacOS/Sdable");
    std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
    std::fs::write(&installed, "version-one").unwrap();
    let server = UpdateServer::new(signature, bytes.clone());
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({
            "pubkey": public_key.trim(),
            "dangerousInsecureTransportProtocol": true,
        }),
    );
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppUpdate::new(
            crate::application_configuration::Environment::Test,
            crate::application_configuration::UpdaterConfiguration {
                enabled: true,
                endpoint: Some(format!("{}/latest", server.url)),
                public_key: Some(public_key.trim().into()),
                request_timeout_seconds: std::num::NonZeroU32::new(10).unwrap(),
            },
        ))
        .build(context)
        .unwrap();
    tauri::async_runtime::block_on(async {
        let handle = app.handle();
        let owner = app.state::<AppUpdate>();
        assert!(
            download(handle).await.is_err(),
            "download must require a checked candidate"
        );
        assert_eq!(server.count("/latest"), 0);
        assert_eq!(server.count("/app"), 0);

        server.change(|state| state.hold = Some("/latest"));
        let checking_handle = handle.clone();
        let first =
            tauri::async_runtime::spawn(async move { discovery::check(&checking_handle).await });
        server.wait_for("/latest", 1);
        let duplicate = discovery::check(handle).await.unwrap();
        assert_eq!(duplicate.check.phase, "checking");
        assert_eq!(
            server.count("/latest"),
            1,
            "repeated checks share the in-flight request"
        );
        server.change(|state| state.hold = None);
        let checked = first.await.unwrap().unwrap();
        assert_eq!(checked.check.phase, "available");
        assert_eq!(checked.check.version.as_deref(), Some("99.0.0"));
        assert_eq!(
            server.count("/app"),
            0,
            "discovery must not request the archive"
        );

        server.change(|state| state.hold = Some("/app"));
        let download_handle = handle.clone();
        let downloading =
            tauri::async_runtime::spawn(async move { download(&download_handle).await });
        server.wait_for("/app", 1);
        assert_eq!(owner.snapshot().unwrap().update.phase, "downloading");
        server.change(|state| state.version = Some("100.0.0"));
        let rechecked = discovery::check(handle).await.unwrap();
        assert_eq!(rechecked.check.version.as_deref(), Some("100.0.0"));
        assert_eq!(rechecked.update.version.as_deref(), Some("99.0.0"));
        assert_eq!(rechecked.update.phase, "downloading");
        server.change(|state| state.hold = None);
        downloading.await.unwrap().unwrap();
        let ready = owner.snapshot().unwrap();
        assert_eq!(ready.update.phase, "ready");
        assert_eq!(ready.update.downloaded, bytes.len() as u64);
        assert_eq!(
            owner.package.lock().unwrap().as_ref().unwrap().0.version,
            "99.0.0"
        );
        assert_eq!(owner.package.lock().unwrap().as_ref().unwrap().1, bytes);
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "version-one");

        server.change(|state| state.check_failed = true);
        let failure = discovery::check(handle).await.err().unwrap();
        let failed = owner.snapshot().unwrap();
        assert_eq!(failed.check.phase, "failed");
        assert_eq!(failed.update.phase, "ready");
        assert!(owner.discovery.candidate().is_err());
        let response = crate::response::transport_error(
            sdable_core::error::ErrorScope::named("check_app_update"),
            failure,
        );
        let projected = failed.check.error.unwrap();
        let response =
            serde_json::to_value(crate::response::CommandError::Failure(response)).unwrap();
        assert_eq!(response["code"], 90116);
        assert_eq!(
            response["data"],
            projected.completed().data,
            "command and polled state preserve one error identity"
        );
        assert_eq!(owner.package.lock().unwrap().as_ref().unwrap().1, bytes);
        let requests = server.count("/latest");
        assert!(download(handle).await.is_err());
        assert_eq!(
            server.count("/latest"),
            requests,
            "download cannot turn into an implicit check"
        );
        assert_eq!(server.count("/app"), 1);

        server.change(|state| {
            state.check_failed = false;
            state.version = None;
        });
        let current = discovery::check(handle).await.unwrap();
        assert_eq!(current.check.phase, "current");
        assert!(current.check.error.is_none());
        assert!(current.check.version.is_none());
        assert_eq!(current.update.phase, "ready");
        assert_eq!(owner.package.lock().unwrap().as_ref().unwrap().1, bytes);

        server.change(|state| state.version = Some("99.0.0"));
        let install_error = crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::EnUs,
            sdable_core::error::ErrorScope::named("install_app_update")
                .message("uncertain installation"),
        );
        *owner.status.lock().unwrap() = UpdateStatus {
            phase: "installationUncertain".into(),
            error: Some(install_error.clone()),
            ..ready.update
        };
        let uncertain = discovery::check(handle).await.unwrap();
        assert_eq!(uncertain.update.phase, "installationUncertain");
        assert_eq!(
            uncertain.update.error.unwrap().completed().data,
            install_error.completed().data
        );
        assert!(download(handle).await.is_err());
        assert_eq!(
            server.count("/app"),
            1,
            "successful discovery does not unlock uncertain installation"
        );
        owner.status.lock().unwrap().phase = "ready".into();

        let requests = server.count("/latest");
        server.change(|state| state.download = DownloadResponse::Tampered);
        assert!(
            download(handle).await.is_err(),
            "tampered bytes must fail signature verification"
        );
        assert!(owner.package.lock().unwrap().is_none());
        server.change(|state| state.download = DownloadResponse::Unavailable);
        assert!(download(handle).await.is_err(), "HTTP failure is retryable");
        server.change(|state| state.download = DownloadResponse::Signed);
        download(handle).await.unwrap();
        assert_eq!(
            server.count("/latest"),
            requests,
            "explicit download retries reuse the checked candidate"
        );
        let downloaded = owner.package.lock().unwrap().as_ref().unwrap().1.clone();
        assert_eq!(downloaded, bytes);
        assert_eq!(owner.snapshot().unwrap().update.phase, "ready");

        let update = owner
            .updater_builder(app.updater_builder().executable_path(&installed))
            .unwrap()
            .build()
            .unwrap()
            .check()
            .await
            .unwrap()
            .unwrap();
        update.install(&downloaded).unwrap();
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "version-two");
        assert!(update.install(b"invalid archive").is_err());
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "version-two");
    });
}

#[test]
fn disabled_update_configuration_rejects_check_and_download_without_requests() {
    let server = UpdateServer::new(String::new(), Vec::new());
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({
            "pubkey": include_str!("../../../../../apps/desktop/host/src/commands/application/lifecycle/app_update/fixtures/update.pub").trim(),
            "endpoints": [format!("{}/latest", server.url)],
            "dangerousInsecureTransportProtocol": true,
        }),
    );
    let configuration =
        crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
    let mut updater = configuration.updater;
    updater.enabled = false;
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppUpdate::new(configuration.environment, updater))
        .build(context)
        .unwrap();
    tauri::async_runtime::block_on(async {
        for _ in 0..2 {
            assert!(discovery::check(app.handle()).await.is_err());
            assert!(download(app.handle()).await.is_err());
            let owner = app.state::<AppUpdate>();
            let status = owner.snapshot().unwrap();
            assert_eq!(status.update.phase, "disabled");
            assert!(status.update.disabled_reason.is_some());
            assert!(status.check.phase.is_empty());
            assert!(status.check.error.is_none());
            assert!(owner.package.lock().unwrap().is_none());
        }
    });
    assert_eq!(server.count("/latest"), 0);
    assert_eq!(server.count("/app"), 0);
}
