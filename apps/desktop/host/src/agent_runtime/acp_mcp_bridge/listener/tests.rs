#![cfg(test)]
use super::*;
use std::{sync::atomic::AtomicUsize, task::Poll};

#[test]
fn idle_accept_is_polled_only_by_events_and_stop_before_wait_is_retained() {
    let polls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&polls);
    let (entered, waiting) = mpsc::channel();
    let (shutdown, mut stopped) = oneshot::channel();
    let runtime = tauri::async_runtime::handle();
    let listener = thread::spawn(move || {
        runtime.block_on(async {
            let accept = std::future::poll_fn(move |_| {
                observed.fetch_add(1, Ordering::SeqCst);
                entered.send(()).unwrap();
                Poll::<Accepted>::Pending
            });
            assert!(accept_or_shutdown(accept, &mut stopped).await.is_none());
        });
    });
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(waiting.recv_timeout(Duration::from_millis(60)).is_err());
    assert_eq!(polls.load(Ordering::SeqCst), 1);
    shutdown.send(()).unwrap();
    listener.join().unwrap();

    let (shutdown, mut stopped) = oneshot::channel();
    shutdown.send(()).unwrap();
    tauri::async_runtime::block_on(async {
        let accept = std::future::poll_fn(|_| -> Poll<Accepted> {
            panic!("a retained shutdown must win before polling accept")
        });
        assert!(accept_or_shutdown(accept, &mut stopped).await.is_none());
    });
}

#[test]
fn accept_failure_remains_the_original_io_error() {
    let (_shutdown, mut stopped) = oneshot::channel();
    tauri::async_runtime::block_on(async {
        let error = accept_or_shutdown(
            async { Err(std::io::Error::from_raw_os_error(libc::EBADF)) },
            &mut stopped,
        )
        .await
        .unwrap()
        .unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::EBADF));
    });
}
