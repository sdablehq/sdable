#![cfg(test)]
use super::*;
use crate::agent_runtime::*;
use connection_capabilities::{CapabilityStatus, ConnectionCapability as C};
use std::os::unix::fs::PermissionsExt;

struct Fixture {
    root: tempfile::TempDir,
    executable: PathBuf,
    controller: Arc<SessionController>,
    host: Arc<AcpHost>,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let executable = root.path().join("runtime.sh");
        std::fs::write(
            &executable,
            format!(
                r#"#!/bin/sh
printf 'probe\n' >> '{0}/probes'
if [ -f '{0}/fail' ]; then
  printf 'multi_agent true\nmulti_agent_v2 true\n'
else
  printf 'multi_agent false\nmulti_agent_v2 false\n'
fi
"#,
                root.path().display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
        let script = root.path().join("acp.mjs");
        std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r = JSON.parse(line), reply = result => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\n');
 if(r.method==='initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{loadSession:true}});
 else if(r.method==='session/new') reply({sessionId:'provider',configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'agent',name:'Agent'}]}]});
 else if(r.method==='session/set_config_option') reply({configOptions:[{id:r.params.configId,category:'mode',type:'select',currentValue:r.params.value,options:[{value:r.params.value,name:'Selected'}]}]});
 else if(r.id != null) reply({});
});
"#).unwrap();
        let mut config = codex_acp_launch_config(
            Path::new("node"),
            &script,
            &executable,
            &root.path().join("unused.mjs"),
            None,
        );
        config.program = "node".into();
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_path_buf();
        let controller = Arc::new(SessionController::default());
        let host =
            Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("codex".into(), Arc::clone(&host));
        Self {
            root,
            executable,
            controller,
            host,
        }
    }

    fn server(&self, session: &str) -> Arc<AcpServer> {
        self.host
            .ensure_session_server(session, "", agents::AgentPermissionMode::default())
            .unwrap()
    }

    fn matrix(&self, session: &str) -> connection_capabilities::ConnectionCapabilitySnapshot {
        let instance = self.host.servers.lock().unwrap()[session]
            .process
            .instance_id
            .clone();
        self.controller
            .connection_capabilities("codex")
            .unwrap()
            .into_iter()
            .find(|snapshot| snapshot.session_id == session && snapshot.instance_id == instance)
            .unwrap()
    }

    fn check(&self) -> Result<(), ErrorInput> {
        self.controller
            .require_initialized_delegation("codex", &self.executable)
    }

    fn open(&self, key: &str) -> Result<(AcpSessionRecord, Arc<AcpServer>, bool), ErrorInput> {
        let (_sender, cancel) = mpsc::channel();
        self.host.open_turn_session(
            key,
            &AgentTurnRequest {
                image_offsets: &[],
                cwd: self.root.path(),
                prompt: "probe",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: None,
                elicitation_handler: None,
                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            &mut |_, _| Ok(()),
        )
    }

    fn flag(&self, name: &str) {
        std::fs::write(self.root.path().join(name), "").unwrap();
    }
}

#[test]
fn initialized_isolation_is_shared_by_sessions_and_replacements() {
    let fixture = Fixture::new();
    assert!(fixture.check().is_err());
    let server = fixture.server("parent");
    fixture.check().unwrap();
    fixture.flag("fail");
    let other = fixture.server("other");
    fixture.check().unwrap();
    assert!(Arc::ptr_eq(
        &server.initialized_capabilities,
        &other.initialized_capabilities
    ));
    assert!(
        fixture
            .matrix("other")
            .capabilities
            .supports(C::ManagedDelegation)
    );
    assert!(
        fixture
            .controller
            .require_initialized_delegation("codex", Path::new("/bin/true"))
            .is_err()
    );
    server.process.request_normal_close().unwrap();
    fixture.host.servers.lock().unwrap().remove("parent");
    let replacement = fixture.server("parent");
    assert!(Arc::ptr_eq(
        &server.initialized_capabilities,
        &replacement.initialized_capabilities
    ));
    assert_eq!(
        std::fs::read_to_string(fixture.root.path().join("probes")).unwrap(),
        "probe\n"
    );
}

#[test]
fn delegated_prompt_rejects_the_initialized_failure_before_opening_session() {
    let fixture = Fixture::new();
    let mut store = SessionStore::default();
    let mut session = store
        .open_global_session(
            &ProjectId::from("delegation-probe".to_owned()),
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "child".into(),
        )
        .unwrap();
    session.parent_session_id = Some(SessionId::from("parent".to_owned()));
    let role = capabilities::for_session(&session);
    let key = "delegated-probe-child";
    let surface = Arc::new(capabilities::TurnSurface::assemble(
        &role,
        &sdable_core::session::TurnId::from("probe-turn".to_owned()),
        [],
        capabilities::execution_boundary(fixture.root.path(), &[]),
        agents::AgentPermissionMode::default(),
    ));
    mcp_registry::publish_surface_with_delivery(key, Some(surface), Arc::new(vec![]), None, None);
    fixture.flag("fail");
    let error = fixture
        .open(key)
        .err()
        .expect("child must fail before session/new");
    assert!(error.as_error().to_string().contains("does not confirm"));
    assert!(fixture.host.sessions.lock().unwrap().is_empty());
    std::fs::remove_file(fixture.root.path().join("fail")).unwrap();
    let error = fixture
        .open(key)
        .err()
        .expect("failed capability is frozen");
    assert!(error.as_error().to_string().contains("does not confirm"));
    mcp_registry::clear(key);
}

#[test]
fn root_prompt_keeps_other_capabilities_when_optional_isolation_fails() {
    let fixture = Fixture::new();
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("root-probe".to_owned()),
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "root".into(),
        )
        .unwrap();
    let role = capabilities::for_session(&session);
    let key = "delegation-probe-root";
    let surface = Arc::new(capabilities::TurnSurface::assemble(
        &role,
        &sdable_core::session::TurnId::from("probe-root-turn".to_owned()),
        [],
        capabilities::execution_boundary(fixture.root.path(), &[]),
        agents::AgentPermissionMode::default(),
    ));
    mcp_registry::publish_surface_with_delivery(key, Some(surface), Arc::new(vec![]), None, None);
    fixture.flag("fail");
    fixture.open(key).unwrap();
    let matrix = fixture.matrix(key).capabilities;
    assert_eq!(
        matrix.facts[&C::ManagedDelegation].status,
        CapabilityStatus::Failed
    );
    assert!(matrix.supports(C::SessionRestore));
    assert!(fixture.host.sessions.lock().unwrap().contains_key(key));
    mcp_registry::clear(key);
}
