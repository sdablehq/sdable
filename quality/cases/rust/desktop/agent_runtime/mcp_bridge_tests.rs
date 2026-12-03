#![cfg(test)]
use super::*;

#[test]
fn dropping_session_bridge_closes_its_listener() {
    let bridge = AcpMcpBridge::start("closed-session-bridge".into()).unwrap();
    let endpoint = bridge.endpoint.clone();
    assert!(std::net::TcpStream::connect(&endpoint).is_ok());
    drop(bridge);
    assert!(std::net::TcpStream::connect(&endpoint).is_err());
}
#[test]
fn mcp_host_is_told_when_the_session_tool_surface_changes() {
    let session_id = "protocol-mcp-surface-change";
    let surface = |name: &str| {
        Arc::new(vec![agents::DynamicTool {
            effects: agents::ToolEffects::read_only(None),
            name: agents::ToolName::test(name),
            description: "Surface fixture".into(),
            input_schema: json!({ "type": "object", "properties": {} }),
            action_execution_id: None,
            handler: agents::tool_handler(|_| Ok(json!({ "ok": true }))),
        }])
    };
    mcp_registry::publish(session_id, surface("sdable_first"));
    let bridge = AcpMcpBridge::start(session_id.to_string()).expect("start MCP bridge");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(
        script.is_file(),
        "run node scripts/build-app-runtime.ts before the Session runtime tests"
    );
    let child = Arc::new(Mutex::new(
        Command::new("node")
            .arg(&script)
            .arg(&bridge.endpoint)
            .arg(&bridge.token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn stdio MCP host"),
    ));
    let (done, completion) = std::sync::mpsc::channel();
    let watchdog = {
        let child = Arc::clone(&child);
        std::thread::spawn(move || {
            if completion.recv_timeout(Duration::from_secs(30)).is_err() {
                if let Ok(mut child) = child.lock() {
                    let _ = child.kill();
                }
            }
        })
    };
    let mut stdin = child.lock().unwrap().stdin.take().expect("MCP stdin");
    let stdout = child.lock().unwrap().stdout.take().expect("MCP stdout");
    let mut lines = BufReader::new(stdout).lines();
    writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } } })).expect("initialize MCP");
    stdin.flush().expect("flush initialize");
    let initialized: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(
        initialized["result"]["capabilities"]["tools"]["listChanged"],
        true
    );
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .unwrap();
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 10, "method": "tools/list" })
    )
    .unwrap();
    stdin.flush().unwrap();
    let listed: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(listed["result"]["tools"][0]["name"], "sdable_first");

    mcp_registry::publish(session_id, surface("sdable_second"));
    let mut notified = false;
    for _ in 0..8 {
        let line = lines.next().expect("host stdout").expect("host line");
        let message: Value = serde_json::from_str(&line).unwrap();
        if message.get("method").and_then(Value::as_str) == Some("notifications/tools/list_changed")
        {
            notified = true;
            break;
        }
    }
    assert!(
        notified,
        "the Agent was not told to re-read the tool catalog"
    );
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/list" })
    )
    .unwrap();
    stdin.flush().unwrap();
    let relisted: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(relisted["result"]["tools"][0]["name"], "sdable_second");

    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":12,"method":"tools/call",
        "params":{"name":"sdable_first","arguments":{}}})
    )
    .unwrap();
    stdin.flush().unwrap();
    let stale: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(stale["error"]["code"], -32602);
    assert!(stale.get("result").is_none());

    {
        let mut child = child.lock().unwrap();
        agents::terminate_child(&mut child);
    }
    let _ = done.send(());
    watchdog.join().unwrap();
}

#[cfg(unix)]
#[test]
#[ignore = "requires a local loopback socket for the stdio MCP callback bridge"]
fn stdio_mcp_host_bridges_tools_to_the_existing_tool_gateway() {
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::ToolName::test("sdable_test"),
        description: "test".to_string(),
        input_schema: serde_json::json!({ "type": "object", "properties": { "value": { "type": "string" } }, "required": ["value"] }),
        action_execution_id: None,
        handler: agents::tool_handler(|arguments| {
            if arguments["value"] == "panic" {
                panic!("injected MCP tool panic");
            }
            Ok(serde_json::json!({ "echo": arguments["value"] }))
        }),
    }];
    let session_id = "protocol-mcp-bridge";
    mcp_registry::publish(session_id, Arc::new(tools));
    let bridge = AcpMcpBridge::start(session_id.to_string()).expect("start MCP bridge");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(
        script.is_file(),
        "run node scripts/build-app-runtime.ts before the Session runtime tests"
    );
    let mut child = Command::new("node")
        .arg(&script)
        .arg(&bridge.endpoint)
        .arg(&bridge.token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn stdio MCP host");
    let mut stdin = child.stdin.take().expect("MCP stdin");
    let stdout = child.stdout.take().expect("MCP stdout");
    let mut lines = BufReader::new(stdout).lines();
    writeln!(stdin, "{}", serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } } })).expect("initialize MCP");
    stdin.flush().expect("flush initialize");
    let initialized = serde_json::from_str::<Value>(
        &lines
            .next()
            .expect("initialize response")
            .expect("initialize line"),
    )
    .expect("initialize json");
    assert_eq!(initialized.get("id").and_then(Value::as_i64), Some(1));
    writeln!(
        stdin,
        "{}",
        serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .expect("initialized notification");
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":10,"method":"tools/list"})
    )
    .unwrap();
    stdin.flush().unwrap();
    let listed: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(
        listed["result"]["tools"][0]["annotations"]["readOnlyHint"],
        true
    );
    assert_eq!(
        listed["result"]["tools"][0]["annotations"]["destructiveHint"],
        false
    );
    assert_eq!(
        listed["result"]["tools"][0]["annotations"]["idempotentHint"],
        true
    );
    writeln!(stdin, "{}", serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "sdable_test", "arguments": { "value": "native-acp" } } })).expect("call MCP tool");
    stdin.flush().expect("flush MCP call");
    let result =
        serde_json::from_str::<Value>(&lines.next().expect("tool response").expect("tool line"))
            .expect("tool json");
    assert_eq!(
        result
            .pointer("/result/structuredContent/data/echo")
            .and_then(Value::as_str),
        Some("native-acp")
    );
    for (id, value) in [(3, "panic"), (4, "healthy-after-panic")] {
        writeln!(stdin, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "sdable_test", "arguments": { "value": value } } })).unwrap();
        stdin.flush().unwrap();
        let reply: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(reply["id"], id);
        if id == 3 {
            assert_eq!(reply["result"]["isError"], true);
            assert!(
                reply["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("outcome may be unknown")
            );
        } else {
            assert_eq!(reply["result"]["structuredContent"]["data"]["echo"], value);
        }
    }
    agents::terminate_child(&mut child);
}

#[test]
fn mcp_handler_panic_returns_failure_and_next_request_succeeds() {
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::unknown(),
        name: agents::ToolName::test("fault"),
        description: "test fault boundary".into(),
        input_schema: json!({ "type": "object" }),
        action_execution_id: None,
        handler: agents::tool_handler(|arguments| {
            if arguments["panic"].as_bool() == Some(true) {
                panic!("injected handler panic");
            }
            Ok(json!({ "healthy": true }))
        }),
    }];
    let session_id = "protocol-mcp-faults";
    mcp_registry::publish(session_id, Arc::new(tools));
    let bridge = AcpMcpBridge::start(session_id.to_string()).unwrap();
    let mut stream = std::net::TcpStream::connect(&bridge.endpoint).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    for (id, panic) in [("one", true), ("two", false)] {
        writeln!(stream, "{}", json!({ "id": id, "token": bridge.token, "name": "fault", "arguments": { "panic": panic } })).unwrap();
        stream.flush().unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id);
        if panic {
            assert_eq!(reply["result"]["data"]["code"], 30503);
            assert!(
                reply["result"]["data"]["technicalDetail"]
                    .as_str()
                    .unwrap()
                    .contains("outcome may be unknown")
            );
        } else {
            assert_eq!(reply["result"]["data"]["healthy"], true);
        }
    }
}

#[test]
fn authenticated_invocation_identity_reaches_handlers_without_argument_spoofing() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let handler_seen = Arc::clone(&seen);
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::ToolName::test("identity"),
        description: "observe authenticated invocation context".into(),
        input_schema: json!({ "type": "object" }),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            handler_seen
                .lock()
                .unwrap()
                .push(agents::current_tool_invocation());
            Ok(arguments)
        }),
    }];
    let owner = "authenticated-session";
    mcp_registry::publish(owner, Arc::new(tools));

    let bridge = AcpMcpBridge::start(owner.to_string()).unwrap();
    let mut stream = std::net::TcpStream::connect(&bridge.endpoint).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    writeln!(
        stream,
        "{}",
        json!({
            "id": "valid-transport",
            "token": bridge.token,
            "name": "identity",
            "invocationId": "turn-7_tool-2",
            "sessionId": "spoofed-top-level-session",
            "arguments": {
                "invocationId": "spoofed-argument-id",
                "sessionId": "spoofed-argument-session"
            }
        })
    )
    .unwrap();
    stream.flush().unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let result: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(result["id"], "valid-transport");
    assert_eq!(result["result"]["data"]["invocationId"], "spoofed-argument-id");
    let captured = seen.lock().unwrap();
    assert_eq!(captured.len(), 1);
    let invocation = captured[0].as_ref().expect("handler invocation context");
    assert_eq!(invocation.session_id, owner);
    assert_eq!(invocation.invocation_id, "turn-7_tool-2");
    drop(captured);

    writeln!(
        stream,
        "{}",
        json!({
            "id": "malformed-transport",
            "token": bridge.token,
            "name": "identity",
            "invocationId": "invalid id",
            "arguments": {}
        })
    )
    .unwrap();
    stream.flush().unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();
    let malformed: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(malformed["id"], "malformed-transport");
    assert_eq!(malformed["result"]["data"]["code"], 30501);
    assert_eq!(seen.lock().unwrap().len(), 1);
}
