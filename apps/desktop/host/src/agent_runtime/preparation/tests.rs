#![cfg(test)]
use super::*;

#[test]
fn session_transport_keeps_preparation_reusable_after_discovery_exits() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("initialize.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='session/new')process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{sessionId:'same-provider',configOptions:[]}})+'\n');
 if(r.method==='session/prompt')process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}})+'\n');
 if(r.method==='initialize')process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'OpenCode'},agentCapabilities:{}}})+'\n');
});
"#).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "preparation fixture",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &script,
        &root.path().join("unused.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    let controller = SessionController::new();
    let host = Arc::new(AcpHost::start(config).unwrap());
    let discovery = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), host.clone());
    let prepared = PreparedAgentConnection {
        host: Arc::downgrade(&host),
        sdk: None,
        transport: None,
        generation: 0,
    };
    let session = host
        .ensure_session_server("session", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    session
        .request("session/new", serde_json::json!({}))
        .unwrap();
    session
        .configure_session("same-provider", "", None, None)
        .unwrap();
    discovery.process.request_normal_close().unwrap();
    host.servers.lock().unwrap().remove("");
    assert!(!discovery.is_alive());
    assert!(controller.preparation_is_live("opencode", &prepared));
    assert_eq!(
        session
            .request(
                "session/prompt",
                serde_json::json!({"sessionId":"same-provider", "prompt":[]})
            )
            .unwrap()["stopReason"],
        "end_turn"
    );
    let mut stale = prepared.clone();
    stale.generation += 1;
    assert!(!controller.preparation_is_live("opencode", &stale));
    assert!(controller.prepared_host_is_live("opencode", &prepared));
    session.process.request_normal_close().unwrap();
    assert!(!controller.prepared_host_is_live("opencode", &prepared));
    assert!(!controller.preparation_is_live("opencode", &prepared));
    controller.runtime.acp.lock().unwrap().remove("opencode");
    assert!(!controller.prepared_host_is_live("opencode", &prepared));
    assert!(!controller.preparation_is_live("opencode", &prepared));
}

fn probe_fixture(behavior: &str) -> (tempfile::TempDir, AcpLaunchConfig) {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("probe.mjs");
    std::fs::write(
        &script,
        format!(
            r#"
import {{createInterface}} from 'node:readline';
const lines = createInterface({{input: process.stdin}});
lines.on('line', line => {{
 const request = JSON.parse(line);
 if (request.method === 'initialize') process.stdout.write(JSON.stringify({{
   jsonrpc:'2.0', id:request.id,
   result:{{protocolVersion:1, agentInfo:{{name:'OpenCode'}},
     agentCapabilities:{{sessionCapabilities:{{close:{{}}}}}}}}
 }}) + '\n');
}});
lines.on('close', () => {{ if ('{behavior}' === 'exit') process.exit(0); }});
if ('{behavior}' === 'refuse') setInterval(() => {{}}, 1000);
"#
        ),
    )
    .unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "probe fixture",
        AcpProviderId::OpenCode,
        None,
        &script,
        &root.path().join("unused.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config.current_dir = root.path().to_path_buf();
    config.mcp_launcher = None;
    (root, config)
}

fn probe_connection(
    controller: &SessionController,
    host: &Arc<AcpHost>,
    created: bool,
) -> (Arc<AcpServer>, PreparedAgentConnection) {
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    if created {
        host.set_probe_transport_generation(Some(0)).unwrap();
    }
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), Arc::clone(host));
    (
        Arc::clone(&server),
        PreparedAgentConnection {
            host: Arc::downgrade(host),
            sdk: None,
            transport: created.then(|| Arc::downgrade(&server)),
            generation: 0,
        },
    )
}

fn close_all(controller: &SessionController) {
    let _ = controller.begin_exit();
    let _ = controller.force_close_agent_connections(Duration::from_secs(2));
}

#[test]
fn joined_preparation_round_only_borrows_the_existing_transport() {
    let owned = PreparedAgentConnection {
        host: Weak::<AcpHost>::new(),
        sdk: None,
        transport: Some(Weak::<AcpServer>::new()),
        generation: 0,
    };
    assert!(owned.owns_transport());
    assert!(!owned.into_borrowed().owns_transport());
}

#[test]
fn owned_probe_release_settles_a_transport_left_by_a_failed_preparation() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, _prepared) = probe_connection(&controller, &host, true);
    drop(host);
    assert!(
        controller
            .release_owned_probe_transport("opencode", Instant::now() + Duration::from_secs(2))
            .unwrap(),
        "the failure path must release the transport it can no longer identify by connection"
    );
    assert!(server.process.is_settled());
    assert_eq!(
        controller
            .with_idle_connector("opencode", || Ok(7))
            .unwrap(),
        7
    );
    close_all(&controller);
}

#[test]
fn business_takeover_keeps_the_connection_after_probe_release() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (probe, prepared) = probe_connection(&controller, &host, true);
    let business = controller
        .ensure_business_transport("opencode", &prepared)
        .unwrap();
    assert!(
        controller.preparation_is_live("opencode", &business),
        "business preparation must own a live transport"
    );
    assert!(
        !controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap(),
        "the probe no longer owns the transport after business takeover"
    );
    assert!(
        probe.is_alive(),
        "the connection reported by business preparation must survive probe cleanup"
    );
    assert!(
        !controller
            .release_owned_probe_transport("opencode", Instant::now() + Duration::from_secs(2))
            .unwrap(),
        "the failure-path cleanup must also respect business ownership"
    );
    assert!(probe.is_alive());
    drop(host);
    close_all(&controller);
}

#[test]
fn business_preparation_after_probe_release_establishes_a_new_live_transport() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (probe, prepared) = probe_connection(&controller, &host, true);
    let probe_instance = probe.process.instance_id.clone();
    assert!(
        controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap()
    );
    let business = controller
        .ensure_business_transport("opencode", &prepared)
        .unwrap();
    assert!(controller.preparation_is_live("opencode", &business));
    assert!(!probe.is_alive());
    let current = host.servers.lock().unwrap()[""].process.instance_id.clone();
    assert_ne!(current, probe_instance);
    drop(host);
    close_all(&controller);
}

#[test]
fn probe_release_closes_owned_transport_and_unblocks_connector_publication() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, prepared) = probe_connection(&controller, &host, true);
    drop(host);
    assert!(
        controller
            .with_idle_connector("opencode", || Ok(()))
            .is_err(),
        "a live adapter probe transport occupies the connector artifact"
    );
    assert!(
        controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap()
    );
    assert!(!server.is_alive());
    assert!(server.process.is_settled());
    assert!(
        controller.preparation_is_current("opencode", &prepared),
        "the prepared Host inputs remain reusable"
    );
    assert!(
        !controller.preparation_is_live("opencode", &prepared),
        "a released probe transport is no longer a live connection"
    );
    assert_eq!(
        controller
            .with_idle_connector("opencode", || Ok(7))
            .unwrap(),
        7
    );
    close_all(&controller);
}

#[test]
fn borrowed_business_connection_is_not_closed_by_probe_release() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, prepared) = probe_connection(&controller, &host, false);
    drop(host);
    assert!(
        !controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap()
    );
    assert!(
        server.is_alive(),
        "a borrowed transport belongs to its owner"
    );
    assert!(
        controller
            .with_idle_connector("opencode", || Ok(()))
            .is_err()
    );
    close_all(&controller);
}

#[test]
fn unreleased_probe_transport_keeps_owner_and_fails_with_resource_identity() {
    let (_root, config) = probe_fixture("refuse");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, prepared) = probe_connection(&controller, &host, true);
    let instance = server.process.instance_id.clone();
    let pid = server.process.pid();
    drop(host);
    let error = controller
        .release_probe_transport(
            "opencode",
            &prepared,
            Instant::now() + Duration::from_millis(200),
        )
        .unwrap_err();
    let detail = error.as_error().to_string();
    assert!(detail.contains("probe transport"), "{detail}");
    assert!(detail.contains(&instance), "{detail}");
    assert!(detail.contains(&pid.to_string()), "{detail}");
    assert!(
        !server.process.is_settled(),
        "unconfirmed release must retain the owner"
    );
    assert!(
        controller
            .with_idle_connector("opencode", || Ok(()))
            .is_err(),
        "cleanup failure must not be reported as released"
    );
    close_all(&controller);
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}

#[test]
fn stale_probe_release_does_not_close_the_current_transport() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, prepared) = probe_connection(&controller, &host, true);
    controller
        .runtime
        .preparation_generations
        .lock()
        .unwrap()
        .insert("opencode".into(), 1);
    drop(host);
    assert!(
        !controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap(),
        "an old probe result releases nothing"
    );
    assert!(
        server.is_alive(),
        "an old probe result cannot retire the current connection"
    );
    close_all(&controller);
}

#[test]
fn probe_release_keeps_an_active_session_transport() {
    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (probe, prepared) = probe_connection(&controller, &host, true);
    let session = host
        .ensure_session_server("session", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    drop(host);
    assert!(
        controller
            .release_probe_transport(
                "opencode",
                &prepared,
                Instant::now() + Duration::from_secs(2)
            )
            .unwrap()
    );
    assert!(!probe.is_alive());
    assert!(
        session.is_alive(),
        "the shared business connection remains with its original owner"
    );
    session.process.request_normal_close().unwrap();
    assert_eq!(
        controller
            .with_idle_connector("opencode", || Ok(9))
            .unwrap(),
        9
    );
    close_all(&controller);
}

#[test]
fn connector_occupancy_reports_the_probe_borrow_then_idle() {
    use crate::agent_runtime::ConnectorOccupancy;

    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, _prepared) = probe_connection(&controller, &host, true);
    drop(host);
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Probe
    );
    let in_flight = controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .get("opencode")
        .cloned()
        .unwrap();
    assert!(matches!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::InUse(_)
    ));
    drop(in_flight);
    assert!(
        controller
            .release_owned_probe_transport("opencode", Instant::now() + Duration::from_secs(2))
            .unwrap()
    );
    assert!(!server.is_alive());
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Idle
    );
    close_all(&controller);
}

#[test]
fn adapter_only_transport_is_releasable_without_a_probe_owner() {
    use crate::agent_runtime::ConnectorOccupancy;

    let (_root, config) = probe_fixture("exit");
    let controller = SessionController::new();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let (server, _prepared) = probe_connection(&controller, &host, false);
    drop(host);
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Probe
    );
    assert!(
        controller
            .release_adapter_transport("opencode", Instant::now() + Duration::from_secs(2))
            .unwrap()
    );
    assert!(!server.is_alive());
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Idle
    );
    close_all(&controller);
}

#[test]
fn interactive_login_holding_the_installed_connector_blocks_maintenance() {
    use crate::agent_runtime::ConnectorOccupancy;

    let controller = Arc::new(SessionController::new());
    assert!(
        controller
            .begin_interactive_login("opencode", false)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Idle
    );
    let login = controller
        .begin_interactive_login("opencode", true)
        .unwrap();
    assert!(matches!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::InUse(_)
    ));
    drop(login);
    assert_eq!(
        controller.connector_occupancy("opencode").unwrap(),
        ConnectorOccupancy::Idle
    );
}
