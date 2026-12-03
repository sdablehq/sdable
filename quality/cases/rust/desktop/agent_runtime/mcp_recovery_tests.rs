#![cfg(test)]
use super::*;
use std::process::{Child, ChildStdin};

struct McpPeer {
    child: Child,
    input: ChildStdin,
    messages: mpsc::Receiver<Value>,
    next_id: u64,
}

impl McpPeer {
    fn connect(bridge: &AcpMcpBridge) -> Self {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
        assert!(script.is_file(), "build the production MCP runtime first");
        let mut child = Command::new("node")
            .arg(script)
            .arg(&bridge.endpoint)
            .arg(&bridge.token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("stdio MCP process");
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let message =
                    serde_json::from_str(&line.expect("MCP stdout line")).expect("MCP JSON-RPC");
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        let mut peer = Self {
            child,
            input,
            messages,
            next_id: 0,
        };
        let initialized = peer.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name":"recovery-test","version":"1"}
            }),
        );
        assert_eq!(initialized["capabilities"]["tools"]["listChanged"], true);
        writeln!(
            peer.input,
            "{}",
            json!({
                "jsonrpc":"2.0", "method":"notifications/initialized"
            })
        )
        .unwrap();
        peer.input.flush().unwrap();
        peer
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        writeln!(
            self.input,
            "{}",
            json!({
                "jsonrpc":"2.0", "id":self.next_id, "method":method, "params":params
            })
        )
        .unwrap();
        self.input.flush().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let message = self
                .messages
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                .expect("bounded MCP response");
            if message.get("id").and_then(Value::as_u64) == Some(self.next_id) {
                assert!(message.get("error").is_none(), "MCP failure: {message}");
                return message["result"].clone();
            }
        }
    }

    fn wait_tools_changed(&self) -> Value {
        let message = self
            .messages
            .recv_timeout(Duration::from_secs(10))
            .expect("production registry must notify metadata changes without a client poll");
        assert_eq!(message["method"], "notifications/tools/list_changed");
        message
    }
}

impl Drop for McpPeer {
    fn drop(&mut self) {
        agents::terminate_child(&mut self.child);
    }
}

fn tool_surface(
    calls: &Arc<Mutex<Vec<Value>>>,
    description: &str,
) -> Arc<Vec<agents::DynamicTool>> {
    let calls = Arc::clone(calls);
    Arc::new(vec![agents::DynamicTool {
        name: agents::ToolName::test("sdable_recovery_probe"),
        description: description.into(),
        input_schema: json!({"type":"object","properties":{"value":{"type":"string"}}}),
        effects: agents::ToolEffects::unknown(),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            calls.lock().unwrap().push(arguments.clone());
            Ok(json!({"echo": arguments["value"]}))
        }),
    }])
}

#[test]
fn same_name_metadata_reaches_stdio_discovery_and_catalog_without_replaying_calls() {
    let session = "mcp-same-name-discovery";
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut tool =
        tool_surface(&calls, "Turn first; workspace first; source user:first")[0].clone();
    let publish = |tool: &agents::DynamicTool| {
        let mut surface = vec![tool.clone()];
        capabilities::attach_catalog(&mut surface).unwrap();
        mcp_registry::publish(session, Arc::new(surface));
    };
    publish(&tool);
    let bridge = AcpMcpBridge::start(session.into()).unwrap();
    let mut peer = McpPeer::connect(&bridge);
    let initial = peer.request("tools/list", json!({}));
    assert_eq!(initial["tools"][0]["description"], tool.description);
    let called = peer.request(
        "tools/call",
        json!({"name":tool.name.as_str(),"arguments":{"value":"exactly-once"}}),
    );
    assert_eq!(called["isError"], false);
    assert_eq!(calls.lock().unwrap().len(), 1);

    for field in ["description", "effects", "schema"] {
        match field {
            "description" => {
                tool.description = "Turn restored; workspace restored; source user:current".into();
            }
            "effects" => {
                tool.effects = agents::ToolEffects::new(false, Some(true), Some(false), Some(true));
            }
            "schema" => tool.input_schema["properties"]["value"]["maxLength"] = json!(120),
            _ => unreachable!(),
        }
        publish(&tool);
        let notification = peer.wait_tools_changed();
        let discovered = peer.request("tools/list", json!({}));
        let catalog = peer.request(
            "tools/call",
            json!({"name":"sdable_list_capabilities","arguments":{"names":[tool.name.as_str()]}}),
        );
        let advertised = &discovered["tools"][0];
        let capability = &catalog["structuredContent"]["data"]["capabilities"][0];
        assert_eq!(advertised["name"], tool.name.as_str());
        assert_eq!(advertised["description"], tool.description);
        assert_eq!(advertised["inputSchema"], tool.input_schema);
        assert_eq!(advertised["annotations"], tool.effects.annotations());
        assert_eq!(capability["id"], advertised["name"]);
        for key in ["description", "inputSchema", "annotations"] {
            assert_eq!(capability[key], advertised[key], "{field}: {key}");
        }
        assert_eq!(
            calls.lock().unwrap().len(),
            1,
            "refresh cannot replay effects"
        );
        println!(
            "{}",
            json!({
                "changedField":field,"notification":notification,
                "discoveredTool":advertised,"capability":capability,
                "businessInvocationCount":calls.lock().unwrap().len()
            })
        );
    }
    drop(peer);
    drop(bridge);
    mcp_registry::clear(session);
}
