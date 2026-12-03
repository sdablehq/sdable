#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test entry points explicitly drive awaited delivery operations"
)]
use super::*;
use crate::application_http::test_support::{Response, Server};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

#[test]
fn streaming_component_transfer_bounds_chunked_body_and_retries_after_redirect_refusal() {
    tauri::async_runtime::block_on(async {
        let target = Server::new(true, |_| Response::body(b"artifact".to_vec()));
        let allowed = target.url("/artifact");
        let forbidden = target.loopback_url("/forbidden");
        let mode = Arc::new(AtomicUsize::new(0));
        let response_mode = mode.clone();
        let origin = Server::new(true, move |path| {
            if path == "/oversized" {
                Response::body(vec![0; 32]).chunked()
            } else {
                Response::redirect(if response_mode.load(Ordering::Acquire) == 0 {
                    forbidden.clone()
                } else {
                    allowed.clone()
                })
            }
        });
        let network = DownloadConfiguration {
            connect_timeout_seconds: 1,
            request_timeout_seconds: 2,
        };
        let mut bytes = Vec::new();
        let error = http_download_with_builder(
            &origin.url("/start"),
            &mut bytes,
            8,
            &network,
            Environment::Production,
            origin.builder(),
        )
        .await
        .unwrap_err();
        assert!(error.as_error().to_string().contains("redirect"));
        assert!(bytes.is_empty());
        assert!(target.requests().is_empty());
        mode.store(1, Ordering::Release);
        http_download_with_builder(
            &origin.url("/retry"),
            &mut bytes,
            8,
            &network,
            Environment::Production,
            origin.builder(),
        )
        .await
        .unwrap();
        assert_eq!(bytes, b"artifact");
        let mut limited = Vec::new();
        let error = http_download_with_builder(
            &origin.url("/oversized"),
            &mut limited,
            8,
            &network,
            Environment::Production,
            origin.builder(),
        )
        .await
        .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("larger than declared")
        );
        assert!(limited.is_empty());
    });
}

#[test]
fn injected_component_total_timeout_includes_response_body_and_retry_recovers() {
    tauri::async_runtime::block_on(async {
        let mode = Arc::new(AtomicUsize::new(0));
        let response_mode = mode.clone();
        let origin = Server::new(true, move |_| {
            if response_mode.load(Ordering::Acquire) == 0 {
                Response::body(b"body".to_vec()).delayed(Duration::from_millis(1500))
            } else {
                Response::body(b"body".to_vec())
            }
        });
        let network = DownloadConfiguration {
            connect_timeout_seconds: 1,
            request_timeout_seconds: 1,
        };
        let mut bytes = Vec::new();
        let started = Instant::now();
        assert!(
            http_download_with_builder(
                &origin.url("/slow"),
                &mut bytes,
                4,
                &network,
                Environment::Production,
                origin.builder()
            )
            .await
            .is_err()
        );
        assert!(started.elapsed() >= Duration::from_millis(800));
        assert!(started.elapsed() < Duration::from_millis(1400));
        assert!(bytes.is_empty());
        mode.store(1, Ordering::Release);
        http_download_with_builder(
            &origin.url("/retry"),
            &mut bytes,
            4,
            &network,
            Environment::Production,
            origin.builder(),
        )
        .await
        .unwrap();
        assert_eq!(bytes, b"body");
    });
}

#[test]
fn component_initial_source_is_rejected_before_any_request() {
    tauri::async_runtime::block_on(async {
        let origin = Server::new(false, |_| Response::body(b"body".to_vec()));
        let network = DownloadConfiguration {
            connect_timeout_seconds: 1,
            request_timeout_seconds: 1,
        };
        for environment in [Environment::Test, Environment::Production] {
            assert!(
                fetch_bytes(&origin.url("/catalog"), 4, &network, environment)
                    .await
                    .is_err()
            );
        }
        assert!(origin.requests().is_empty());
    });
}

#[test]
fn injected_component_connect_timeout_bounds_the_tls_handshake() {
    tauri::async_runtime::block_on(async {
        let origin = Server::new(false, |_| Response::body(Vec::new()));
        let url = origin
            .url("/handshake")
            .replace("http://127.0.0.1", "https://delivery.invalid");
        let network = DownloadConfiguration {
            connect_timeout_seconds: 1,
            request_timeout_seconds: 3,
        };
        let started = Instant::now();
        let error = http_download_with_builder(
            &url,
            &mut Vec::new(),
            4,
            &network,
            Environment::Production,
            origin.builder(),
        )
        .await
        .unwrap_err();
        assert!(
            error
                .find_source::<reqwest::Error>()
                .is_some_and(|error| error.is_timeout() && error.is_connect())
        );
        assert!(started.elapsed() >= Duration::from_millis(800));
        assert!(started.elapsed() < Duration::from_millis(1400));
        assert!(origin.requests().is_empty());
    });
}

#[test]
fn component_http_streams_into_async_file_with_the_same_size_limit_as_memory() {
    tauri::async_runtime::block_on(async {
        let body = vec![73; 128 * 1024];
        let response = body.clone();
        let origin = Server::new(true, move |_| Response::body(response.clone()).chunked());
        let network = DownloadConfiguration {
            connect_timeout_seconds: 1,
            request_timeout_seconds: 3,
        };
        let root = tempfile::tempdir().unwrap();
        for limit in [body.len() as u64, 1] {
            let path = root.path().join(format!("{limit}.download"));
            let mut file = tokio::fs::File::create(&path).await.unwrap();
            let file_result = http_download_with_builder(
                &origin.url("/file"),
                &mut file,
                limit,
                &network,
                Environment::Production,
                origin.builder(),
            )
            .await;
            tokio::io::AsyncWriteExt::flush(&mut file).await.unwrap();
            let mut memory = Vec::new();
            let memory_result = http_download_with_builder(
                &origin.url("/memory"),
                &mut memory,
                limit,
                &network,
                Environment::Production,
                origin.builder(),
            )
            .await;
            assert_eq!(file_result.is_ok(), memory_result.is_ok());
            assert_eq!(fs::read(&path).unwrap(), memory);
            if limit == body.len() as u64 {
                assert_eq!(memory, body);
            } else {
                assert!(
                    file_result
                        .unwrap_err()
                        .as_error()
                        .to_string()
                        .contains("larger than declared")
                );
            }
        }
    });
}

pub(crate) fn task_owner() -> (
    DeliveryTasks,
    Arc<std::sync::Mutex<Vec<sdable_core::error::ScopedError>>>,
) {
    use crate::control_plane::{exit::ExitCoordinator, task_supervisor::TaskSupervisor};
    let reports = Arc::new(std::sync::Mutex::new(Vec::new()));
    let captured = reports.clone();
    let supervisor = Arc::new_cyclic(|weak: &std::sync::Weak<TaskSupervisor>| {
        let wake = weak.clone();
        TaskSupervisor::new(
            tauri::async_runtime::handle().inner().clone(),
            move || {
                if let Some(owner) = wake.upgrade() {
                    owner.poll();
                }
            },
            move |error| {
                captured.lock().unwrap().push(error);
            },
        )
    });
    (
        DeliveryTasks {
            supervisor,
            exit: Arc::new(ExitCoordinator::default()),
        },
        reports,
    )
}
