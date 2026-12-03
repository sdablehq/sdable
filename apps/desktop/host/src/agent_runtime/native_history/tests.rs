#![cfg(test)]
use super::*;

fn response(session: &str, turn: &str) -> PageResponse {
    serde_json::from_value(json!({"version":1,"sessionId":session,"scope":"exactTurn","turnId":turn,
        "nextCursor":"native:opaque:cursor", "backwardsCursor":null,
        "hasEarlier":true, "rangeComplete":false,
        "updates":[{"sessionUpdate":"agent_message_chunk", "messageId":"native-item",
            "content":{"type":"text","text":"Original text"},"_meta":{
                "sdable.com/native-facts":{"version":1,"sessionId":session,"turn":{"id":turn},"itemId":"native-item"}}}]})).unwrap()
}
fn request() -> AgentNativeHistoryRequest {
    AgentNativeHistoryRequest {
        version: 1,
        session_id: "native-session".into(),
        scope: AgentNativeHistoryScope::ExactTurn,
        turn_id: Some("native-turn".into()),
        cursor: Some("original:opaque".into()),
        limit: 2,
        window_generation: None,
        message_revisions: None,
    }
}
#[test]
fn page_keeps_native_cursor_and_turn_identity_without_synthesizing_time() {
    let page = response("native-session", "native-turn")
        .project(request(), AcpProviderId::Codex, Default::default())
        .unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("native:opaque:cursor"));
    assert_eq!(page.request.cursor.as_deref(), Some("original:opaque"));
    assert_eq!(
        page.messages[0].event.provider_turn_id.as_deref(),
        Some("native-turn")
    );
    assert_eq!(
        page.messages[0].event.parts[0].provider_item_id.as_deref(),
        Some("native-item")
    );
    assert_eq!(page.messages[0].event.provider_turns[0].started_at_ms, None);
}
#[test]
fn page_rejects_wrong_scope_and_exact_turn_updates_without_native_identity() {
    assert!(
        response("other", "native-turn")
            .project(request(), AcpProviderId::Codex, Default::default())
            .is_err()
    );
    assert!(
        response("native-session", "other")
            .project(request(), AcpProviderId::Codex, Default::default())
            .is_err()
    );
    let mut exact = response("native-session", "native-turn");
    exact.updates[0]["_meta"] = json!({});
    assert!(
        exact
            .project(request(), AcpProviderId::Codex, Default::default())
            .is_err(),
        "an exact Turn request requires native Turn identity"
    );
    let mut messages = response("native-session", "native-turn");
    messages.updates[0]["_meta"] = json!({});
    messages.scope = AgentNativeHistoryScope::Messages;
    messages.turn_id = None;
    messages.range_complete = true;
    assert!(
        messages
            .project(
                AgentNativeHistoryRequest::latest("native-session", 2),
                AcpProviderId::Codex,
                Default::default(),
            )
            .is_ok(),
        "ordinary message history does not require native Turn/item metadata"
    );
}

#[test]
fn real_transport_reads_only_the_native_extension_and_keeps_its_scope() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("native-reader.mjs");
    let log = root.path().join("requests.log");
    std::fs::write(&script, r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const send = (id,result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);appendFileSync(process.env.REQUEST_LOG,JSON.stringify(r)+'\n');
 if(r.method==='initialize')send(r.id,{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{_meta:{'sdable.com/history-read':{version:1,pagination:{version:1,method:'_sdable/read-history'},exactTurn:{version:1}}}}});
 else if(r.method==='_sdable/read-history')send(r.id,{...r.params,nextCursor:'native:older',backwardsCursor:null,hasEarlier:true,rangeComplete:r.params.scope==='messages',updates:[{
   sessionUpdate:'agent_message_chunk',messageId:'item',content:{type:'text',text:'Native reply'},
   _meta:{'sdable.com/native-facts':{version:1,sessionId:r.params.sessionId,turn:{id:r.params.turnId??'turn',startedAtMs:10000,durationMs:1700},itemId:'item'}}
 }]});
 else throw Error('Forbidden read side effect: '+r.method);
});
"#).unwrap();
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("codex"),
        &root.path().join("unused-mcp.mjs"),
        None,
    );
    config.current_dir = root.path().to_path_buf();
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.mcp_launcher = None;
    config
        .environment
        .insert("REQUEST_LOG".into(), log.as_os_str().to_owned());
    let server = AcpServer::start(
        &config,
        "core-session",
        agents::AgentPermissionMode::RequestApproval,
    )
    .unwrap();
    use connection_capabilities::{CapabilityStatus, ConnectionCapability as C};
    let initial = server.connection_capabilities.lock().unwrap().clone();
    assert_eq!(
        initial.facts[&C::NativeTurnFacts].status,
        CapabilityStatus::Unknown
    );
    assert_eq!(
        initial.facts[&C::NativeDuration].status,
        CapabilityStatus::Unknown
    );
    assert!(initial.supports(C::PaginatedHistory));
    let first = server
        .read_native_page(AgentNativeHistoryRequest::latest("native-session", 2))
        .unwrap();
    assert_eq!(first.next_cursor.as_deref(), Some("native:older"));
    assert_eq!(
        first.messages[0].event.provider_turn_id.as_deref(),
        Some("turn")
    );
    assert_eq!(
        first.messages[0].event.provider_turns[0].duration_ms,
        Some(1700)
    );
    let observed = server.connection_capabilities.lock().unwrap().clone();
    assert!(observed.supports(C::NativeTurnFacts));
    assert!(observed.supports(C::NativeDuration));
    assert_eq!(observed.actual_declaration, initial.actual_declaration);
    assert_eq!(
        observed.facts[&C::McpIdentity],
        initial.facts[&C::McpIdentity]
    );
    let mut exact = request();
    exact.cursor = Some("original:opaque".into());
    server.read_native_page(exact).unwrap();
    let requests = std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        requests
            .iter()
            .filter_map(|request| request["method"].as_str())
            .collect::<Vec<_>>(),
        ["initialize", "_sdable/read-history", "_sdable/read-history"]
    );
    assert_eq!(requests[2]["params"]["turnId"], "native-turn");
    assert_eq!(requests[2]["params"]["cursor"], "original:opaque");
}

#[test]
fn capability_version_and_exact_turn_are_independent() {
    let current = json!({"_meta":{HISTORY_READ_KEY:{
        "version":1,
        "pagination":{"version":1,"method":HISTORY_READ_METHOD},
        "exactTurn":{"version":1}
    }}});
    assert!(paginated_supported(&current));
    assert!(exact_turn_supported(&current));
    let mut previous = current.clone();
    previous["_meta"][HISTORY_READ_KEY]["version"] = json!(2);
    assert!(!paginated_supported(&previous));
    assert!(!exact_turn_supported(&previous));
    let mut previous_page = current.clone();
    previous_page["_meta"][HISTORY_READ_KEY]["pagination"]["version"] = json!(2);
    assert!(!paginated_supported(&previous_page));
    let old = json!({"_meta":{"sdable.com/native-facts":{
        "version":1,
        "readPage":{"version":1,"method":"_sdable/read-page"}
    }}});
    assert!(!paginated_supported(&old));
    assert!(!exact_turn_supported(&old));
}

#[test]
fn replay_and_page_phase_observations_update_their_connection_only() {
    use connection_capabilities::{CapabilityStatus, ConnectionCapabilities, ConnectionCapability};
    for paginated in [false, true] {
        let initial = ConnectionCapabilities::negotiate(
            &json!({"agentCapabilities":{"loadSession":true}}),
            provider_definition(AcpProviderId::Custom),
        );
        let matrix = Arc::new(Mutex::new(initial.clone()));
        let unrelated = Arc::new(Mutex::new(initial.clone()));
        for value in ["invalid", "commentary"] {
            let update = json!({"sessionUpdate":"agent_message_chunk", "messageId":"item",
                "content":{"type":"text","text":"Original text"},
                "_meta":{"sdable":{"messagePhase":{"version":1,"value":value}}}});
            let result = if paginated {
                let page = PageResponse {
                    version: 1,
                    session_id: "native-session".into(),
                    scope: AgentNativeHistoryScope::Messages,
                    turn_id: None,
                    next_cursor: None,
                    backwards_cursor: None,
                    has_earlier: false,
                    range_complete: true,
                    updates: vec![update],
                };
                page.project(
                    AgentNativeHistoryRequest::latest("native-session", 2),
                    AcpProviderId::Custom,
                    Arc::clone(&matrix),
                )
                .map(|page| page.messages)
            } else {
                let mut replay = acp_history_replay::ReplayMessages::new(Arc::clone(&matrix));
                replay
                    .update(
                        &json!({"method":"session/update", "params":{"update":update}}),
                        AcpProviderId::Custom,
                    )
                    .and_then(|()| replay.finish())
            };
            let facts = &matrix.lock().unwrap().facts;
            if value == "invalid" {
                assert!(result.is_err());
                assert_eq!(facts, &initial.facts);
            } else {
                assert_eq!(
                    result.unwrap()[0].event.parts[0].message_phase,
                    Some(sdable_core::session::SessionMessagePhase::Commentary)
                );
                assert_eq!(
                    facts[&ConnectionCapability::MessagePhase].status,
                    CapabilityStatus::Supported
                );
                assert!(
                    facts[&ConnectionCapability::MessagePhase]
                        .source
                        .contains("observation")
                );
            }
            for (key, fact) in &initial.facts {
                if *key != ConnectionCapability::MessagePhase {
                    assert_eq!(&facts[key], fact);
                }
            }
            assert_eq!(unrelated.lock().unwrap().facts, initial.facts);
        }
    }
}
