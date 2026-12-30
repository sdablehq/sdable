#![cfg(test)]
use super::*;

mod interaction_cancellation;
mod mcp_identity_tests;

struct PanickingPipe;
impl std::io::Read for PanickingPipe {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        panic!("ACP stdout reader failed");
    }
}

fn state() -> Arc<ReaderState> {
    let stdin = Arc::new(Mutex::new(None));
    let pending = Arc::new(Mutex::new(BTreeMap::new()));
    let sessions = Arc::new(Mutex::new(BTreeMap::new()));
    let replaying = Arc::new(Mutex::new(BTreeSet::new()));
    let alive = Arc::new(AtomicBool::new(true));
    let permission_handlers = Arc::new(Mutex::new(BTreeMap::new()));
    let history_requests = Arc::new(super::super::super::acp_history::HistoryRequests::new(
        Arc::clone(&pending),
        Arc::clone(&sessions),
        Arc::clone(&replaying),
        Arc::clone(&alive),
    ));
    Arc::new(ReaderState {
        sdable_session_id: "reader-test".into(),
        pending,
        sessions,
        replaying,
        history_requests,
        configurations: Arc::new(Mutex::new(
            super::super::super::acp_session_config::AcpSessionConfigurations::default(),
        )),
        elicitations: super::super::super::acp_elicitation::AcpElicitationRegistry::new(
            Arc::clone(&stdin),
        ),
        permissions: AcpPermissionRegistry::new(
            Arc::clone(&stdin),
            Arc::clone(&permission_handlers),
        ),
        permission_handlers,
        provider: AcpProviderId::Codex,
        connection_capabilities: Arc::new(Mutex::new(
            super::super::super::connection_capabilities::ConnectionCapabilities::default(),
        )),
        stdin,
        alive,
    })
}

#[test]
fn stdout_panic_closes_original_pending_with_the_same_primary_identity() {
    let state = state();
    let (pending, response) = mpsc::channel();
    let (session, update) = mpsc::channel();
    state.pending.lock().unwrap().insert(1, pending);
    state
        .sessions
        .lock()
        .unwrap()
        .insert("provider-session".into(), session);
    let read = Arc::clone(&state);
    let primary = crate::response::unwind::sync(
        "acpStdout",
        std::panic::AssertUnwindSafe(move || read.read(PanickingPipe)),
    )
    .unwrap_err();
    state.close(Some(&primary));
    for closed in [response.recv().unwrap(), update.recv().unwrap()] {
        assert_eq!(closed[ACP_TRANSPORT_CLOSED_KEY], true);
        let transported = closed_error(&closed).unwrap();
        assert_eq!(transported.error_id(), primary.error_id());
        assert_eq!(transported.code, primary.code);
    }
    assert!(!state.alive.load(Ordering::Acquire));
    assert!(state.pending.lock().unwrap().is_empty());
    assert!(state.sessions.lock().unwrap().is_empty());
}

#[test]
fn stdout_routes_success_before_normal_eof_and_handles_departed_observers() {
    let state = state();
    let (pending, response) = mpsc::channel();
    state.pending.lock().unwrap().insert(7, pending);
    let (abandoned, observer) = mpsc::channel();
    state.pending.lock().unwrap().insert(8, abandoned);
    drop(observer);
    state
        .read(
            br#"{"jsonrpc":"2.0","id":7,"result":{"ok":true}}
"#
            .as_slice(),
        )
        .unwrap();
    state.close(None);
    assert_eq!(response.recv().unwrap()["result"]["ok"], true);
    assert!(state.pending.lock().unwrap().is_empty());
    assert!(!state.alive.load(Ordering::Acquire));
}

#[test]
fn configuration_observations_follow_wire_order_without_an_active_turn() {
    let state = state();
    state.configurations.lock().unwrap().sent(&json!({
        "id": 7, "method": "session/new", "params": {}
    }));
    let (pending, response) = mpsc::channel();
    state.pending.lock().unwrap().insert(7, pending);
    state.read(br#"{"jsonrpc":"2.0","id":7,"result":{"sessionId":"s","configOptions":[{"id":"model","currentValue":"a"}]}}
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"config_option_update","configOptions":[{"id":"model","currentValue":"b"}]}}}
"#.as_slice()).unwrap();
    assert_eq!(
        response.recv().unwrap()["result"]["configOptions"][0]["currentValue"],
        "a"
    );
    assert_eq!(
        state.configurations.lock().unwrap().current("s").unwrap()["configOptions"][0]["currentValue"],
        "b"
    );
    assert!(state.sessions.lock().unwrap().is_empty());
}

fn permission_wire(run: impl FnOnce(&Arc<ReaderState>)) -> Vec<Value> {
    permission_wire_provider(AcpProviderId::Codex, run)
}

fn permission_wire_provider(
    provider: AcpProviderId,
    run: impl FnOnce(&Arc<ReaderState>),
) -> Vec<Value> {
    let mut peer = std::process::Command::new("node")
        .args(["-e", "process.stdin.pipe(process.stdout)"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut state = state();
    Arc::get_mut(&mut state).unwrap().provider = provider;
    let version = match provider {
        AcpProviderId::Codex => "1.12.0-sdable.6",
        AcpProviderId::Claude => "0.79.0",
        _ => unreachable!("wire fixture requires an explicitly verified connector"),
    };
    *state.connection_capabilities.lock().unwrap() =
        super::super::super::connection_capabilities::ConnectionCapabilities::negotiate(
            &json!({"agentInfo":{"version":version},"agentCapabilities":{}}),
            provider_definition(provider),
        );
    *state.stdin.lock().unwrap() = peer.stdin.take();
    run(&state);
    state.stdin.lock().unwrap().take();
    let output = peer.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn receive(state: &ReaderState, value: Value) {
    state.read(format!("{value}\n").as_bytes()).unwrap();
}

fn mcp_update(call: &str) -> Value {
    json!({"jsonrpc":"2.0", "method":"session/update", "params":{
        "sessionId":"s", "update":{
            "sessionUpdate":"tool_call", "toolCallId":call,
            "title":"mcp.sdable.read_context", "rawInput":{"server":"sdable","tool":"sdable_read_context"},
            "_meta":{"is_mcp_tool_call":true}
        }
    }})
}

fn mcp_permission(id: i64, call: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "method":"session/request_permission", "params":{
        "sessionId":"s", "toolCall":{"toolCallId":call},
        "_meta":{"is_mcp_tool_approval":true},
        "options":[{"optionId":"allow-original", "name":"Allow once", "kind":"allow_once"}]
    }})
}

fn install_permission_route(state: &ReaderState) {
    let (failures, _) = mpsc::channel();
    state.permission_handlers.lock().unwrap().insert(
        "s".into(),
        AcpPermissionRoute::new(
            Arc::new(|_, _| {
                panic!("Unmatched MCP approvals must not fall back to native permission")
            }),
            failures,
            None,
        ),
    );
}

#[test]
fn mcp_permission_without_an_active_turn_is_cancelled() {
    let replies = permission_wire(|state| {
        receive(state, mcp_update("unknown"));
        receive(state, mcp_permission(1, "unknown"));
        install_permission_route(state);
        receive(state, mcp_update("late"));
        state.permission_handlers.lock().unwrap().remove("s");
        receive(state, mcp_permission(2, "late"));
    });
    assert_eq!(replies.len(), 2);
    for (index, reply) in replies.iter().enumerate() {
        assert_eq!(reply["id"], index + 1);
        assert_eq!(reply["result"]["outcome"], json!({"outcome":"cancelled"}));
    }
}

#[test]
fn mcp_permission_markers_expire_with_their_turn() {
    let replies = permission_wire(|state| {
        install_permission_route(state);
        receive(state, mcp_update("previous-turn"));
        state.permission_handlers.lock().unwrap().remove("s");
        receive(state, mcp_update("between-turns"));
        install_permission_route(state);
        receive(state, mcp_permission(1, "previous-turn"));
        receive(state, mcp_permission(2, "between-turns"));
        receive(state, mcp_update("current-turn"));
        receive(state, mcp_permission(3, "current-turn"));
        receive(state, mcp_permission(4, "current-turn"));
        state.replaying.lock().unwrap().insert("s".into());
        receive(state, mcp_update("history"));
        receive(state, mcp_permission(5, "history"));
        state.replaying.lock().unwrap().remove("s");
        receive(state, mcp_permission(6, "history"));
    });
    assert_eq!(replies.len(), 6);
    for (index, reply) in replies.iter().enumerate() {
        assert_eq!(reply["id"], index + 1);
        let expected = if index == 2 {
            json!({"outcome":"selected", "optionId":"allow-original"})
        } else {
            json!({"outcome":"cancelled"})
        };
        assert_eq!(reply["result"]["outcome"], expected);
    }
}

#[test]
fn cancelled_turn_revokes_captured_routes_and_late_markers_before_replacement() {
    for close_transport in [false, true] {
        let replies = permission_wire(|state| {
            install_permission_route(state);
            receive(state, mcp_update("before-cancel"));
            let captured = state.permission_handlers.lock().unwrap()["s"].clone();
            if close_transport {
                state.permissions.cancel_all();
            } else {
                state.permissions.cancel_session("s");
            }
            assert!(state.permission_handlers.lock().unwrap().contains_key("s"));
            state.permissions.dispatch(
                &mcp_permission(1, "before-cancel"),
                Some(captured.clone()),
                state.provider,
                false,
                &state.connection_capabilities,
            );
            receive(state, mcp_update("after-cancel"));
            receive(state, mcp_permission(2, "after-cancel"));
            let mut native = mcp_permission(3, "native-after-cancel");
            native["params"].as_object_mut().unwrap().remove("_meta");
            receive(state, native);
            install_permission_route(state);
            state.permissions.dispatch(
                &mcp_permission(4, "before-cancel"),
                Some(captured),
                state.provider,
                false,
                &state.connection_capabilities,
            );
            receive(state, mcp_update("new-turn"));
            receive(state, mcp_permission(5, "new-turn"));
        });
        assert_eq!(replies.len(), 5);
        for (index, reply) in replies.iter().enumerate() {
            assert_eq!(reply["id"], index + 1);
            let expected = if index == 4 {
                json!({"outcome":"selected", "optionId":"allow-original"})
            } else {
                json!({"outcome":"cancelled"})
            };
            assert_eq!(reply["result"]["outcome"], expected);
        }
    }
}

#[test]
fn external_native_permission_keeps_its_request_and_exact_selected_option() {
    let (observed, received) = mpsc::channel();
    let mut request = mcp_permission(7, "external-command");
    request["params"].as_object_mut().unwrap().remove("_meta");
    request["params"]["toolCall"]["rawInput"] = json!({
        "path":"/outside-project/selected-file", "network":"https://example.invalid"
    });
    request["params"]["options"] = json!([
        {"optionId":"this-operation", "name":"Allow this operation", "kind":"allow_once"},
        {"optionId":"this-session", "name":"Allow this session", "kind":"allow_once"}
    ]);
    let replies = permission_wire(|state| {
        let (failures, _) = mpsc::channel();
        state.permission_handlers.lock().unwrap().insert(
            "s".into(),
            AcpPermissionRoute::new(
                Arc::new(move |request, respond| {
                    observed
                        .send(serde_json::to_value(request).unwrap())
                        .unwrap();
                    respond(agents::AgentPermissionResponse::Selected {
                        option_id: "this-session".into(),
                    })?;
                    Ok(Box::new(|| {}))
                }),
                failures,
                None,
            ),
        );
        receive(state, request.clone());
    });
    let observed = received.recv().unwrap();
    assert_eq!(observed["toolCall"], request["params"]["toolCall"]);
    assert_eq!(observed["options"], request["params"]["options"]);
    assert_eq!(
        replies,
        vec![json!({"jsonrpc":"2.0", "id":7, "result":{
            "outcome":{"outcome":"selected", "optionId":"this-session"}
        }})]
    );
}

#[test]
fn native_elicitation_wire_returns_original_actions_without_permission_or_message_rewrite() {
    for action in ["accept", "decline", "cancel"] {
        let replies = permission_wire(|state| {
            let (failures, _) = mpsc::channel();
            let mut route =
                AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
            route.elicitation_handler = Some(Arc::new(move |request, respond| {
                assert_eq!(request.tool_call_id.as_deref(), Some("native-tool"));
                let response = if action == "accept" {
                    json!({"action":action,"content":{"name":"实际输入"}})
                } else {
                    json!({"action":action,"content":null})
                };
                respond(response)?;
                Ok(Box::new(|| {}))
            }));
            state
                .permission_handlers
                .lock()
                .unwrap()
                .insert("s".into(), route);
            receive(
                state,
                json!({"jsonrpc":"2.0","id":"native-request","method":"elicitation/create","params":{
                    "mode":"form","sessionId":"s","toolCallId":"native-tool","message":"输入名称",
                    "requestedSchema":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}
                }}),
            );
        });
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["id"], "native-request");
        assert_eq!(replies[0]["result"]["action"], action);
        assert!(replies[0]["result"].get("outcome").is_none());
        if action != "accept" {
            assert!(replies[0]["result"].get("content").is_none());
        }
    }
}

#[test]
fn native_url_cancellation_notification_expires_the_original_request_once() {
    let replies = permission_wire(|state| {
        let (failures, _) = mpsc::channel();
        let (responses, received) = mpsc::channel();
        let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
        route.elicitation_handler = Some(Arc::new(move |request, respond| {
            assert!(request.tool_call_id.is_none(), "no last-tool fallback");
            assert_eq!(
                request.payload["arguments"]["url"],
                "https://example.com/authorize"
            );
            responses.send(respond).unwrap();
            Ok(Box::new(|| {}))
        }));
        state
            .permission_handlers
            .lock()
            .unwrap()
            .insert("s".into(), route);
        receive(
            state,
            json!({"jsonrpc":"2.0","id":51,"method":"elicitation/create","params":{
                "sessionId":"s","mode":"url","url":"https://example.com/authorize","message":"授权页面","elicitationId":"flow"
            }}),
        );
        let respond = received.recv().unwrap();
        receive(
            state,
            json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":51}}),
        );
        assert!(respond(json!({"action":"accept"})).is_err());
        receive(
            state,
            json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":51}}),
        );
    });
    assert_eq!(
        replies,
        vec![json!({"jsonrpc":"2.0","id":51,"result":{"action":"cancel"}})]
    );
}

#[test]
fn claude_elicitation_uses_negotiated_matrix_and_original_cancel_completion_lifecycle() {
    use super::super::super::connection_capabilities::ConnectionCapabilities;
    let replies = permission_wire_provider(AcpProviderId::Claude, |state| {
        *state.connection_capabilities.lock().unwrap() = ConnectionCapabilities::default();
        let form = json!({"jsonrpc":"2.0","id":71,"method":"elicitation/create","params":{
            "sessionId":"s","mode":"form","message":"选择环境",
            "requestedSchema":{"type":"object","properties":{"choice":{"type":"string"}}}
        }});
        receive(state, form.clone());
        *state.connection_capabilities.lock().unwrap() = ConnectionCapabilities::negotiate(
            &json!({"agentInfo":{"version":"0.79.0"},"agentCapabilities":{}}),
            provider_definition(AcpProviderId::Claude),
        );
        let (arrivals, delivered) = mpsc::channel();
        let (cancellations, cancelled) = mpsc::channel();
        let (failures, _) = mpsc::channel();
        let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
        route.elicitation_handler = Some(Arc::new(move |_, respond| {
            arrivals.send(respond).unwrap();
            let cancellations = cancellations.clone();
            Ok(Box::new(move || {
                cancellations.send(()).unwrap();
            }))
        }));
        state
            .permission_handlers
            .lock()
            .unwrap()
            .insert("s".into(), route);
        let mut supported = form;
        supported["id"] = json!(72);
        receive(state, supported);
        let form_response = delivered.recv_timeout(Duration::from_secs(2)).unwrap();
        receive(
            state,
            json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":72}}),
        );
        cancelled.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(form_response(json!({"action":"accept","content":{}})).is_err());
        receive(
            state,
            json!({"jsonrpc":"2.0","id":73,"method":"elicitation/create","params":{
                "sessionId":"s","mode":"url","message":"认证","url":"https://example.com/auth","elicitationId":"flow"
            }}),
        );
        let url_response = delivered.recv_timeout(Duration::from_secs(2)).unwrap();
        receive(
            state,
            json!({"jsonrpc":"2.0","method":"elicitation/complete","params":{"elicitationId":"flow"}}),
        );
        cancelled.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(url_response(json!({"action":"accept"})).is_err());
    });
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["id"], 71);
    assert_eq!(replies[0]["error"]["code"], -32601);
    assert_eq!(replies[1]["id"], 72);
    assert_eq!(replies[1]["result"]["action"], "cancel");
    assert_eq!(replies[2]["id"], 73);
    assert_eq!(replies[2]["result"]["action"], "accept");
}

#[test]
fn retired_reader_cannot_settle_or_disconnect_the_replacement() {
    let retired = state();
    let active = state();
    let old_request = retired.routes().register(7).unwrap();
    let new_request = active.routes().register(7).unwrap();
    let (updates, live) = mpsc::channel();
    active.sessions.lock().unwrap().insert("s".into(), updates);
    retired.close(None);
    assert!(
        old_request.try_recv().unwrap()[ACP_TRANSPORT_CLOSED_KEY]
            .as_bool()
            .unwrap()
    );
    retired
        .read(br#"{"id":7,"result":"old"}"#.as_slice())
        .unwrap();
    assert!(active.alive.load(Ordering::Acquire));
    assert!(matches!(
        new_request.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert!(matches!(live.try_recv(), Err(mpsc::TryRecvError::Empty)));
    active
        .read(br#"{"id":7,"result":"new"}"#.as_slice())
        .unwrap();
    assert_eq!(new_request.try_recv().unwrap()["result"], "new");
}
