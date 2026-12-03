#![cfg(test)]
use super::*;

#[test]
fn bound_context_round_trips_through_stdio_mcp() {
    let facts: sdable_core::session_context::SessionContextEnvelope = serde_json::from_value(json!({
        "schemaVersion": sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION, "lifecycle": [], "currentStage": null, "currentTask": "Read the material", "sessionSpace": "specs",
        "projectId": "project:synthetic", "workspace": "/synthetic",
        "change": null, "attempt": null, "semanticDocuments": [{"kind": "spec", "key": "synthetic", "path": "synthetic", "content": "精确原文🙂"}],
        "evidence": [], "evidenceBindings": [], "candidates": []
    })).unwrap();
    let assembly = sdable_core::agent_context::AgentContextAssembly::new(&facts).unwrap();
    let tools = vec![crate::commands::agent_context::context_tool(
        move |reference, version, offset| {
            assembly
                .read(reference, version, offset)
                .map_err(sdable_core::error::ErrorInput::message)
        },
    )];
    let expected_description = tools[0].description.clone();
    let expected_schema = tools[0].input_schema.clone();
    let session_id = "context-mcp-round-trip";
    mcp_registry::publish(session_id, Arc::new(tools));
    let bridge = AcpMcpBridge::start(session_id.to_string()).expect("local MCP callback socket");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut child = Command::new("node")
        .arg(script)
        .arg(&bridge.endpoint)
        .arg(&bridge.token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut request = |id: u64, method: &str, params: Value| {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0", "id":id,"method":method,"params":params})
        )
        .unwrap();
        input.flush().unwrap();
        serde_json::from_str::<Value>(&output.next().unwrap().unwrap()).unwrap()
    };
    let initialized = request(
        1,
        "initialize",
        json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"synthetic-test","version":"1"}}),
    );
    assert_eq!(initialized["id"], 1);
    let listed = request(8, "tools/list", json!({}));
    assert_eq!(listed["id"], 8);
    assert!(listed.get("error").is_none(), "{listed}");
    let listed_tools = listed["result"]["tools"].as_array().expect("MCP tool list");
    assert_eq!(listed_tools.len(), 1, "{listed}");
    let context_tool = &listed_tools[0];
    assert_eq!(context_tool["name"], "sdable_read_context");
    assert_eq!(context_tool["description"], expected_description);
    assert_eq!(context_tool["inputSchema"], expected_schema);
    assert_eq!(
        context_tool["annotations"],
        json!({
            "readOnlyHint":true,"destructiveHint":false,
            "idempotentHint":true,"openWorldHint":false
        })
    );
    println!(
        "生产 sdable_read_context 的 MCP tools/list 返回（合成材料，未启动 Provider）：{}",
        serde_json::to_string_pretty(&listed).unwrap()
    );
    let index = request(
        2,
        "tools/call",
        json!({"name":"sdable_read_context","arguments":{"ref":"index"}}),
    );
    let entry = index
        .pointer("/result/structuredContent/data/items/0")
        .expect("material index");
    let reference = entry["ref"].clone();
    let version = entry["version"].clone();
    let content = request(
        3,
        "tools/call",
        json!({"name":"sdable_read_context","arguments":{"ref":reference,"version":version}}),
    );
    assert_eq!(
        content.pointer("/result/structuredContent/data/content"),
        Some(&json!("精确原文🙂"))
    );
    println!("同一绑定材料的实际回读：{}", content["result"]["structuredContent"]);
    for (id, arguments) in [
        (4, json!({"ref":reference,"version":"stale"})),
        (5, json!({"ref":"/arbitrary/private/file"})),
        (6, json!({"ref":"index","projectId":"another-project"})),
        (7, json!({"ref":"index","offset":-1})),
    ] {
        let rejected = request(
            id,
            "tools/call",
            json!({"name":"sdable_read_context","arguments":arguments}),
        );
        assert_eq!(
            rejected.pointer("/result/isError"),
            Some(&json!(true)),
            "{rejected}"
        );
        println!("限定作用域的拒绝结果：{}", rejected["result"]);
    }
    agents::terminate_child(&mut child);
}

#[test]
fn service_schema_catalog_round_trips_through_production_mcp_transport() {
    macro_rules! service_entry {
        () => {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../previews/web/src/service-entry.ts"
            )
        };
    }
    let _ = include_bytes!(service_entry!());
    let entry = Path::new(service_entry!());
    let reference = sdable_core::runtime::ServiceBundleReference {
        id: "web".into(),
        version: "1.0.0".into(),
        digest: "synthetic".into(),
    };
    let tool = agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::SdableTool::ListProjectServices.into(),
        description: ("Read the installed Bundle data schema and templates").to_string(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":[],"properties":{}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| {
            let bundle = crate::commands::assistant_settings_tools::service_catalog_bundle(
                crate::preview_bundle::PreviewBundleId::Web,
                Ok(reference.clone()),
                |_, action| {
                    let mut child = Command::new("node")
                        .arg(&entry)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                        .map_err(sdable_core::error::ErrorInput::from)?;
                    let request = json!({"protocolVersion":1,"bundleId":"web","action":action});
                    child
                        .stdin
                        .take()
                        .unwrap()
                        .write_all(request.to_string().as_bytes())
                        .map_err(sdable_core::error::ErrorInput::from)?;
                    let output = child
                        .wait_with_output()
                        .map_err(sdable_core::error::ErrorInput::from)?;
                    let envelope: Value =
                        serde_json::from_slice(&output.stdout).map_err(|error| {
                            sdable_core::error::ErrorInput::from(error).context(format!(
                                "Service Bundle output was not JSON: stdout={}, stderr={}",
                                String::from_utf8_lossy(&output.stdout),
                                String::from_utf8_lossy(&output.stderr)
                            ))
                        })?;
                    if !output.status.success()
                        || envelope["protocolVersion"] != 1
                        || envelope.get("error").is_some()
                    {
                        return Err(sdable_core::error::ErrorInput::message(format!(
                            "Service Bundle schema fixture failed: status={}, response={envelope}, stderr={}",
                            output.status,
                            String::from_utf8_lossy(&output.stderr)
                        ))
                        .into());
                    }
                    envelope.get("result").cloned().ok_or_else(|| {
                        sdable_core::error::ErrorInput::message(format!(
                            "Service Bundle schema fixture omitted result: {envelope}"
                        ))
                    })
                },
            );
            Ok(json!({"services":[],"bundles":[bundle]}))
        }),
    };
    let session_id = "service-schema-catalog-mcp";
    mcp_registry::publish(session_id, Arc::new(vec![tool]));
    let bridge = AcpMcpBridge::start(session_id.to_string()).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut child = Command::new("node")
        .arg(script)
        .arg(&bridge.endpoint)
        .arg(&bridge.token)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    for (id, method, params) in [
        (
            1,
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"service-schema-test","version":"1"}}),
        ),
        (
            2,
            "tools/call",
            json!({"name":"sdable_list_project_services","arguments":{}}),
        ),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap();
        input.flush().unwrap();
        let response: Value = serde_json::from_str(&output.next().unwrap().unwrap()).unwrap();
        if id == 2 {
            assert!(response.get("error").is_none(), "{response}");
            let bundle = &response["result"]["structuredContent"]["data"]["bundles"][0];
            assert!(
                bundle.is_object() && bundle.get("unavailable").is_none(),
                "{response}"
            );
            assert_eq!(bundle["templates"].as_array().unwrap().len(), 2);
            assert_eq!(
                bundle["configurationSchema"]["properties"]["port"]["maximum"],
                65535
            );
            assert!(bundle.get("uiSchema").is_none());
            assert!(bundle.get("translations").is_none());
        }
    }
    agents::terminate_child(&mut child);
}
