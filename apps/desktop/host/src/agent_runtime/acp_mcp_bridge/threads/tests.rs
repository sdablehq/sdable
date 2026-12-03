#![cfg(test)]
use super::*;
use std::net::Shutdown;

#[test]
fn concurrent_client_admission_and_close_never_leave_a_reader_behind() {
    for round in 0..24 {
        let owner = Arc::new(BridgeThreads::new(format!("mcp-close-race-{round}")));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let connection = Connection::new(&server).unwrap();
        let start = Arc::new(std::sync::Barrier::new(2));
        let starting = Arc::clone(&start);
        let accepting = Arc::clone(&owner);
        let (result, observed) = mpsc::channel();
        let admission = thread::spawn(move || {
            starting.wait();
            accepting.start_client(connection, move || {
                let mut line = String::new();
                let read = BufReader::new(server).read_line(&mut line);
                result.send(read).unwrap();
                Ok(())
            })
        });
        start.wait();
        owner.close().unwrap();
        if admission.join().unwrap().is_ok() {
            assert_eq!(
                observed
                    .recv_timeout(Duration::from_secs(1))
                    .unwrap()
                    .unwrap(),
                0
            );
        }
        assert!(owner.handles.lock().unwrap().is_empty());
    }
}

#[test]
fn disconnected_client_finishes_once_and_retains_the_tool_failure_identity() {
    let session = "mcp-disconnected-tool-result";
    let primary = ErrorScope::named("agentToolFailed").message("tool completed with a failure");
    let original_id = primary.error_id().unwrap().to_owned();
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let (settled, observed) = mpsc::channel();
    mcp_registry::publish_with_delivery(
        session,
        Arc::new(vec![agents::DynamicTool {
            name: agents::ToolName::test("probe"),
            description: "disconnect probe".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(None),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                entered.send(()).unwrap();
                waiting.lock().unwrap().recv().unwrap();
                Err::<Value, _>(primary.clone().into())
            }),
        }]),
        None,
        Some(Arc::new(move |failure| {
            let diagnostic = failure.minimal_diagnostic_data();
            if diagnostic["handlingErrors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty())
            {
                settled.send(diagnostic).unwrap();
            }
            failure
        })),
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    let connection = Connection::new(&server).unwrap();
    let owner = Arc::new(BridgeThreads::new(session.into()));
    let worker_connection = Arc::clone(&connection);
    let worker_owner = Arc::clone(&owner);
    owner
        .start_client(
            Arc::clone(&connection),
            std::panic::AssertUnwindSafe(move || {
                serve_bridge_client(
                    BufReader::new(server),
                    session,
                    "probe-token",
                    worker_connection,
                    worker_owner,
                )
            }),
        )
        .unwrap();
    writeln!(
        client,
        "{}",
        json!({"id":1,"token":"probe-token","name":"probe"})
    )
    .unwrap();
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    client.shutdown(Shutdown::Both).unwrap();
    connection.close().unwrap();
    release.send(()).unwrap();
    let failure = observed.recv_timeout(Duration::from_secs(2)).unwrap();
    owner.close().unwrap();
    mcp_registry::clear(session);
    assert_eq!(failure["errorId"], original_id);
    assert!(
        failure["handlingErrors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|error| error["data"]["scenario"] == "agentTransportFailed")
    );
}
