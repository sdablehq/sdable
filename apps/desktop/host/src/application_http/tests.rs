#![cfg(test)]
use super::test_support::{Response, Server};
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test roots await the HTTP owner outside any async task"
)]
fn production_redirects_keep_tls_validation_and_never_request_loopback_targets() {
    let target = Server::new(true, |_| Response::body(b"verified".to_vec()));
    let allowed = target.url("/allowed");
    let forbidden = target.loopback_url("/forbidden");
    let mode = Arc::new(AtomicUsize::new(0));
    let response_mode = mode.clone();
    let origin = Server::new(true, move |_| {
        Response::redirect(if response_mode.load(Ordering::Acquire) == 0 {
            allowed.clone()
        } else {
            forbidden.clone()
        })
    });
    tauri::async_runtime::block_on(async {
        let trusted = configure_client(Environment::Production, origin.builder())
            .build()
            .unwrap();
        assert_eq!(
            trusted
                .get(origin.url("/start"))
                .send()
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap()
                .as_ref(),
            b"verified"
        );
        mode.store(1, Ordering::Release);
        let error = trusted.get(origin.url("/start")).send().await.unwrap_err();
        assert!(error.is_redirect());
        assert_eq!(target.requests(), vec!["/allowed"]);
        let untrusted = configure_client(
            Environment::Production,
            reqwest::Client::builder()
                .no_proxy()
                .resolve("delivery.invalid", "127.0.0.1:80".parse().unwrap()),
        )
        .build()
        .unwrap();
        assert!(
            untrusted
                .get(origin.url("/untrusted"))
                .send()
                .await
                .is_err()
        );
        assert_eq!(origin.requests(), vec!["/start", "/start"]);
        mode.store(0, Ordering::Release);
        assert!(
            trusted
                .get(origin.url("/retry"))
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
    });
    assert_eq!(target.requests(), vec!["/allowed", "/allowed"]);
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test roots await the HTTP owner outside any async task"
)]
fn redirect_loop_keeps_reqwest_limit_and_allows_explicit_retry() {
    let mode = Arc::new(AtomicUsize::new(0));
    let response_mode = mode.clone();
    let origin = Server::new(false, move |_| {
        if response_mode.load(Ordering::Acquire) == 0 {
            Response::redirect("/loop")
        } else {
            Response::body(b"recovered".to_vec())
        }
    });
    tauri::async_runtime::block_on(async {
        let client = configure_client(Environment::Test, origin.builder())
            .build()
            .unwrap();
        let error = client.get(origin.url("/loop")).send().await.unwrap_err();
        assert!(error.is_redirect());
        assert_eq!(
            origin.requests().len(),
            11,
            "default reqwest redirect limit remains authoritative"
        );
        mode.store(1, Ordering::Release);
        assert_eq!(
            client
                .get(origin.url("/loop"))
                .send()
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap()
                .as_ref(),
            b"recovered"
        );
    });
}
