#![cfg(test)]
use super::*;

#[test]
fn installed_listener_failure_stays_with_its_connection_until_work_finishes_and_identity_restores()
{
    for restore in ["load", "resume"] {
        let fixture = Fixture::new(restore);
        let (_, server, _) = fixture
            .host
            .open_turn_session(
                &fixture.session,
                &fixture.request(Some("provider-original")),
                &mut |_, _| Ok(()),
            )
            .unwrap();
        let bridge = fixture.host.ensure_bridge(&fixture.session).unwrap();
        let (entered, started) = mpsc::channel();
        let (release, waiting) = mpsc::channel();
        let waiting = Arc::new(Mutex::new(waiting));
        let mut tools = fixture.tools.clone();
        tools[0].handler = agents::tool_handler(move |args| {
            entered.send(()).unwrap();
            waiting
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(20))
                .unwrap();
            Ok(args)
        });
        mcp_registry::publish(&fixture.session, Arc::new(tools));
        let endpoint = bridge.endpoint.clone();
        let token = bridge.token.clone();
        let client = thread::spawn(move || {
            let mut stream = std::net::TcpStream::connect(endpoint).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(20)))
                .unwrap();
            writeln!(stream, "{}", json!({"token":token,"id":"pending","invocationId":"pending-listener-work", "name":"recovery_probe","arguments":{}})).unwrap();
            let mut line = String::new();
            let _ = BufReader::new(stream).read_line(&mut line);
        });
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        bridge.fail_listener_for_test(std::io::Error::from_raw_os_error(libc::EBADF));
        let original = sdable_core::error::ErrorScope::named("agentTransportFailed")
            .capture(bridge.close().unwrap_err());
        assert_eq!(original.context["sessionId"], fixture.session);
        assert!(original.context.get("bridgeInstance").is_some());
        assert_eq!(original.context["operation"], "mcpListener");
        assert_eq!(original.context["remainingWorkers"], json!(["mcpRequest"]));

        let received = sdable_core::error::ErrorScope::named("agentTransportFailed")
            .capture(server.process.request_normal_close().unwrap_err());
        assert_eq!(received.error_id(), original.error_id());
        assert!(!server.process.is_settled());
        let refused = fixture
            .host
            .acquire_session_server(
                &fixture.session,
                "",
                agents::AgentPermissionMode::RequestApproval,
            )
            .err()
            .unwrap();
        let refused =
            sdable_core::error::ErrorScope::named("agentTransportFailed").capture(refused);
        assert_eq!(refused.error_id(), original.error_id());
        assert!(Arc::ptr_eq(
            &fixture.host.servers.lock().unwrap()[&fixture.session],
            &server
        ));
        assert!(Arc::ptr_eq(
            &fixture
                .host
                .cached_bridge_for_test(&fixture.session)
                .unwrap(),
            &bridge
        ));
        assert_eq!(
            fixture
                .requests()
                .iter()
                .filter(|r| r["method"] == "initialize")
                .count(),
            1
        );
        fixture.assert_no_prompt();

        release.send(()).unwrap();
        client.join().unwrap();
        server.process.request_normal_close().unwrap();
        assert!(server.process.is_settled());
        assert!(bridge.has_received_close());
        mcp_registry::publish(&fixture.session, Arc::new(fixture.tools.clone()));
        let restored = fixture.successful_turn(Some("provider-original"));
        assert!(!Arc::ptr_eq(&bridge, &restored));
        let requests = fixture.requests();
        assert!(
            requests
                .iter()
                .all(|request| request["method"] != "session/new")
        );
        assert_eq!(
            requests
                .iter()
                .filter(|request| request["method"] == format!("session/{restore}"))
                .count(),
            2
        );
        assert_eq!(
            fixture.host.sessions.lock().unwrap()[&fixture.session].provider_session_id,
            "provider-original"
        );
    }
}
