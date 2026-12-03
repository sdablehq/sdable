#![cfg(test)]
use super::*;
use crate::application_configuration::{Environment, UpdaterConfiguration};
use crate::application_http::test_support::{Response, Server};
use std::{
    num::NonZeroU32,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tauri_plugin_updater::UpdaterExt;

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test root awaits the real updater SDK outside any async task"
)]
fn sdk_hook_guards_check_and_signed_download_redirects_and_preserves_retry_and_timeout() {
    let forbidden = Server::new(false, |_| Response::body(b"unexpected".to_vec()));
    let forbidden_url = forbidden
        .url("/forbidden")
        .replace("127.0.0.1", "outside.invalid");
    let mode = Arc::new(AtomicUsize::new(0));
    let response_mode = mode.clone();
    let metadata = Arc::new(Mutex::new(String::new()));
    let response_metadata = metadata.clone();
    let origin = Server::new(false, move |path| match path {
        "/latest" if response_mode.load(Ordering::Acquire) == 0 => {
            Response::redirect(forbidden_url.clone())
        }
        "/latest" => Response::redirect("/metadata"),
        "/metadata" => Response::body(response_metadata.lock().unwrap().as_bytes().to_vec()),
        "/package" if response_mode.load(Ordering::Acquire) == 2 => {
            Response::redirect(forbidden_url.clone())
        }
        "/package" => Response::redirect("/bytes"),
        "/bytes" if response_mode.load(Ordering::Acquire) == 3 => {
            Response::body(include_bytes!("fixtures/update.bin").to_vec())
                .delayed(Duration::from_millis(1500))
        }
        "/bytes" => Response::body(include_bytes!("fixtures/update.bin").to_vec()),
        _ => panic!("unexpected fixture path"),
    });
    *metadata.lock().unwrap() = serde_json::json!({"version":"99.0.0","url":origin.url("/package"),"signature":include_str!("fixtures/update.bin.sig").trim()}).to_string();
    let public_key = include_str!("fixtures/update.pub").trim();
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({"pubkey":public_key,"dangerousInsecureTransportProtocol":true}),
    );
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();
    let owner = AppUpdate::new(
        Environment::Test,
        UpdaterConfiguration {
            enabled: true,
            endpoint: Some(origin.url("/latest")),
            public_key: Some(public_key.into()),
            request_timeout_seconds: NonZeroU32::new(1).unwrap(),
        },
    );
    let temp = tempfile::tempdir().unwrap();
    let installed = temp.path().join("SDable.app/Contents/MacOS/SDable");
    std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
    std::fs::write(&installed, b"previous installation").unwrap();
    tauri::async_runtime::block_on(async {
        let updater = owner
            .updater_builder(app.updater_builder().executable_path(&installed))
            .unwrap()
            .build()
            .unwrap();
        assert!(updater.check().await.is_err());
        assert!(forbidden.requests().is_empty());
        mode.store(1, Ordering::Release);
        let update = updater.check().await.unwrap().unwrap();
        mode.store(2, Ordering::Release);
        let error = update.download(|_, _| {}, || {}).await.unwrap_err();
        assert!(forbidden.requests().is_empty());
        let scope = ErrorScope::named("download_app_update");
        let source = scope.capture(ErrorInput::source(error));
        let identity = source.error_id().unwrap().to_owned();
        let mut status = UpdateStatus::default();
        let returned = record_failure(&mut status.error, scope, source.into());
        assert_eq!(status.error.unwrap().completed().data["errorId"], identity);
        assert_eq!(scope.capture(returned).error_id(), Some(identity.as_str()));
        assert_eq!(std::fs::read(&installed).unwrap(), b"previous installation");
        mode.store(1, Ordering::Release);
        assert_eq!(
            update.download(|_, _| {}, || {}).await.unwrap(),
            include_bytes!("fixtures/update.bin")
        );
        mode.store(3, Ordering::Release);
        let started = Instant::now();
        let error = update.download(|_, _| {}, || {}).await.unwrap_err();
        assert!(matches!(error, tauri_plugin_updater::Error::Reqwest(error) if error.is_timeout()));
        assert!(started.elapsed() < Duration::from_millis(1400));
        mode.store(1, Ordering::Release);
        assert_eq!(
            update.download(|_, _| {}, || {}).await.unwrap(),
            include_bytes!("fixtures/update.bin")
        );
        assert_eq!(std::fs::read(&installed).unwrap(), b"previous installation");
    });
}
