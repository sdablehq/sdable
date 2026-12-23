#![cfg(test)]
use super::*;

#[test]
fn normal_close_receives_session_bridge_before_reporting_instance_complete() {
    let (_directory, config) = fixture();
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    let server = host
        .ensure_session_server(
            "bridge-owner",
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let bridge = host.ensure_bridge("bridge-owner").unwrap();
    let mut client = std::net::TcpStream::connect(&bridge.endpoint).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    writeln!(
        client,
        "{}",
        json!({"token":bridge.token,"id":"close-probe","list":true})
    )
    .unwrap();
    let mut reader = BufReader::new(client);
    let mut response = String::new();
    assert!(reader.read_line(&mut response).unwrap() > 0);
    assert_eq!(
        serde_json::from_str::<Value>(&response).unwrap()["id"],
        "close-probe"
    );
    server.process.request_normal_close().unwrap();
    assert!(server.process.is_settled());
    assert!(
        bridge.has_received_close(),
        "process completion must receive this bridge's listener and client work even while its Arc remains cached"
    );
    response.clear();
    match reader.read_line(&mut response) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted
            ) => {}
        result => panic!("original bridge connection did not close: {result:?}"),
    }
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

fn fixture() -> (tempfile::TempDir, AcpLaunchConfig) {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("peer.mjs");
    std::fs::write(&script, r#"
import { createInterface } from 'node:readline';
import { writeFileSync, appendFileSync } from 'node:fs';
let closes = 0;
const lines = createInterface({input: process.stdin});
const send = (id,result,error) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
lines.on('line',line => {
 const r=JSON.parse(line);
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{sessionCapabilities:{close:{}}}});
 else if(r.method==='session/close') {
  appendFileSync('closes.log',r.params.sessionId+'\n');
  if(++closes===1) send(r.id,undefined,{code:-32000,message:'close refused'});
  else send(r.id,{});
 }
});
lines.on('close',()=>{writeFileSync('eof','observed'); setTimeout(()=>process.exit(0),120);});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "fixture",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        Path::new("node"),
        &directory.path().join("unused.mjs"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    (directory, config)
}

#[test]
fn retired_server_gets_eof_only_after_last_user_and_owner_survives_invalidation() {
    let (directory, config) = fixture();
    let supervisor = AgentRuntimeSupervisor::default();
    let host = Arc::new(AcpHost::start_owned(config, Arc::clone(&supervisor.owners)).unwrap());
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    supervisor
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), Arc::clone(&host));
    drop(host);
    supervisor.invalidate("opencode", || {});
    assert!(!directory.path().join("eof").exists());
    assert_eq!(supervisor.owners.unsettled_count().unwrap(), 1);
    drop(server);
    let deadline = Instant::now() + Duration::from_secs(2);
    while !directory.path().join("eof").exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(directory.path().join("eof").exists());
    supervisor.owners.shutdown(Duration::from_secs(2)).unwrap();
    assert_eq!(supervisor.owners.unsettled_count().unwrap(), 0);
}

#[test]
fn first_close_reports_a_slow_cooperative_connection_then_reaps_it_on_retry() {
    let (directory, config) = fixture();
    let controller = SessionController::default();
    let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap();
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    controller.begin_exit().unwrap();
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    let first = controller
        .request_close_agent_connections(Duration::from_millis(15))
        .unwrap();
    assert_eq!(first.pending.len(), 1);
    assert!(first.pending[0].contains("fixture ACP connection"));
    assert!(directory.path().join("eof").is_file());
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    let interrupted = server
        .write(json!({
            "jsonrpc": "2.0", "id": 999, "method": "initialize", "params": {}
        }))
        .unwrap_err();
    assert!(crate::control_plane::resource_closing::ResourceClosing::in_input(&interrupted));
    let retry = controller
        .request_close_agent_connections(Duration::from_secs(1))
        .unwrap();
    assert!(retry.pending.is_empty());
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn force_close_only_after_explicit_owner_call_reaps_eof_refuser() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("refuser.mjs");
    std::fs::write(
        &script,
        "import { createInterface } from 'node:readline'; const lines=createInterface({input:process.stdin}); lines.on('line',line=>{const r=JSON.parse(line); if(r.method==='initialize') process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{}}})+'\\n');}); setInterval(()=>{},1000);",
    )
    .unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "fixture",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        Path::new("node"),
        &directory.path().join("unused.mjs"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    let controller = SessionController::default();
    let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap();
    let _server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    controller.begin_exit().unwrap();
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    let normal = controller
        .request_close_agent_connections(Duration::from_millis(20))
        .unwrap();
    assert_eq!(normal.pending.len(), 1);
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    let forced = controller
        .force_close_agent_connections(Duration::from_secs(2))
        .unwrap();
    assert!(forced.pending.is_empty());
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}

#[test]
fn rejected_session_close_keeps_registration_and_acknowledged_retry_does_not_drop_process() {
    let (directory, config) = fixture();
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    host.ensure_session_server("session", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    host.sessions.lock().unwrap().insert(
        "session".into(),
        AcpSessionRecord {
            cwd: PathBuf::new(),
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            writable_roots: Vec::new(),
            provider_session_id: "provider".into(),
            mcp_launcher: None,
            projection_digest: None,
            material_receipt: Default::default(),
        },
    );
    assert!(
        host.close_session("session")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("close refused")
    );
    assert!(host.sessions.lock().unwrap().contains_key("session"));
    host.close_session("session").unwrap();
    assert!(host.sessions.lock().unwrap().is_empty());
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert_eq!(
        std::fs::read_to_string(directory.path().join("closes.log"))
            .unwrap()
            .lines()
            .count(),
        2,
        "acknowledged release is not repeated by the process registry"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn terminal_session_stop_reaps_only_its_dedicated_connection() {
    let (_directory, config) = fixture();
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    let bootstrap = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let peer = host
        .ensure_session_server("peer", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    host.ensure_session_server("terminal", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 3);
    host.stop_session_runtime("terminal").unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 2);
    assert!(bootstrap.is_alive());
    assert!(peer.is_alive());
    assert!(
        !host
            .servers
            .lock()
            .unwrap()
            .keys()
            .any(|key| key == "terminal")
    );
    host.stop_session_runtime("terminal").unwrap();
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn connection_registration_obeys_fence_before_and_after_preparation() {
    let (_directory, config) = fixture();
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    let first = host
        .ensure_session_server("first", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    owners.fence().unwrap();
    assert!(
        host.ensure_session_server("late", "", agents::AgentPermissionMode::RequestApproval)
            .is_err()
    );
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    assert!(first.is_alive());
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(
        host.ensure_session_server(
            "after-close",
            "",
            agents::AgentPermissionMode::RequestApproval
        )
        .is_err()
    );
    owners.resume_admission();
    host.ensure_session_server(
        "after-release",
        "",
        agents::AgentPermissionMode::RequestApproval,
    )
    .unwrap();
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn another_host_cannot_spawn_a_writer_while_the_original_session_owner_is_live() {
    let (_directory, config) = fixture();
    let owners = Arc::new(AcpProcessOwners::default());
    let first = AcpHost::start_owned(config.clone(), Arc::clone(&owners)).unwrap();
    let owner = first
        .ensure_session_server("bound", "a", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let replacement = AcpHost::start_owned(config, Arc::clone(&owners)).unwrap();
    let error = replacement
        .ensure_session_server("bound", "b", agents::AgentPermissionMode::RequestApproval)
        .err()
        .unwrap();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("original Session writer")
    );
    assert!(owner.is_alive());
    assert!(replacement.servers.lock().unwrap().is_empty());
    owner.process.request_normal_close().unwrap();
    replacement
        .ensure_session_server("bound", "b", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn no_active_turn_uses_automatic_exit_cleanup_for_owned_connection() {
    let (directory, config) = fixture();
    let controller = SessionController::default();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), host);
    controller.fence_connections().unwrap();
    assert_eq!(controller.active_turn_count(), 0);
    let exit = crate::control_plane::exit::ExitCoordinator::default();
    assert_eq!(
        exit.review_exit().unwrap().1,
        crate::control_plane::exit::ExitDecision::Cleanup
    );
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    assert!(server.is_alive());
    assert!(!directory.path().join("eof").exists());
    controller
        .close_agent_connections(Duration::from_secs(2))
        .unwrap();
    assert_eq!(controller.connection_work_count().unwrap(), 0);
    assert!(directory.path().join("eof").exists());
}

#[test]
fn an_empty_process_group_does_not_hide_an_index_commit_failure() {
    let controller = SessionController::default();
    thread::scope(|scope| {
        let map = &controller.runtime.acp;
        assert!(
            scope
                .spawn(move || {
                    let _held = map.lock().unwrap();
                    panic!("index-tail fixture");
                })
                .join()
                .is_err()
        );
    });
    let error = controller
        .close_session_runtimes(&["historical-unbound".into()], None, Instant::now(), None)
        .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("ACP host map lock poisoned")
    );
}
