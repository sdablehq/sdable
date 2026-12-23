#![cfg(test)]
use super::*;
use agents::AgentPermissionMode::{FullAccess, RequestApproval};
use sdable_core::node_runtime::NodeRuntimeConfiguration;
use std::{fs, os::unix::fs::PermissionsExt};

fn executable(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

struct Peer {
    root: tempfile::TempDir,
    controller: SessionController,
    adapter: &'static str,
    session: String,
}

impl Peer {
    fn new(adapter: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        executable(
            &root.path().join("peer.mjs"),
            r#"#!/usr/bin/env node
import {createInterface} from 'node:readline';
import {appendFileSync,existsSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
const send=(id,result,error)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
const log=(method,command)=>appendFileSync('requests',JSON.stringify({method,command,pid:process.pid,node:process.execPath})+'\n');
let bridge;
createInterface({input:process.stdin}).on('line',line=>{
 const {method,id,params}=JSON.parse(line);
 if(method==='session/new'||method==='session/load') bridge=params.mcpServers[0];
 log(method,bridge?.command);
 if(method==='initialize') send(id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},
    agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
 else if(method==='session/new'||method==='session/load') send(id,{sessionId:params.sessionId??'bound',configOptions:[]});
 else if(method==='session/close') {
   if(existsSync('refuse')) send(id,undefined,{code:-32001,message:'settings close refused'});
   else send(id,{});
 } else if(method==='session/prompt') {
   if(bridge) execFileSync(bridge.command,bridge.args,{timeout:4000});
   send(id,{stopReason:'end_turn'});
 } else send(id,undefined,{code:-32601,message:method});
});
"#,
        );
        let session = format!("optional:{}", root.path().display());
        Self {
            root,
            controller: SessionController::new(),
            adapter,
            session,
        }
    }

    fn prepare(&self, node: Option<&Path>, intent: PreparationIntent) -> PreparedAgentConnection {
        let program = self.root.path().join("peer.mjs");
        let custom = (self.adapter != "opencode").then(|| agents::CustomAgentDefinition {
            id: self.adapter.into(),
            name: "Custom".into(),
            program: program.clone(),
            args: Vec::new(),
            env: BTreeMap::new(),
        });
        self.controller
            .prepare_at_generation_with_intent(
                self.adapter,
                0,
                &program,
                None,
                node,
                None,
                Some(&self.root.path().join("sdable-mcp-host.mjs")),
                custom.as_ref(),
                intent,
            )
            .unwrap()
    }

    fn requests(&self) -> Vec<Value> {
        fs::read_to_string(self.root.path().join("requests"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn release(&self, connection: &PreparedAgentConnection) -> Result<bool, ErrorInput> {
        self.controller.release_probe_transport(
            self.adapter,
            connection,
            Instant::now() + PROBE_TRANSPORT_CLOSE_TIMEOUT,
        )
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        mcp_registry::clear(&self.session);
        let result = self
            .controller
            .force_close_agent_connections(Duration::from_secs(3));
        if !thread::panicking() {
            assert!(result.unwrap().pending.is_empty());
        }
    }
}

fn install_tool(script: &Path) {
    fs::write(script,r#"
import {createConnection} from 'node:net';
import {appendFileSync} from 'node:fs';
appendFileSync('tool-interpreters',process.execPath+'\n');
import {createInterface} from 'node:readline';
const [endpoint,token]=process.argv.slice(2);
const [host,port]=endpoint.split(':');
const socket=createConnection({host,port:Number(port)});
socket.on('connect',()=>socket.write(JSON.stringify({token,id:'probe',invocationId:'probe-'+process.pid,
 name:'local_probe',arguments:{}})+'\n'));
createInterface({input:socket}).on('line',line=>{
 const response=JSON.parse(line);
 if(response.id==='probe') process.exit(response.result.isError?1:0);
});
"#).unwrap();
}

mod process_inputs;

#[test]
fn optional_node_tool_turns_rebind_only_the_launcher_and_admit_each_request() {
    for adapter in ["opencode", "local-acp"] {
        for initially_selected in [false, true] {
            let peer = Peer::new(adapter);
            let root = peer.root.path();
            let script = root.join("sdable-mcp-host.mjs");
            install_tool(&script);
            let a = root.join("node-A");
            let b = root.join("node-B");
            for path in [&a, &b] {
                executable(
                    path,
                    "#!/bin/sh\nprintf '%s %s\\n' \"$0\" \"$1\" >> launches\nexec node \"$@\"\n",
                );
            }
            let mut node = NodeRuntimeConfiguration::default();
            node.select(initially_selected.then_some(a.clone()));
            let prepared = peer.prepare(node.selected_command(), PreparationIntent::Business);
            let mut store = SessionStore::default();
            let session = store
                .open_global_session(
                    &ProjectId::from("local".to_owned()),
                    sdable_core::session::SessionSpace::Changes,
                    adapter.into(),
                    "local".into(),
                )
                .unwrap();
            let role = capabilities::for_session(&session);
            let calls = Arc::new(Mutex::new(Vec::new()));
            let mut dispatched = Vec::new();
            for turn in 0..4 {
                if turn == 1 {
                    node.select(Some(b.clone()));
                }
                let business = peer
                    .controller
                    .ensure_business_transport(adapter, &prepared)
                    .unwrap();
                assert!(peer.controller.preparation_is_live(adapter, &business));
                let seen = Arc::clone(&calls);
                let tools = Arc::new(
                    node.selected_command()
                        .map(|_| agents::DynamicTool {
                            name: agents::ToolName::test("local_probe"),
                            description: "local probe".into(),
                            input_schema: json!({"type":"object"}),
                            effects: agents::ToolEffects::read_only(None),
                            action_execution_id: None,
                            handler: agents::tool_handler(move |args| {
                                seen.lock().unwrap().push(turn);
                                Ok(args)
                            }),
                        })
                        .into_iter()
                        .collect::<Vec<_>>(),
                );
                let mut surface = capabilities::TurnSurface::assemble(
                    &role,
                    &format!("turn-{turn}").into(),
                    tools.iter().map(|tool| tool.name.to_string()),
                    capabilities::execution_boundary(root, &[]),
                    RequestApproval,
                );
                if !tools.is_empty() {
                    surface = surface
                        .with_mcp_launcher(node.execution_command().unwrap(), script.clone());
                }
                mcp_registry::publish_surface_with_delivery(
                    &peer.session,
                    Some(Arc::new(surface)),
                    Arc::clone(&tools),
                    None,
                    None,
                );
                let (_, cancel) = mpsc::channel();
                let result = peer.controller.runtime.run_turn(
                    &peer.session,
                    adapter,
                    AgentTurnRequest {
                        cwd: root,
                        prompt: "local",
                        provider_title: None,
                        provider_session_id: (turn != 0).then_some("bound"),
                        fork_before_turn_id: None,
                        permission_mode: if turn == 2 {
                            FullAccess
                        } else {
                            RequestApproval
                        },
                        permission_handler: None,
                        elicitation_handler: None,
                        writable_roots: &[],
                        model: None,
                        reasoning_effort: None,
                        service_tier: None,
                        images: &[],
                        image_offsets: &[],
                        cancel,
                        dynamic_tools: &tools,
                    },
                    || {
                        dispatched.push(turn);
                        Ok(())
                    },
                    |_| {},
                );
                if turn == 2 {
                    let error = result
                        .err()
                        .expect("each turn must pass permission admission");
                    assert!(
                        error
                            .error
                            .as_error()
                            .to_string()
                            .contains("permission mode")
                    );
                } else {
                    assert_eq!(
                        result.unwrap().provider_session_id.as_deref(),
                        Some("bound")
                    );
                }
            }
            assert_eq!(dispatched, [0, 1, 3]);
            let requests = peer.requests();
            let count = |method: &str| requests.iter().filter(|r| r["method"] == method).count();
            eprintln!(
                "{adapter} initial={initially_selected} initialize={} new={} load={} prompt={} calls={:?}",
                count("initialize"),
                count("session/new"),
                count("session/load"),
                count("session/prompt"),
                calls.lock().unwrap()
            );
            assert_eq!(count("initialize"), 2);
            assert_eq!(count("session/new"), 1);
            assert_eq!(count("session/load"), 1);
            assert_eq!(count("session/prompt"), 3);
            assert!(
                requests
                    .iter()
                    .filter(|r| r["method"] != "initialize")
                    .all(|r| r["pid"] == requests[1]["pid"])
            );
            let mut expected = Vec::new();
            if initially_selected {
                expected.push((0, &a));
            }
            expected.extend([(1, &b), (3, &b)]);
            assert_eq!(
                *calls.lock().unwrap(),
                expected.iter().map(|(turn, _)| *turn).collect::<Vec<_>>()
            );
            let launches = fs::read_to_string(root.join("launches")).unwrap();
            assert_eq!(
                launches,
                expected
                    .iter()
                    .map(|(_, path)| format!("{} {}\n", path.display(), script.display()))
                    .collect::<String>()
            );
        }
    }
}

#[test]
fn settings_only_interrupted_catalog_releases_probe_but_not_borrowed_business_transport() {
    use crate::control_plane::resource_closing::ResourceClosing;
    for borrowed in [false, true] {
        let peer = Peer::new("opencode");
        let business = borrowed.then(|| peer.prepare(None, PreparationIntent::Business));
        let probe = peer.prepare(None, PreparationIntent::Probe);
        let server = probe.host.upgrade().unwrap().servers.lock().unwrap()[""].clone();
        assert_eq!(probe.owns_transport(), !borrowed);
        let interrupted = server
            .with_catalog_session(peer.root.path(), |_, _| {
                Err::<(), _>(ResourceClosing::interrupted("settings model discovery"))
            })
            .unwrap_err();
        assert!(ResourceClosing::in_input(&interrupted));
        assert!(
            interrupted
                .as_error()
                .to_string()
                .contains("settings model discovery")
        );
        assert_eq!(peer.release(&probe).unwrap(), !borrowed);
        assert_eq!(
            peer.controller.connection_work_count().unwrap(),
            usize::from(borrowed)
        );
        if let Some(business) = business {
            assert!(
                server.is_alive() && peer.controller.preparation_is_live(peer.adapter, &business)
            );
            assert!(
                peer.controller
                    .with_idle_connector(peer.adapter, || Ok(()))
                    .is_err()
            );
            server.verify_catalog_access(peer.root.path()).unwrap();
            assert!(
                peer.controller
                    .release_adapter_transport(
                        peer.adapter,
                        Instant::now() + PROBE_TRANSPORT_CLOSE_TIMEOUT
                    )
                    .unwrap()
            );
        }
        assert!(server.process.is_settled());
        peer.controller
            .with_idle_connector(peer.adapter, || Ok(()))
            .unwrap();
        let requests = peer.requests();
        let methods = requests
            .iter()
            .map(|r| r["method"].as_str().unwrap())
            .collect::<Vec<_>>();
        let mut expected = vec!["initialize", "session/new", "session/close"];
        if borrowed {
            expected.extend(["session/new", "session/close"]);
        }
        assert_eq!(methods, expected);
        eprintln!(
            "settings borrowed={borrowed} interrupted={interrupted:?} requests={methods:?} settled=true"
        );
    }
}

#[test]
fn settings_only_refused_close_keeps_probe_occupancy_and_original_diagnostics_until_retry() {
    use crate::control_plane::resource_closing::ResourceClosing;
    use sdable_core::error::ErrorScope;
    let peer = Peer::new("opencode");
    let probe = peer.prepare(None, PreparationIntent::Probe);
    let server = probe.transport.as_ref().unwrap().upgrade().unwrap();
    let refuse = peer.root.path().join("refuse");
    fs::write(&refuse, "").unwrap();
    let scope = ErrorScope::named("refresh_agent_models");
    let original = scope.capture(ResourceClosing::interrupted("settings model discovery"));
    let interrupted = server
        .with_catalog_session(peer.root.path(), |_, _| {
            Err::<(), ErrorInput>(original.clone().into())
        })
        .unwrap_err();
    let observed = scope.capture(interrupted);
    assert_eq!(observed.error_id(), original.error_id());
    assert_eq!(observed.technical_detail, original.technical_detail);
    assert!(!ResourceClosing::in_scoped(&observed));
    let diagnostics = observed.diagnostic_data();
    let close = &diagnostics["handlingErrors"][0];
    assert!(
        close["message"]
            .as_str()
            .unwrap()
            .contains("settings close refused")
    );
    assert!(close["data"]["errorId"].is_string());
    let failed = peer.release(&probe).unwrap_err();
    let detail = failed.as_error().to_string();
    assert!(
        detail.contains(&server.process.instance_id)
            && detail.contains(&server.process.pid().to_string()),
        "{detail}"
    );

    let retained = scope.capture(failed);
    assert!(retained.technical_detail.contains("settings close refused"));
    assert_eq!(retained.error_id(), close["data"]["errorId"].as_str());
    assert_eq!(peer.controller.connection_work_count().unwrap(), 1);
    assert!(!server.process.is_settled());
    assert_eq!(
        peer.controller.connector_occupancy(peer.adapter).unwrap(),
        ConnectorOccupancy::Probe
    );
    assert!(
        peer.controller
            .with_idle_connector(peer.adapter, || Ok(()))
            .is_err()
    );
    fs::remove_file(refuse).unwrap();
    assert!(peer.release(&probe).unwrap());
    assert!(server.process.is_settled());
    assert_eq!(peer.controller.connection_work_count().unwrap(), 0);
    peer.controller
        .with_idle_connector(peer.adapter, || Ok(()))
        .unwrap();
    let requests = peer.requests();
    assert_eq!(
        requests
            .iter()
            .map(|r| r["method"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "initialize",
            "session/new",
            "session/close",
            "session/close"
        ]
    );
    eprintln!("settings rejected close={diagnostics} owner={detail} retry=settled");
}
