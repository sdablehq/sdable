#![cfg(test)]
use super::super::acp_process::IdleCloseState;
use super::*;

fn fixture() -> (tempfile::TempDir, AcpHost) {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("idle-peer.mjs");
    std::fs::write(&script, r#"
import { createInterface } from 'node:readline';
import { appendFileSync } from 'node:fs';
let closes=0;
const input=createInterface({input:process.stdin});
const send=(id,result,error)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
input.on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
 if(r.method==='session/close') {
  appendFileSync('close.log',r.params.sessionId+'\n');
  if(++closes===1) send(r.id,undefined,{code:-32000,message:'idle close refused'});
  else send(r.id,{});
 }
});
input.on('close',()=>process.exit(0));
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "idle fixture",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        Path::new("node"),
        &directory.path().join("unused"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    let host = AcpHost::start(config).unwrap();
    (directory, host)
}

fn bind(host: &AcpHost, id: &str) -> Arc<AcpServer> {
    let server = host
        .ensure_session_server(id, "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    host.sessions.lock().unwrap().insert(
        id.into(),
        AcpSessionRecord {
            cwd: host.config.current_dir.clone(),
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            writable_roots: vec![],
            provider_session_id: format!("provider-{id}"),
            mcp_launcher: None,
            projection_digest: None,
            material_receipt: Default::default(),
        },
    );
    server
        .process
        .register_provider_session(&format!("provider-{id}"))
        .unwrap();
    server
}

fn wait_state(host: &AcpHost, session: &str, instance: &str, failed: bool) -> IdleCloseState {
    let state = host
        .wait_idle_close(session, instance, Instant::now() + Duration::from_secs(3))
        .unwrap();
    assert!(
        (failed && matches!(state, IdleCloseState::Failed(_)))
            || (!failed && matches!(state, IdleCloseState::ResourcesReleased)),
        "idle close did not reach expected state: {state:?}"
    );
    state
}

#[test]
fn pending_native_permission_retains_the_original_idle_owner_without_answering() {
    let (directory, host) = fixture();
    let server = bind(&host, "idle");
    let (send, receive) = mpsc::channel();
    let (failures, _) = mpsc::channel();
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    let route = super::super::acp_permission::AcpPermissionRoute::new(
        Arc::new(move |_, respond| {
            send.send(respond).unwrap();
            let flag = Arc::clone(&flag);
            Ok(Box::new(move || flag.store(true, Ordering::Release)))
        }),
        failures,
        None,
    );
    server
        .permission_handlers
        .lock()
        .unwrap()
        .insert("provider-idle".into(), route.clone());
    server.permissions.dispatch(
        &json!({
            "jsonrpc":"2.0", "id":91, "method":"session/request_permission", "params":{
                "sessionId":"provider-idle", "toolCall":{"toolCallId":"pending-native"},
                "options":[{"optionId":"original-choice", "name":"Allow once", "kind":"allow_once"}]
            }
        }),
        Some(route),
        AcpProviderId::OpenCode,
        false,
        &server.connection_capabilities,
    );
    let respond = receive.recv().unwrap();
    let snapshot = host.session_runtime_snapshot("idle").unwrap().unwrap();
    assert!(snapshot.native_permission_route_active);
    assert!(
        host.begin_idle_close("idle", &snapshot.instance_id, Instant::now())
            .is_err()
    );
    assert!(!cancelled.load(Ordering::Acquire));
    assert!(server.process.accepts_work());
    assert!(!directory.path().join("close.log").exists());
    respond(agents::AgentPermissionResponse::Selected {
        option_id: "original-choice".into(),
    })
    .unwrap();
    server
        .permission_handlers
        .lock()
        .unwrap()
        .remove("provider-idle");
    host.begin_idle_close("idle", &snapshot.instance_id, Instant::now())
        .unwrap();
    wait_state(&host, "idle", &snapshot.instance_id, true);
    host.retry_idle_close("idle", &snapshot.instance_id)
        .unwrap();
    wait_state(&host, "idle", &snapshot.instance_id, false);
    host.complete_idle_close("idle", &snapshot.instance_id, || Ok(()))
        .unwrap();
    assert!(!cancelled.load(Ordering::Acquire));
    assert!(!host.servers.lock().unwrap().contains_key("idle"));
}

#[test]
fn missing_binding_or_restore_contract_retains_running_connection() {
    let (_directory, host) = fixture();
    let server = host
        .ensure_session_server("unbound", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let snapshot = host.session_runtime_snapshot("unbound").unwrap().unwrap();
    assert!(!snapshot.safe_normal_close);
    assert!(
        host.begin_idle_close("unbound", &snapshot.instance_id, Instant::now())
            .is_err()
    );
    assert!(server.is_alive() && server.process.accepts_work());
    host.owners.shutdown(Duration::from_secs(3)).unwrap();
}

#[test]
fn app_exit_joins_idle_failure_without_repeating_notification() {
    let (directory, host) = fixture();
    let server = bind(&host, "idle");
    let instance = server.process.instance_id.clone();
    host.begin_idle_close("idle", &instance, Instant::now())
        .unwrap();
    let first = wait_state(&host, "idle", &instance, true);
    let IdleCloseState::Failed(first) = first else {
        unreachable!()
    };
    assert!(host.owners.request_close(Duration::ZERO).is_err());
    let observed = host.observe_idle_close("idle", &instance).unwrap();
    assert!(
        matches!(observed, IdleCloseState::Failed(ref error) if error.error_id() == first.error_id())
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("close.log"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    host.retry_idle_close("idle", &instance).unwrap();
    wait_state(&host, "idle", &instance, false);
    host.complete_idle_close("idle", &instance, || Ok(()))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(directory.path().join("close.log"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    host.owners.shutdown(Duration::from_secs(3)).unwrap();
}

#[test]
fn negotiated_restore_does_not_authorize_unknown_custom_normal_close() {
    let (_directory, mut host) = fixture();
    host.config.provider = AcpProviderId::Custom;
    let server = bind(&host, "custom");
    let snapshot = host.session_runtime_snapshot("custom").unwrap().unwrap();
    assert!(snapshot.restore.is_some());
    assert!(!snapshot.safe_normal_close);
    assert!(
        snapshot
            .idle_retention_reason
            .unwrap()
            .contains("Custom Provider")
    );
    assert!(
        host.begin_idle_close("custom", &snapshot.instance_id, Instant::now())
            .is_err()
    );
    assert!(server.is_alive() && server.process.accepts_work());
    assert!(host.owners.shutdown(Duration::from_secs(3)).is_err());
    host.owners.shutdown(Duration::from_secs(3)).unwrap();
}
