#![cfg(test)]
use super::*;
use crate::agent_runtime::acp_process::IdleCloseState;

#[path = "bridge_failure_tests.rs"]
mod listener_failure;

struct Fixture {
    root: tempfile::TempDir,
    host: AcpHost,
    owners: Arc<AcpProcessOwners>,
    session: String,
    tools: Vec<agents::DynamicTool>,
}

impl Fixture {
    fn new(restore: &str) -> Self {
        Self::with_launcher(restore, true)
    }

    fn with_launcher(restore: &str, has_launcher: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("bridge-recovery.mjs");
        std::fs::write(&script, r#"
import { appendFileSync, existsSync, unlinkSync, watch } from 'node:fs';
import { createInterface } from 'node:readline';
import { createConnection } from 'node:net';
const input = createInterface({input:process.stdin});
const options = value => [{id:'mode',category:'mode',type:'select',currentValue:value,
  options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send = (id,result,error) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
const log = value => appendFileSync('requests.log', JSON.stringify({...value,pid:process.pid})+'\n');
let bridge, waitingClose, closeWatcher;
const releaseClose = () => {
  if (!waitingClose || existsSync('close.hold')) return;
  const closing = waitingClose; waitingClose = undefined;
  closeWatcher?.close(); send(closing.id,{});
};
input.on('line', line => {
  const r = JSON.parse(line); log(r);
  if (r.method === 'initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},
    agentCapabilities:process.env.RESTORE==='load'
      ? {loadSession:true,sessionCapabilities:{close:{}}}
      : {sessionCapabilities:{resume:{},close:{}}}});
  else if (['session/new','session/load','session/resume'].includes(r.method)) {
    bridge = r.params.mcpServers[0];
    if (existsSync('restore.fail')) send(r.id,undefined,{code:-32000,message:'restore rejected'});
    else send(r.id,{sessionId:r.params.sessionId ?? 'provider-original',configOptions:options('plan')});
  } else if (r.method === 'session/set_config_option') send(r.id,{configOptions:options(r.params.value)});
  else if (r.method === 'session/close') {
    if (existsSync('close.hold')) { waitingClose = r; closeWatcher ??= watch('.',releaseClose); }
    else send(r.id,{});
  } else if (r.method === 'test/release') {
    unlinkSync('close.hold'); releaseClose();
  } else if (r.method === 'session/prompt') {
    if (!bridge) { send(r.id,{stopReason:'end_turn'}); return; }
    const [,endpoint,token] = bridge.args;
    const [host,port] = endpoint.split(':');
    const client = createConnection({host,port:Number(port)});
    let text = '', completed = false;
    const finish = (result,error) => {
      if (completed) return; completed = true; client.destroy(); send(r.id,result,error);
    };
    client.setTimeout(2000,()=>finish(undefined,{code:-32000,message:'bridge request timed out'}));
    client.on('error',error=>finish(undefined,{code:-32000,message:error.message}));
    client.on('connect',()=>client.write(JSON.stringify({token,id:'probe',invocationId:`${process.pid}:${r.id}`,
      name:'recovery_probe',arguments:{providerSessionId:r.params.sessionId}})+'\n'));
    client.on('data',chunk=>{
      text += chunk;
      let boundary;
      while ((boundary = text.indexOf('\n')) >= 0) {
        const response = JSON.parse(text.slice(0,boundary)); text = text.slice(boundary+1);
        if (response.id !== 'probe') continue;
        log({bridgeResponse:response,endpoint});
        if (response.result.isError) finish(undefined,{code:-32000,message:'bridge rejected probe'});
        else finish({stopReason:'end_turn'});
      }
    });
  }
});
input.on('close',()=>process.exit(0));
"#).unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "bridge recovery fixture",
            AcpProviderId::OpenCode,
            has_launcher.then_some(Path::new("node")),
            &script,
            &root.path().join("unused-launcher.mjs"),
        );
        config.program = PathBuf::from("node");
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_path_buf();
        config.default_model.clear();
        config.environment.insert("RESTORE".into(), restore.into());
        let owners = Arc::new(AcpProcessOwners::default());
        let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
        let session = format!("bridge-recovery:{}", root.path().display());
        let tools = vec![agents::DynamicTool {
            name: agents::ToolName::test("recovery_probe"),
            description: "Confirm restored bridge".into(),
            input_schema: json!({"type":"object"}),
            effects: agents::ToolEffects::read_only(None),
            action_execution_id: None,
            handler: agents::tool_handler(|args| Ok(args)),
        }];
        mcp_registry::publish(&session, Arc::new(tools.clone()));
        Self {
            root,
            host,
            owners,
            session,
            tools,
        }
    }

    fn request(&self, provider_id: Option<&'static str>) -> AgentTurnRequest<'_> {
        let (_, cancel) = mpsc::channel();
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: self.root.path(),
            prompt: "only the successful new input",
            provider_title: None,
            provider_session_id: provider_id,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,
            writable_roots: &[],
            model: Some(""),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &self.tools,
        }
    }

    fn recycle(&self) -> Arc<AcpMcpBridge> {
        let (_, server, _) = self
            .host
            .open_turn_session(
                &self.session,
                &self.request(Some("provider-original")),
                &mut |_, _| Ok(()),
            )
            .unwrap();
        let bridge = self.host.ensure_bridge(&self.session).unwrap();
        self.host
            .begin_idle_close(&self.session, &server.process.instance_id, Instant::now())
            .unwrap();
        assert!(matches!(
            self.host
                .wait_idle_close(
                    &self.session,
                    &server.process.instance_id,
                    Instant::now() + Duration::from_secs(3)
                )
                .unwrap(),
            IdleCloseState::ResourcesReleased
        ));
        self.host
            .complete_idle_close(&self.session, &server.process.instance_id, || Ok(()))
            .unwrap();
        assert!(bridge.has_received_close());
        bridge
    }

    fn fail_binding(
        &self,
        provider_id: Option<&'static str>,
    ) -> (Arc<AcpServer>, Arc<AcpMcpBridge>) {
        let mut acquired = None;
        let failure = sdable_core::error::ErrorScope::named("agentTurnFailed")
            .message("binding write rejected");
        let error = self
            .host
            .open_turn_session(&self.session, &self.request(provider_id), &mut |_, _| {
                let server = Arc::clone(&self.host.servers.lock().unwrap()[&self.session]);
                let bridge = self.host.ensure_bridge(&self.session).unwrap();
                acquired = Some((server, bridge));
                Err(failure.clone().into())
            })
            .err()
            .unwrap();
        let observed = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error);
        assert_eq!(observed.error_id(), failure.error_id());
        if self.root.path().join("close.hold").exists() {
            assert!(
                !observed.diagnostic_data()["handlingErrors"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
        acquired.unwrap()
    }

    fn requests(&self) -> Vec<Value> {
        std::fs::read_to_string(self.root.path().join("requests.log"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn assert_no_prompt(&self) {
        assert!(
            !self
                .requests()
                .iter()
                .any(|r| r["method"] == "session/prompt")
        );
    }

    fn successful_turn(&self, provider_id: Option<&'static str>) -> Arc<AcpMcpBridge> {
        let mut dispatches = 0;
        let output = self
            .host
            .run_turn(
                &self.session,
                self.request(provider_id),
                &mut || {
                    dispatches += 1;
                    Ok(())
                },
                &mut |_| {},
            )
            .unwrap();
        assert_eq!(
            output.provider_session_id.as_deref(),
            Some("provider-original")
        );
        assert_eq!(dispatches, 1);
        let bridge = self.host.ensure_bridge(&self.session).unwrap();
        let requests = self.requests();
        let prompts = requests
            .iter()
            .filter(|r| r["method"] == "session/prompt")
            .collect::<Vec<_>>();
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0]["params"]["sessionId"], "provider-original");
        let probe = requests
            .iter()
            .find(|r| r.get("bridgeResponse").is_some())
            .unwrap();
        assert_eq!(probe["endpoint"], bridge.endpoint);
        assert_eq!(probe["bridgeResponse"]["result"]["isError"], false);
        assert_eq!(
            probe["bridgeResponse"]["result"]["data"]["providerSessionId"],
            "provider-original"
        );
        bridge
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let hold = self.root.path().join("close.hold");
        if hold.exists() {
            std::fs::remove_file(hold).unwrap();
        }
        let closed = self.owners.shutdown(Duration::from_secs(3));
        if thread::panicking() {
            if let Err(error) = closed {
                eprintln!("Fixture cleanup also failed: {error:?}");
            }
        } else {
            closed.unwrap();
        }
        mcp_registry::clear(&self.session);
    }
}

#[test]
fn tools_without_launcher_fail_before_new_or_original_identity_restore() {
    for (restore, provider_id) in [
        ("load", None),
        ("load", Some("provider-original")),
        ("resume", Some("provider-original")),
    ] {
        let fixture = Fixture::with_launcher(restore, false);
        let mut dispatches = 0;
        let error = fixture
            .host
            .run_turn(
                &fixture.session,
                fixture.request(provider_id),
                &mut || {
                    dispatches += 1;
                    Ok(())
                },
                &mut |_| {},
            )
            .err()
            .expect("governance tools must not disappear from an accepted Turn");
        let error = sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error.error);
        assert!(error.technical_detail.contains("no MCP launcher"));
        assert_eq!(error.context["acp"]["sdableSessionId"], fixture.session);
        if let Some(id) = provider_id {
            assert_eq!(error.context["acp"]["providerSessionId"], id);
        }
        assert_eq!(dispatches, 0);
        if fixture.root.path().join("requests.log").exists() {
            assert!(fixture.requests().iter().all(|request| {
                !matches!(
                    request["method"].as_str(),
                    Some("session/new" | "session/load" | "session/resume" | "session/prompt")
                )
            }));
        }
        assert!(fixture.host.servers.lock().unwrap().is_empty());
        assert!(fixture.host.sessions.lock().unwrap().is_empty());
        assert!(
            fixture
                .host
                .cached_bridge_for_test(&fixture.session)
                .is_none()
        );
        assert_eq!(fixture.owners.unsettled_count().unwrap(), 0);
    }
}

#[test]
fn adding_tools_without_launcher_preserves_the_live_unbridged_session() {
    let fixture = Fixture::with_launcher("load", false);
    let mut without_tools = fixture.request(None);
    without_tools.dynamic_tools = &[];
    let (original, server, _) = fixture
        .host
        .open_turn_session(&fixture.session, &without_tools, &mut |_, _| Ok(()))
        .unwrap();
    assert!(!original.mcp_bridged);
    let before = fixture.requests();
    let error = fixture
        .host
        .run_turn(
            &fixture.session,
            fixture.request(Some("provider-original")),
            &mut || panic!("a missing launcher must fail before dispatch"),
            &mut |_| {},
        )
        .err()
        .unwrap();
    assert!(
        error
            .error
            .as_error()
            .to_string()
            .contains("no MCP launcher")
    );
    assert_eq!(fixture.requests(), before);
    assert!(server.process.accepts_work());
    assert!(Arc::ptr_eq(
        &fixture.host.servers.lock().unwrap()[&fixture.session],
        &server
    ));
    assert_eq!(
        fixture.host.sessions.lock().unwrap()[&fixture.session].provider_session_id,
        original.provider_session_id
    );
}

#[test]
fn continuous_turns_reuse_the_same_provider_connection_and_current_tool_handlers() {
    let fixture = Fixture::new("load");
    let observed = Arc::new(Mutex::new(Vec::new()));
    let mut server = None;
    let mut bridge = None;
    for turn in 0..3 {
        let mut tools = fixture.tools.clone();
        let calls = Arc::clone(&observed);
        tools[0].handler = agents::tool_handler(move |args| {
            calls.lock().unwrap().push((turn, args.clone()));
            Ok(args)
        });
        mcp_registry::publish(&fixture.session, Arc::new(tools.clone()));
        let mut request = fixture.request((turn != 0).then_some("provider-original"));
        request.dynamic_tools = &tools;
        let mut dispatches = 0;
        let result = fixture
            .host
            .run_turn(
                &fixture.session,
                request,
                &mut || {
                    dispatches += 1;
                    Ok(())
                },
                &mut |_| {},
            )
            .unwrap();
        assert_eq!(
            result.provider_session_id.as_deref(),
            Some("provider-original")
        );
        assert_eq!(dispatches, 1);
        let current = Arc::clone(&fixture.host.servers.lock().unwrap()[&fixture.session]);
        let current_bridge = fixture.host.ensure_bridge(&fixture.session).unwrap();
        if let Some(original) = &server {
            assert!(Arc::ptr_eq(original, &current));
            assert!(Arc::ptr_eq(bridge.as_ref().unwrap(), &current_bridge));
        } else {
            server = Some(current);
            bridge = Some(current_bridge);
        }
    }
    let requests = fixture.requests();
    for (method, expected) in [
        ("initialize", 1),
        ("session/new", 1),
        ("session/load", 0),
        ("session/resume", 0),
        ("session/prompt", 3),
    ] {
        assert_eq!(
            requests
                .iter()
                .filter(|request| request["method"] == method)
                .count(),
            expected,
            "{method}"
        );
    }
    let calls = observed.lock().unwrap();
    assert_eq!(calls.len(), 3);
    for (index, (turn, arguments)) in calls.iter().enumerate() {
        assert_eq!(*turn, index);
        assert_eq!(arguments["providerSessionId"], "provider-original");
    }
}

#[test]
fn cold_turn_restore_or_binding_failure_releases_its_bridge_before_original_identity_retry() {
    for restore in ["load", "resume"] {
        for reject_restore in [true, false] {
            let fixture = Fixture::new(restore);
            let recycled = fixture.recycle();
            let failed_bridge = if reject_restore {
                std::fs::write(fixture.root.path().join("restore.fail"), "fail").unwrap();
                let error = fixture
                    .host
                    .open_turn_session(
                        &fixture.session,
                        &fixture.request(Some("provider-original")),
                        &mut |_, _| Ok(()),
                    )
                    .err()
                    .unwrap();
                assert!(error.as_error().to_string().contains("restore rejected"));
                std::fs::remove_file(fixture.root.path().join("restore.fail")).unwrap();
                None
            } else {
                let (server, bridge) = fixture.fail_binding(Some("provider-original"));
                assert!(server.process.is_settled());
                assert!(bridge.has_received_close());
                Some(bridge)
            };
            fixture.assert_no_prompt();
            assert!(
                !fixture
                    .host
                    .servers
                    .lock()
                    .unwrap()
                    .contains_key(&fixture.session)
            );
            assert!(
                fixture
                    .host
                    .cached_bridge_for_test(&fixture.session)
                    .is_none()
            );
            assert_eq!(
                fixture.host.sessions.lock().unwrap()[&fixture.session].provider_session_id,
                "provider-original"
            );
            let restored = fixture.successful_turn(Some("provider-original"));
            assert!(!Arc::ptr_eq(&recycled, &restored));
            if let Some(failed) = failed_bridge {
                assert!(!Arc::ptr_eq(&failed, &restored));
            }
            assert!(
                fixture
                    .requests()
                    .iter()
                    .all(|r| r["method"] != "session/new")
            );
        }
    }
}

#[test]
fn failed_first_acquisition_releases_its_bridge_and_success_dispatches_once() {
    let fixture = Fixture::new("load");
    let (server, bridge) = fixture.fail_binding(None);
    assert!(server.process.is_settled());
    assert!(bridge.has_received_close());
    assert!(fixture.host.servers.lock().unwrap().is_empty());
    assert!(
        fixture
            .host
            .cached_bridge_for_test(&fixture.session)
            .is_none()
    );
    assert!(fixture.host.sessions.lock().unwrap().is_empty());
    fixture.assert_no_prompt();
    let restored = fixture.successful_turn(None);
    assert!(!Arc::ptr_eq(&bridge, &restored));
}

#[test]
fn incomplete_acquisition_compensation_keeps_the_exact_owner_and_bridge_until_retry() {
    let fixture = Fixture::new("load");
    fixture.recycle();
    std::fs::write(fixture.root.path().join("close.hold"), "hold").unwrap();
    let (server, bridge) = fixture.fail_binding(Some("provider-original"));
    assert!(!server.process.is_settled());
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
    assert_eq!(fixture.owners.unsettled_count().unwrap(), 1);
    fixture.assert_no_prompt();
    let starts = fixture
        .requests()
        .iter()
        .filter(|r| r["method"] == "initialize")
        .count();
    assert!(
        fixture
            .host
            .acquire_session_server(
                &fixture.session,
                "",
                agents::AgentPermissionMode::RequestApproval
            )
            .is_err()
    );
    assert_eq!(
        fixture
            .requests()
            .iter()
            .filter(|r| r["method"] == "initialize")
            .count(),
        starts
    );
    server
        .write(json!({"jsonrpc":"2.0","method":"test/release"}))
        .unwrap();
    server.process.request_normal_close().unwrap();
    let restored = fixture.successful_turn(Some("provider-original"));
    assert!(!Arc::ptr_eq(&bridge, &restored));
}

#[test]
fn late_acquisition_revocation_keeps_replacement_and_peer_bridges() {
    let fixture = Fixture::new("load");
    let (_, original, _) = fixture
        .host
        .open_turn_session(
            &fixture.session,
            &fixture.request(Some("provider-original")),
            &mut |_, _| Ok(()),
        )
        .unwrap();
    let peer = format!("{}:peer", fixture.session);
    let peer_server = fixture
        .host
        .ensure_session_server(&peer, "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let peer_bridge = fixture.host.ensure_bridge(&peer).unwrap();
    original.process.request_normal_close().unwrap();
    let (replacement, _) = fixture
        .host
        .acquire_session_server(
            &fixture.session,
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let replacement_bridge = fixture.host.ensure_bridge(&fixture.session).unwrap();
    fixture
        .host
        .revoke_acquisition_indexes(&fixture.session, &original, true, None)
        .unwrap();
    assert!(Arc::ptr_eq(
        &fixture.host.servers.lock().unwrap()[&fixture.session],
        &replacement
    ));
    assert!(Arc::ptr_eq(
        &fixture
            .host
            .cached_bridge_for_test(&fixture.session)
            .unwrap(),
        &replacement_bridge
    ));
    assert!(Arc::ptr_eq(
        &fixture.host.cached_bridge_for_test(&peer).unwrap(),
        &peer_bridge
    ));
    assert!(peer_server.is_alive());
    assert!(!replacement_bridge.has_received_close());
    assert!(!peer_bridge.has_received_close());
}
