#![cfg(test)]
use super::*;

#[test]
fn waiting_listener_closes_without_a_client_and_repeated_close_is_complete() {
    let bridge = AcpMcpBridge::start("mcp-idle-listener-close".into()).unwrap();
    let endpoint = bridge.endpoint.clone();
    bridge.close().unwrap();
    bridge.close().unwrap();
    assert!(TcpStream::connect(endpoint).is_err());
}

#[test]
fn unfinished_work_is_retained_and_the_next_close_receives_its_real_end() {
    let owner = Arc::new(BridgeThreads::new("mcp-unfinished-close".into()));
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    owner
        .start("mcpTestWork", false, move || {
            entered.send(()).unwrap();
            waiting.recv().unwrap();
            Ok(())
        })
        .unwrap();
    started.recv_timeout(Duration::from_secs(1)).unwrap();
    let first = sdable_core::error::ErrorScope::named("agentTransportFailed")
        .capture(owner.close_until(Instant::now()).unwrap_err());
    let again = sdable_core::error::ErrorScope::named("agentTransportFailed")
        .capture(owner.close_until(Instant::now()).unwrap_err());
    assert_eq!(first.error_id(), again.error_id());
    release.send(()).unwrap();
    owner.close().unwrap();
    owner.close().unwrap();
}

#[test]
fn listener_failure_keeps_original_identity_until_explicit_retry() {
    let owner = Arc::new(BridgeThreads::new("mcp-listener-failure".into()));
    let failure =
        sdable_core::error::ErrorScope::named("agentTransportFailed").message("listener failed");
    let id = failure.error_id().unwrap().to_owned();
    owner
        .start(
            "mcpListener",
            true,
            std::panic::AssertUnwindSafe(move || Err(failure.into())),
        )
        .unwrap();
    let error = owner.close().unwrap_err();
    let error = sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error);
    assert_eq!(error.error_id(), Some(id.as_str()));
    let repeated = owner.close().unwrap_err();
    let repeated = sdable_core::error::ErrorScope::named("agentTransportFailed").capture(repeated);
    assert_eq!(repeated.error_id(), Some(id.as_str()));
    owner.retry_close().unwrap();
}

#[test]
fn idle_close_and_new_requests_share_admission_and_do_not_cancel_busy_work() {
    let owner = Arc::new(BridgeThreads::new("mcp-idle-request-admission".into()));
    let use_guard = owner.admit_request().unwrap();
    assert!(!owner.try_close_idle(Instant::now()).unwrap());
    assert!(owner.is_running());
    assert_eq!(owner.request_activity().0, 1);
    drop(use_guard);
    assert!(owner.request_activity().1.is_some());
    assert!(owner.try_close_idle(Instant::now()).unwrap());
    assert!(owner.admit_request().is_err());
}

#[test]
fn concurrent_close_waits_for_the_same_worker_and_does_not_affect_another_bridge() {
    let first = AcpMcpBridge::start("mcp-close-first-session".into()).unwrap();
    let second = AcpMcpBridge::start("mcp-close-other-session".into()).unwrap();
    let owner = Arc::clone(&first.threads);
    let (release, waiting) = mpsc::channel();
    owner
        .start("mcpCloseProbe", false, move || {
            waiting.recv().unwrap();
            Ok(())
        })
        .unwrap();
    let closing = Arc::clone(&owner);
    let (finished, observed) = mpsc::channel();
    let close = thread::spawn(move || {
        let result = closing.close();
        finished.send(()).unwrap();
        result
    });
    assert!(observed.recv_timeout(Duration::from_millis(40)).is_err());
    release.send(()).unwrap();
    owner.close().unwrap();
    close.join().unwrap().unwrap();
    let mut client = TcpStream::connect(&second.endpoint).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    writeln!(
        client,
        "{}",
        json!({"token":second.token,"id":1,"method":"ping"})
    )
    .unwrap();
    let mut line = String::new();
    assert!(BufReader::new(client).read_line(&mut line).unwrap() > 0);
    second.close().unwrap();
}

#[test]
fn accepting_clients_while_stopping_leaves_no_listener_or_client_workers() {
    for round in 0..16 {
        let bridge = AcpMcpBridge::start(format!("mcp-listener-stop-race-{round}")).unwrap();
        let endpoint = bridge.endpoint.clone();
        let start = Arc::new(std::sync::Barrier::new(2));
        let connecting = Arc::clone(&start);
        let client = thread::spawn(move || {
            connecting.wait();
            TcpStream::connect(endpoint)
        });
        start.wait();
        bridge.close().unwrap();
        drop(client.join().unwrap());
        assert!(bridge.threads.handles_empty());
    }
}

#[test]
fn work_that_finishes_after_candidate_selection_invalidates_idle_close() {
    let owner = Arc::new(BridgeThreads::new("mcp-late-work-completion".into()));
    let usage = owner.admit_request().unwrap();
    let selected_at = Instant::now();
    drop(usage);
    assert!(!owner.try_close_idle(selected_at).unwrap());
    assert!(owner.is_running());
    assert!(owner.try_close_idle(Instant::now()).unwrap());
}

#[test]
fn retry_keeps_listener_failure_until_all_original_work_really_ends() {
    let owner = Arc::new(BridgeThreads::new("mcp-listener-pending-retry".into()));
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let executions = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed_executions = Arc::clone(&executions);
    owner
        .start("mcpRequest", false, move || {
            observed_executions.fetch_add(1, Ordering::SeqCst);
            entered.send(()).unwrap();
            waiting.recv_timeout(Duration::from_secs(3)).unwrap();
            Ok(())
        })
        .unwrap();
    started.recv_timeout(Duration::from_secs(1)).unwrap();
    let failure = sdable_core::error::ErrorScope::named("agentTransportFailed")
        .source(std::io::Error::from_raw_os_error(libc::EBADF));
    let id = failure.error_id().unwrap().to_owned();
    owner
        .start(
            "mcpListener",
            true,
            std::panic::AssertUnwindSafe(move || Err(failure.into())),
        )
        .unwrap();
    let first = sdable_core::error::ErrorScope::named("agentTransportFailed").capture(
        owner
            .close_until(Instant::now() + Duration::from_millis(200))
            .unwrap_err(),
    );
    let pending = sdable_core::error::ErrorScope::named("agentTransportFailed")
        .capture(owner.retry_close_until(Instant::now()).unwrap_err());
    release.send(()).unwrap();
    owner.retry_close().unwrap();
    owner.close().unwrap();
    assert_eq!(first.error_id(), Some(id.as_str()));
    assert_eq!(pending.error_id(), Some(id.as_str()));
    assert_eq!(pending.context["remainingWorkers"], json!(["mcpRequest"]));
    assert_eq!(executions.load(Ordering::SeqCst), 1);
}
