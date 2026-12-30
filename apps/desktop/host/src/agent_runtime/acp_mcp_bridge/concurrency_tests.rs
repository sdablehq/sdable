#![cfg(test)]
use super::*;
use std::{net::Shutdown, sync::atomic::AtomicUsize};

fn tool(
    handler: impl Fn(Value) -> Result<Value, ErrorInput> + Send + Sync + 'static,
) -> agents::DynamicTool {
    agents::DynamicTool {
        name: agents::ToolName::test("probe"),
        description: "concurrent bridge probe".into(),
        input_schema: json!({"type":"object"}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(handler),
    }
}

fn connect(owner: &Arc<BridgeThreads>, session: &'static str) -> (TcpStream, BufReader<TcpStream>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let (server, _) = listener.accept().unwrap();
    let connection = Connection::new(&server).unwrap();
    let worker_connection = Arc::clone(&connection);
    let worker_owner = Arc::clone(owner);
    owner
        .start_client(
            connection,
            std::panic::AssertUnwindSafe(move || {
                serve_bridge_client(
                    BufReader::new(server),
                    session,
                    "token",
                    worker_connection,
                    worker_owner,
                )
            }),
        )
        .unwrap();
    let reader = BufReader::new(client.try_clone().unwrap());
    (client, reader)
}

fn send(client: &mut TcpStream, id: &str, args: Value) {
    writeln!(
        client,
        "{}",
        json!({"token":"token","id":id,"invocationId":id,"name":"probe","arguments":args})
    )
    .unwrap();
}

fn receive(reader: &mut BufReader<TcpStream>) -> Value {
    let mut line = String::new();
    assert!(reader.read_line(&mut line).unwrap() > 0);
    serde_json::from_str(&line).unwrap()
}

#[test]
fn delivery_receipt_failure_keeps_other_waits_and_the_healthy_connection() {
    let session = "mcp-observer-failure-isolation";
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let cancelled = Arc::new(AtomicBool::new(false));
    let observed_cancel = Arc::clone(&cancelled);
    let failure = sdable_core::error::ErrorScope::named("agentToolFailed")
        .message("receipt persistence failed");
    let error_id = failure.error_id().unwrap().to_owned();
    let (failed, reports) = mpsc::channel();
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool(move |args| {
            if args["wait"] == true {
                let observed_cancel = Arc::clone(&observed_cancel);
                let _wait = agents::current_tool_request().unwrap().on_cancel(move || {
                    observed_cancel.store(true, Ordering::SeqCst);
                });
                entered.send(()).unwrap();
                waiting
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap();
            }
            Ok(args)
        })]),
        Some(Arc::new(move |result| {
            if result["data"]["failReceipt"] == true {
                Err(failure.clone().into())
            } else {
                Ok(())
            }
        })),
        Some(Arc::new(move |error| {
            failed.send(error.error_id().unwrap().to_owned()).unwrap();
            error
        })),
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "waiting", json!({"wait":true}));
    started.recv_timeout(Duration::from_secs(3)).unwrap();
    send(&mut client, "receipt", json!({"failReceipt":true}));
    assert_eq!(receive(&mut reader)["id"], "receipt");
    assert_eq!(
        reports.recv_timeout(Duration::from_secs(3)).unwrap(),
        error_id
    );
    assert!(!cancelled.load(Ordering::SeqCst));
    send(&mut client, "healthy", json!({}));
    assert_eq!(receive(&mut reader)["id"], "healthy");
    release.send(()).unwrap();
    assert_eq!(receive(&mut reader)["id"], "waiting");
    client.shutdown(Shutdown::Both).unwrap();
    owner.close().unwrap();
    assert!(!cancelled.load(Ordering::SeqCst));
    mcp_registry::clear(session);
}

#[test]
fn long_call_does_not_block_queries_and_complete_frames_keep_original_delivery_owner() {
    let session = "mcp-concurrent-original-owner";
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let old_deliveries = Arc::new(Mutex::new(Vec::new()));
    let deliveries = Arc::clone(&old_deliveries);
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool(move |_| {
            entered.send(()).unwrap();
            waiting
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            Ok(
                json!({"owner":"old","invocation":agents::current_tool_invocation().unwrap().invocation_id,
            "payload":"x".repeat(128 * 1024)}),
            )
        })]),
        Some(Arc::new(move |result| {
            deliveries
                .lock()
                .unwrap()
                .push(result["data"]["invocation"].clone());
            Ok(())
        })),
        None,
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "slow", json!({}));
    started.recv_timeout(Duration::from_secs(3)).unwrap();
    let new_deliveries = Arc::new(Mutex::new(Vec::new()));
    let deliveries = Arc::clone(&new_deliveries);
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![tool(|_| {
            Ok(
                json!({"owner":"new","invocation":agents::current_tool_invocation().unwrap().invocation_id}),
            )
        })]),
        Some(Arc::new(move |result| {
            deliveries
                .lock()
                .unwrap()
                .push(result["data"]["invocation"].clone());
            Ok(())
        })),
        None,
    );
    send(&mut client, "fast", json!({}));
    assert_eq!(receive(&mut reader)["id"], "fast");
    writeln!(
        client,
        "{}",
        json!({"token":"token","id":"list","list":true})
    )
    .unwrap();
    let catalog = receive(&mut reader);
    assert_eq!(catalog["id"], "list");
    assert_eq!(catalog["result"][0]["name"], "probe");
    release.send(()).unwrap();
    owner.broadcast_tools_changed();
    let messages = [receive(&mut reader), receive(&mut reader)];
    let response = messages
        .iter()
        .find(|message| message["id"] == "slow")
        .unwrap();
    assert_eq!(response["result"]["data"]["owner"], "old");
    assert_eq!(response["result"]["data"]["invocation"], "slow");
    assert_eq!(
        response["result"]["data"]["payload"]
            .as_str()
            .unwrap()
            .len(),
        128 * 1024
    );
    assert!(
        messages
            .iter()
            .any(|message| message["event"] == "toolsChanged")
    );
    client.shutdown(Shutdown::Both).unwrap();
    owner.close().unwrap();
    assert_eq!(*old_deliveries.lock().unwrap(), vec![json!("slow")]);
    assert!(new_deliveries.lock().unwrap().contains(&json!("fast")));
    mcp_registry::clear(session);
}

#[test]
fn cancel_and_disconnect_release_only_owned_waits_and_reconnect_never_replays() {
    let session = "mcp-cancel-owned-wait";
    let (entered, started) = mpsc::channel();
    let (finished, observed) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    mcp_registry::publish(
        session,
        Arc::new(vec![tool(move |args| {
            count.fetch_add(1, Ordering::SeqCst);
            let id = agents::current_tool_invocation().unwrap().invocation_id;
            if args["wait"] == true {
                let request = agents::current_tool_request().unwrap();
                let (wake, waiting) = mpsc::channel();
                let _wait = request.on_cancel(move || {
                    let _ = wake.send(());
                });
                entered.send(id.clone()).unwrap();
                waiting.recv_timeout(Duration::from_secs(3)).unwrap();
                finished
                    .send(args["owner"].as_str().unwrap_or(&id).to_owned())
                    .unwrap();
                request.check()?;
            }
            Ok(json!({"done":true}))
        })]),
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "one", json!({"wait":true}));
    assert_eq!(started.recv_timeout(Duration::from_secs(3)).unwrap(), "one");
    send(&mut client, "two", json!({"wait":true,"owner":"original"}));
    assert_eq!(started.recv_timeout(Duration::from_secs(3)).unwrap(), "two");
    writeln!(client, "{}", json!({"token":"token","cancel":"one"})).unwrap();
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(3)).unwrap(),
        "one"
    );
    assert!(observed.try_recv().is_err());
    send(&mut client, "three", json!({}));
    assert_eq!(receive(&mut reader)["id"], "three");
    let (mut replacement, mut replies) = connect(&owner, session);
    send(
        &mut replacement,
        "two",
        json!({"wait":true,"owner":"replacement"}),
    );
    assert_eq!(started.recv_timeout(Duration::from_secs(3)).unwrap(), "two");
    client.shutdown(Shutdown::Both).unwrap();
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(3)).unwrap(),
        "original"
    );
    send(&mut replacement, "four", json!({}));
    assert_eq!(receive(&mut replies)["id"], "four");
    assert!(observed.try_recv().is_err());
    replacement.shutdown(Shutdown::Both).unwrap();
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(3)).unwrap(),
        "replacement"
    );
    owner.close().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    mcp_registry::clear(session);
}

#[test]
fn committed_write_survives_reply_loss_and_reconnect_reads_only_the_original_receipt() {
    let session = "mcp-lost-write-receipt";
    let directory = tempfile::tempdir().unwrap();
    let ledger = directory.path().join("writes");
    let path = ledger.clone();
    let approved = Arc::new(AtomicBool::new(false));
    let allow = Arc::clone(&approved);
    let (committed, recorded) = mpsc::channel();
    let (delivered, receipts) = mpsc::channel();
    let mut write = tool(move |_| {
        if !allow.load(Ordering::Acquire) {
            return Err(agents::tool_rejection("Write denied"));
        }
        let invocation = agents::current_tool_invocation().unwrap();
        assert_eq!(invocation.session_id, session);
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)?;
        writeln!(file, "{}", invocation.invocation_id)?;
        file.sync_all()?;
        let (closed, disconnected) = mpsc::channel();
        let _wait = agents::current_tool_request().unwrap().on_cancel(move || {
            closed.send(()).unwrap();
        });
        committed.send(()).unwrap();
        disconnected.recv_timeout(Duration::from_secs(3)).unwrap();
        Ok(json!({"committed":invocation.invocation_id}))
    });
    write.effects = agents::ToolEffects::unknown();
    let read_path = ledger.clone();
    let mut read = tool(move |args| {
        let saved = std::fs::read_to_string(&read_path)?;
        Ok(json!({"found":saved.lines().any(|id| args["original"] == id)}))
    });
    read.name = agents::ToolName::test("lookup");
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![write, read]),
        Some(Arc::new(move |result| {
            delivered.send(result.clone()).unwrap();
            Ok(())
        })),
        None,
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "denied", json!({}));
    assert_eq!(receive(&mut reader)["result"]["isError"], true);
    assert!(!ledger.exists());
    approved.store(true, Ordering::Release);
    writeln!(
        client,
        "{}",
        json!({"token":"token","id":"wire","invocationId":"business","name":"probe"})
    )
    .unwrap();
    recorded.recv_timeout(Duration::from_secs(3)).unwrap();
    client.shutdown(Shutdown::Both).unwrap();
    owner.close().unwrap();
    assert_eq!(receipts.try_recv().unwrap()["isError"], true);
    assert!(
        receipts.try_recv().is_err(),
        "lost response cannot confirm delivery"
    );

    let reopened = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&reopened, session);
    writeln!(client, "{}", json!({"token":"token","id":"wire","invocationId":"query","name":"lookup","arguments":{"original":"business"}})).unwrap();
    assert_eq!(receive(&mut reader)["result"]["data"]["found"], true);
    mcp_registry::begin_history_read(session);
    send(&mut client, "replay", json!({}));
    assert_eq!(
        receive(&mut reader)["result"]["data"]["scenario"],
        "agentToolUnknown"
    );
    mcp_registry::end_history_read(session);
    client.shutdown(Shutdown::Both).unwrap();
    reopened.close().unwrap();
    assert_eq!(std::fs::read_to_string(ledger).unwrap(), "business\n");
    mcp_registry::clear(session);
}

#[test]
fn handler_panic_returns_original_request_failure_then_same_tcp_connection_runs_healthy_call() {
    let session = "mcp-panic-followed-by-healthy-tcp";
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&calls);
    mcp_registry::publish(
        session,
        Arc::new(vec![tool(move |args| {
            observed.fetch_add(1, Ordering::SeqCst);
            if args["panic"] == true {
                panic!("actual TCP handler panic");
            }
            Ok(
                json!({"healthy":true,"invocationId":agents::current_tool_invocation().unwrap().invocation_id}),
            )
        })]),
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "panic-original", json!({"panic":true}));
    let failed = receive(&mut reader);
    assert_eq!(failed["id"], "panic-original");
    assert_eq!(failed["result"]["isError"], true);
    assert_eq!(failed["result"]["data"]["scenario"], "agentToolPanicked");
    assert!(failed["result"]["data"]["errorId"].is_string());
    assert_eq!(failed["result"]["data"]["context"]["sessionId"], session);
    assert_eq!(failed["result"]["data"]["context"]["toolName"], "probe");
    send(&mut client, "healthy-after-panic", json!({}));
    let healthy = receive(&mut reader);
    assert_eq!(healthy["id"], "healthy-after-panic");
    assert_eq!(healthy["result"]["isError"], false);
    assert_eq!(healthy["result"]["data"]["healthy"], true);
    assert_eq!(
        healthy["result"]["data"]["invocationId"],
        "healthy-after-panic"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2, "panic is not replayed");
    client.shutdown(Shutdown::Both).unwrap();
    owner.close().unwrap();
    mcp_registry::clear(session);
}

#[test]
fn idle_close_protects_a_real_request_until_its_handler_and_delivery_finish() {
    let session = "mcp-idle-real-request";
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let cancelled = Arc::new(AtomicBool::new(false));
    let observed_cancel = Arc::clone(&cancelled);
    mcp_registry::publish(
        session,
        Arc::new(vec![tool(move |_| {
            let observed_cancel = Arc::clone(&observed_cancel);
            let _wait = agents::current_tool_request().unwrap().on_cancel(move || {
                observed_cancel.store(true, Ordering::SeqCst);
            });
            entered.send(()).unwrap();
            waiting
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            Ok(json!({"completed": true}))
        })]),
    );
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let (mut client, mut reader) = connect(&owner, session);
    send(&mut client, "busy", json!({}));
    started.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(owner.request_activity().0, 1);
    assert!(!owner.try_close_idle(Instant::now()).unwrap());
    assert!(!cancelled.load(Ordering::SeqCst));
    release.send(()).unwrap();
    assert_eq!(receive(&mut reader)["id"], "busy");
    owner.close().unwrap();
    assert!(!cancelled.load(Ordering::SeqCst));
    assert_eq!(owner.request_activity().0, 0);
    assert!(owner.request_activity().1.is_some());
    mcp_registry::clear(session);
}

#[test]
fn listener_failure_stops_the_bridge_and_is_reported_on_close() {
    let bridge = AcpMcpBridge::start("listener-failure".to_owned()).unwrap();
    assert!(bridge.is_running());
    bridge.fail_listener_for_test(std::io::Error::other("listener failed"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while bridge.is_running() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!bridge.is_running());
    assert!(bridge.close().is_err());
}
