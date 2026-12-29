#![cfg(test)]
use agent_transport::{
    RegistrationError, Routes,
    acp::{
        self, AcpAuthMethod, AcpNegotiatedCapabilities, AcpSessionRestoreMethod, ToolCallKey,
        VersionError,
    },
    bridge::{Cancellation, Connection, Operation, Reply, operation},
    json_lines,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{BufReader, ErrorKind, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    for stream in [&server, &peer] {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
    }
    (server, peer)
}

#[test]
fn handshake_stream_and_disconnect_preserve_raw_events_and_response_ownership() {
    let (mut client, mut peer) = pair();
    let hello = acp::initialize(1, json!({"name":"local"}), json!({}));
    writeln!(client, "{hello}").unwrap();
    let mut input = json_lines(BufReader::new(peer.try_clone().unwrap()));
    let received = input.next().unwrap().unwrap();
    assert_eq!(received["params"]["protocolVersion"], 1);
    let result = json!({"protocolVersion":1, "agentCapabilities":{
        "sessionCapabilities":{"resume":{},"close":false},"promptCapabilities":{"image":true}
    },"authMethods":[{"methodId":"shell","type":"terminal"}]});
    let update = json!({"method":"session/update","params":{"sessionId":"s","update":{"text":"live","extension":42}}});
    writeln!(peer, "{}", json!({"id":received["id"],"result":result})).unwrap();
    writeln!(peer, "unstructured output\n{update}").unwrap();
    let (events, stream) = mpsc::channel();
    let routes = Routes {
        pending: &Mutex::new(BTreeMap::new()),
        sessions: &Mutex::new(BTreeMap::from([("s".to_owned(), events)])),
        alive: &AtomicBool::new(true),
    };
    let initialized = routes.register(1).unwrap();
    let unanswered = routes.register(2).unwrap();
    assert_eq!(
        routes.register(1).unwrap_err(),
        RegistrationError::Duplicate
    );
    let mut output = json_lines(BufReader::new(client.try_clone().unwrap()));
    let response = output.next().unwrap().unwrap();
    routes
        .take_response(&response["id"].as_i64().unwrap())
        .unwrap()
        .send(response)
        .unwrap();
    assert!(routes.take_response(&1).is_none());
    let response = initialized.try_recv().unwrap();
    let result = &response["result"];
    acp::verify_version(result).unwrap();
    assert!(AcpAuthMethod::from_initialize(result)[0].requires_terminal());
    let caps = AcpNegotiatedCapabilities::from_initialize(result);
    assert_eq!(caps.restore, Some(AcpSessionRestoreMethod::Resume));
    assert!(caps.prompt_image && !caps.close_session);
    let event = output.next().unwrap().unwrap();
    routes
        .session(event["params"]["sessionId"].as_str().unwrap())
        .unwrap()
        .send(event)
        .unwrap();
    assert_eq!(stream.try_recv().unwrap(), update);
    for cancel in acp::cancel_prompt(2, "s") {
        writeln!(client, "{cancel}").unwrap();
    }
    assert_eq!(input.next().unwrap().unwrap()["params"]["requestId"], 2);
    assert_eq!(input.next().unwrap().unwrap()["params"]["sessionId"], "s");
    peer.shutdown(Shutdown::Write).unwrap();
    assert!(output.next().is_none());
    routes.disconnect(&json!({"error":"unknown"}), &json!({"event":"closed"}));
    assert_eq!(unanswered.try_recv().unwrap()["error"], "unknown");
    assert_eq!(stream.try_recv().unwrap()["event"], "closed");
    assert!(!routes.alive.load(Ordering::Acquire));
    assert!(routes.session("s").is_none());
    assert!(routes.take_response(&2).is_none());
    assert_eq!(routes.register(3).unwrap_err(), RegistrationError::Closed);
}

#[test]
fn missing_capabilities_and_wrong_versions_never_imply_support() {
    assert_eq!(acp::verify_version(&json!({})), Err(VersionError::Missing));
    assert_eq!(
        acp::verify_version(&json!({"protocolVersion":2})),
        Err(VersionError::Unsupported(2))
    );
    assert_eq!(
        AcpNegotiatedCapabilities::from_initialize(&json!({"loadSession":false})),
        AcpNegotiatedCapabilities::default()
    );
}

#[test]
fn permission_key_cannot_alias_another_session_or_a_missing_call() {
    let request = json!({"params":{"sessionId":"a","toolCall":{"toolCallId":"b\0c"}}});
    let key = ToolCallKey::from_permission(&request).unwrap();
    assert_ne!(key, ToolCallKey::new("a\0b", "c"));
    assert!(ToolCallKey::from_permission(&json!({"params":{"sessionId":"a"}})).is_none());
}

#[derive(Default, Clone)]
struct Signal(Arc<AtomicBool>);
impl Cancellation for Signal {
    fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn authenticated_calls_cancel_by_connection_and_exact_id_without_replaying() {
    let (server, mut peer) = pair();
    let connection = Connection::<Signal>::new(&server).unwrap();
    let mut calls = connection.requests(BufReader::new(server), "token");
    for frame in [
        json!({"token":"token","authenticate":true}),
        json!({"token":"other","id":"x","name":"ignored"}),
        json!({"token":"token","name":"no-id"}),
        json!({"token":"token","id":"1","name":"echo","arguments":{"data":5}}),
        json!({"token":"token","id":1,"name":"slow"}),
        json!({"token":"other","cancel":"1"}),
        json!({"token":"token","cancel":1}),
        json!({"token":"token","id":"list","list":true}),
    ] {
        writeln!(peer, "{frame}").unwrap();
    }
    let (id, request) = calls.next().unwrap().unwrap();
    let echo = connection.register(&id).unwrap();
    assert!(matches!(connection.register(&id),Err(error) if error.kind()==ErrorKind::InvalidData));
    let (other, _) = calls.next().unwrap().unwrap();
    let slow = connection.register(&other).unwrap();
    let (list_id, list) = calls.next().unwrap().unwrap();
    let pending = connection.register(&list_id).unwrap();
    assert!(matches!(operation(&list), Operation::List));
    assert!(slow.cancellation.0.load(Ordering::SeqCst));
    assert!(!echo.cancellation.0.load(Ordering::SeqCst));
    let Operation::Call {
        name: "echo",
        arguments: Some(args),
    } = operation(&request)
    else {
        panic!()
    };
    connection
        .send(&Reply::Result(args.clone()).frame(id.clone()))
        .unwrap();
    let response = json_lines(BufReader::new(peer)).next().unwrap().unwrap();
    assert_eq!(response, json!({"id":"1","result":{"data":5}}));
    let completed = echo.cancellation.clone();
    drop(echo);
    connection.close().unwrap();
    assert!(!completed.0.load(Ordering::SeqCst));
    assert!(pending.cancellation.0.load(Ordering::SeqCst));
    assert!(connection.register(&json!("late")).is_err());
    connection.close().unwrap();
}

#[test]
fn closing_an_idle_reader_preserves_slow_frames_and_releases_the_worker() {
    let (server, mut peer) = pair();
    let connection = Connection::<Signal>::new(&server).unwrap();
    let worker = Arc::clone(&connection);
    let (tx, rx) = mpsc::channel();
    #[expect(
        clippy::disallowed_methods,
        reason = "This test owns the idle reader, closes its socket and joins it after observing EOF"
    )]
    let task = std::thread::spawn(move || {
        let mut calls = worker.requests(BufReader::new(worker.reader()), "token");
        tx.send(false).unwrap();
        let (id, _) = calls.next().unwrap().unwrap();
        assert_eq!(id, "slow");
        tx.send(true).unwrap();
        assert!(calls.next().is_none());
        tx.send(true).unwrap();
    });
    assert!(!rx.recv_timeout(Duration::from_secs(2)).unwrap());
    peer.write_all(b"{\"id\":\"sl").unwrap();
    std::thread::sleep(Duration::from_millis(450));
    peer.write_all(b"ow\",\"token\":\"token\"}\n").unwrap();
    assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap());
    std::thread::sleep(Duration::from_millis(50));
    connection.close().unwrap();
    assert!(rx.recv_timeout(Duration::from_secs(1)).unwrap());
    task.join().unwrap();

    // Admission can succeed before close, but the worker may only start reading afterwards.
    let (server, _peer) = pair();
    let late = Connection::<Signal>::new(&server).unwrap();
    late.close().unwrap();
    let mut byte = [0];
    assert_eq!(
        std::io::Read::read(&mut late.reader(), &mut byte).unwrap(),
        0
    );
}
