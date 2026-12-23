#![cfg(test)]
use super::*;
use crate::agent_runtime::connection_capabilities::{
    CapabilityStatus, ConnectionCapability as C, ConnectionCapabilitySnapshot,
};

struct DiscoveryFixture {
    root: tempfile::TempDir,
    custom: agents::CustomAgentDefinition,
    entry: agents::AgentMetadataEntry,
}

impl DiscoveryFixture {
    fn new(mode: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("catalog.mjs");
        std::fs::write(&script, r#"
import {writeFileSync,existsSync,appendFileSync,watch} from 'node:fs';
import {createInterface} from 'node:readline';
const root=process.env.FIXTURE_ROOT, mode=process.env.FIXTURE_MODE;
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
const fail=(id,message)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32000,message}})+'\n');
const wait=(stage,work)=>{
 writeFileSync(root+'/'+stage+'-received','');
 const released=()=>{if(existsSync(root+'/release-'+stage)){changes.close();work();}};
 const changes=watch(root,released);
 released();
};
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line); appendFileSync(root+'/requests',r.method+'\n');
 if(r.method==='initialize') {
   if(mode==='initialize-error') return fail(r.id,'fixture initialize failed');
   send(r.id,{protocolVersion:1,agentInfo:{name:'fixture',version:root},
     agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
 }
 else if(r.method==='session/new') wait('new',()=>{
   if(mode==='open-error') return fail(r.id,'fixture catalog open failed');
   send(r.id,{sessionId:'catalog',configOptions:[{id:'model',category:'model',type:'select',
     currentValue:'actual-model',options:[{value:'actual-model',name:'Actual model'}]}]});
 });
 else if(r.method==='session/close') wait('close',()=>{
   if(mode==='close-error') return fail(r.id,'fixture catalog close failed');
   send(r.id,{});
 });
 else throw Error('Unexpected discovery request: '+r.method);
});
"#).unwrap();
        let node = Command::new("node")
            .args(["-p", "process.execPath"])
            .output()
            .unwrap();
        assert!(node.status.success());
        let program = PathBuf::from(String::from_utf8(node.stdout).unwrap().trim());
        let custom = agents::CustomAgentDefinition {
            id: "fixture-discovery".into(),
            name: "fixture".into(),
            program: program.clone(),
            args: vec![script.to_string_lossy().into_owned()],
            env: BTreeMap::from([
                (
                    "FIXTURE_ROOT".into(),
                    root.path().to_string_lossy().into_owned(),
                ),
                ("FIXTURE_MODE".into(), mode.into()),
            ]),
        };
        let entry = agents::AgentMetadataEntry {
            adapter: custom.id.clone(),
            runtime_fingerprint: agents::AgentRuntimeFingerprint {
                agent: custom.id.clone(), runtime: "fixture".into(),
            },
            probe: serde_json::from_value(json!({
                "id":custom.id,"name":"fixture","runtimeContract":"fixture","state":"ready",
                "executablePath":program,"version":"fixture","account":null,"accountSignedIn":false,
                "accountAuthenticationChecked":false,"accountAuthenticationDetail":null,"apiKeyStored":false,
                "authenticated":false,"authMethod":null,"chatCapable":true,"customPath":true,"detail":null
            })).unwrap(),
            models: vec![], executable_path: program, version: "fixture".into(),
            version_major: None, validated_at_ms: 0,
        };
        Self {
            root,
            custom,
            entry,
        }
    }

    fn config(&self) -> AcpLaunchConfig {
        custom_acp_launch_config(
            &self.custom.id,
            &self.custom.name,
            &self.custom.program,
            &self.custom.args,
            &self.custom.env,
            None,
            &self.root.path().join("unused"),
        )
    }

    fn start(
        &self,
        controller: &Arc<SessionController>,
    ) -> thread::JoinHandle<Result<Vec<agents::AgentModelOption>, ErrorInput>> {
        let controller = Arc::clone(controller);
        let custom = self.custom.clone();
        let entry = self.entry.clone();
        thread::spawn(move || {
            controller.discover_provider_models_with_budget(
                &entry,
                Some(&custom),
                None,
                None,
                None,
                agents::ModelDiscoveryBudget::default(),
            )
        })
    }

    fn wait(&self, stage: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.root.path().join(format!("{stage}-received")).exists() {
            assert!(Instant::now() < deadline, "fixture did not reach {stage}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn release(&self, stage: &str) {
        std::fs::write(self.root.path().join(format!("release-{stage}")), "").unwrap();
    }

    fn snapshot(&self, controller: &SessionController) -> ConnectionCapabilitySnapshot {
        let snapshots = controller.connection_capabilities(&self.custom.id).unwrap();
        snapshots
            .into_iter()
            .find(|snapshot| {
                snapshot.capabilities.agent_version.as_deref() == self.root.path().to_str()
            })
            .expect("initialized production connection must be queryable")
    }
}

impl Drop for DiscoveryFixture {
    fn drop(&mut self) {
        self.release("new");
        self.release("close");
    }
}

fn assert_initial(snapshot: &ConnectionCapabilitySnapshot) {
    assert!(
        snapshot.session_id.is_empty(),
        "discovery is not a Conversation Session"
    );
    let matrix = &snapshot.capabilities;
    assert_eq!(
        matrix.actual_declaration,
        json!({"loadSession":true,"sessionCapabilities":{"close":{}}})
    );
    assert_eq!(
        matrix.facts[&C::SessionRestore].status,
        CapabilityStatus::Supported
    );
    assert_eq!(
        matrix.facts[&C::PromptImage].status,
        CapabilityStatus::Unsupported
    );
    assert_eq!(
        matrix.facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
    assert_eq!(matrix.facts[&C::ModelDiscovery].source, "initialize");
}

#[test]
fn production_catalog_query_tracks_temporary_instances_results_and_replacement() {
    let controller = Arc::new(SessionController::default());
    assert!(
        controller
            .connection_capabilities("fixture-discovery")
            .unwrap()
            .is_empty()
    );
    let other = DiscoveryFixture::new("success");
    let host =
        AcpHost::start_owned(other.config(), Arc::clone(&controller.runtime.owners)).unwrap();
    let ordinary = host
        .ensure_session_server("ordinary", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let other_before = other.snapshot(&controller);
    assert_eq!(other_before.session_id, "ordinary");
    assert_eq!(other_before.instance_id, ordinary.process.instance_id);

    for mode in ["success", "open-error", "close-error", "success"] {
        let fixture = DiscoveryFixture::new(mode);
        let work = fixture.start(&controller);
        fixture.wait("new");
        let before = fixture.snapshot(&controller);
        assert_initial(&before);
        assert_ne!(before.instance_id, other_before.instance_id);
        fixture.release("new");
        if mode != "open-error" {
            fixture.wait("close");
            assert_eq!(
                fixture.snapshot(&controller).instance_id,
                before.instance_id
            );
            assert_eq!(
                fixture.snapshot(&controller).capabilities.facts[&C::ModelDiscovery].status,
                CapabilityStatus::Unknown
            );
            fixture.release("close");
        }
        let result = work.join().unwrap();
        let expected_reason = result
            .as_ref()
            .err()
            .map(|error| error.as_error().to_string());
        let observed_result = match result {
            Ok(models) => {
                assert_eq!(mode, "success");
                assert_eq!(models[0].id, "actual-model");
                json!({"models":models})
            }
            Err(error) => {
                assert_ne!(mode, "success");
                let error =
                    sdable_core::error::ErrorScope::named("refresh_agent_models").capture(error);
                let expected = if mode == "open-error" {
                    "fixture catalog open failed"
                } else {
                    "fixture catalog close failed"
                };
                assert!(
                    error.technical_detail.contains(expected),
                    "{mode}: {error:?}"
                );
                error.diagnostic_data()
            }
        };
        // The transport reader publishes closure independently of the catalog task.
        let deadline = Instant::now() + Duration::from_secs(5);
        let after = loop {
            let snapshot = fixture.snapshot(&controller);
            let status = &snapshot.capabilities.facts[&C::ModelDiscovery].status;
            if *status != CapabilityStatus::Supported || Instant::now() >= deadline {
                break snapshot;
            }
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(after.instance_id, before.instance_id);
        assert_eq!(
            after.capabilities.actual_declaration,
            before.capabilities.actual_declaration
        );
        let fact = &after.capabilities.facts[&C::ModelDiscovery];
        assert!(fact.source.contains("session/new"));
        assert_eq!(fact.status, CapabilityStatus::Failed);
        if mode != "success" {
            assert_eq!(fact.reason, expected_reason);
        }
        eprintln!(
            "{}",
            json!({"observation":"productionTemporaryCatalog","mode":mode,
            "instanceId":before.instance_id,"sessionId":before.session_id,
            "declaration":before.capabilities.actual_declaration,
            "before":before.capabilities.facts[&C::ModelDiscovery],"result":observed_result,
            "afterRetirement":fact,"unaffectedOrdinaryInstance":other_before.instance_id})
        );
        assert_eq!(
            serde_json::to_value(other.snapshot(&controller)).unwrap(),
            serde_json::to_value(&other_before).unwrap()
        );
    }
    let closed = controller
        .force_close_agent_connections(Duration::from_secs(2))
        .unwrap();
    assert!(closed.pending.is_empty(), "{closed:?}");
    assert_eq!(controller.connection_work_count().unwrap(), 0);
    assert!(
        controller
            .connection_capabilities("fixture-discovery")
            .unwrap()
            .is_empty()
    );
    assert!(
        controller.runtime.acp.lock().unwrap().is_empty(),
        "production temporary discovery never enters the chat cache"
    );
}

#[test]
fn production_access_only_query_never_grants_catalog_support() {
    let controller = Arc::new(SessionController::default());
    let fixture = Arc::new(DiscoveryFixture::new("success"));
    let work = {
        let fixture = Arc::clone(&fixture);
        let controller = Arc::clone(&controller);
        thread::spawn(move || {
            ModelDiscoveryContext {
                sessions: &controller,
                entry: &fixture.entry,
                custom: None,
                node: None,
                connector: None,
                api_key: None,
                budget: agents::ModelDiscoveryBudget::new(Duration::from_secs(10)),
            }
            .verify_access(fixture.config())
        })
    };
    fixture.wait("new");
    let before = fixture.snapshot(&controller);
    assert_initial(&before);
    fixture.release("new");
    fixture.wait("close");
    fixture.release("close");
    work.join().unwrap().unwrap();
    let after = fixture.snapshot(&controller);
    assert_eq!(after.instance_id, before.instance_id);
    assert_eq!(
        after.capabilities.facts[&C::ModelDiscovery],
        before.capabilities.facts[&C::ModelDiscovery]
    );
    eprintln!(
        "{}",
        json!({"observation":"productionAccessOnly","instanceId":before.instance_id,
        "before":before.capabilities.facts[&C::ModelDiscovery],"after":after.capabilities.facts[&C::ModelDiscovery]})
    );
    controller
        .force_close_agent_connections(Duration::from_secs(2))
        .unwrap();
}

#[test]
fn failed_initialize_does_not_publish_a_negotiated_matrix() {
    let controller = Arc::new(SessionController::default());
    let fixture = DiscoveryFixture::new("initialize-error");
    let error = fixture.start(&controller).join().unwrap().unwrap_err();
    let error = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(error);
    assert!(error.technical_detail.contains("fixture initialize failed"));
    assert_eq!(error.context["agentConnectionStage"], "protocol");
    assert!(
        controller
            .connection_capabilities(&fixture.custom.id)
            .unwrap()
            .is_empty()
    );
    eprintln!(
        "{}",
        json!({"observation":"failedInitializeNoMatrix","error":error.diagnostic_data()})
    );
    controller
        .force_close_agent_connections(Duration::from_secs(2))
        .unwrap();
}

#[test]
fn discovery_and_connector_publication_exclude_each_other_only_for_the_target() {
    let controller = Arc::new(SessionController::default());
    let fixture = DiscoveryFixture::new("success");
    let adapter = &fixture.custom.id;
    let maintenance = controller.begin_connector_maintenance(adapter).unwrap();
    let error = fixture.start(&controller).join().unwrap().unwrap_err();
    assert!(
        error.as_error().to_string().contains("maintenance"),
        "{error:?}"
    );
    assert!(!fixture.root.path().join("requests").exists());
    drop(maintenance);

    let active = fixture.start(&controller);
    fixture.wait("new");
    let maintenance = controller.begin_connector_maintenance(adapter).unwrap();
    assert!(controller.with_idle_connector(adapter, || Ok(())).is_err());
    assert!(controller.with_idle_connector("other", || Ok(())).is_ok());
    fixture.release("new");
    fixture.wait("close");
    assert!(controller.with_idle_connector(adapter, || Ok(())).is_err());
    fixture.release("close");
    active.join().unwrap().unwrap();
    let deadline = Instant::now() + PROBE_TRANSPORT_CLOSE_TIMEOUT;
    while controller.connector_occupancy(adapter).unwrap() != ConnectorOccupancy::Idle {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    controller.with_idle_connector(adapter, || Ok(())).unwrap();
    drop(maintenance);
}

#[test]
fn standalone_catalog_failures_keep_provider_details_and_stage() {
    use std::os::unix::fs::PermissionsExt;
    let mut fixture = DiscoveryFixture::new("success");
    let program = fixture.root.path().join("provider");
    std::fs::write(
        &program,
        r#"#!/bin/sh
case "$*" in
  "models --verbose") exit 0;;
  "--standalone api GET /api/model") echo '{"data":[]}';;
  "app-server --stdio")
    read -r init
    echo '{"id":1,"result":{}}'
    read -r initialized
    read -r request
    echo '{"id":2,"result":{"data":[]}}';;
  *) exit 42;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    fixture.entry.executable_path = program;
    let controller = SessionController::default();
    for (adapter, major, detail) in [
        ("opencode", 1, "no account models"),
        ("opencode", 2, "OpenCode v2"),
        ("codex", 1, "empty model catalog"),
    ] {
        fixture.entry.adapter = adapter.into();
        fixture.entry.version = format!("{major}.0.0");
        fixture.entry.version_major = Some(major);
        let query = ModelDiscoveryContext {
            sessions: &controller,
            entry: &fixture.entry,
            custom: None,
            node: None,
            connector: None,
            api_key: None,
            budget: agents::ModelDiscoveryBudget::default(),
        };
        let error = sdable_core::error::ErrorScope::named("refresh_agent_models")
            .capture(query.standalone().unwrap_err());
        assert!(error.technical_detail.contains(detail), "{error:?}");
        assert_eq!(
            error.context["agentConnectionStage"], "protocol",
            "{error:?}"
        );
    }
}

#[test]
fn standalone_catalog_preserves_identity_and_excludes_independent_failures() {
    let scope = sdable_core::error::ErrorScope::named("refresh_agent_models");
    for name in [
        "hostTaskSupervisionFailed",
        "hostTaskPanicked",
        "hostTaskAdmissionFailed",
        "hostTaskCancelled",
        "processTaskFailed",
    ] {
        let source = sdable_core::error::ErrorScope::named(name).message("independent failure");
        let reported = scope.capture(ModelDiscoveryContext::catalog_error(source.clone().into()));
        assert_eq!(reported.error_id(), source.error_id());
        assert!(reported.context["agentConnectionStage"].is_null(), "{name}");
    }
    let mut failure = scope.message("model/list refused");
    let tagged = scope.capture(ModelDiscoveryContext::catalog_error(failure.clone().into()));
    assert_eq!(tagged.error_id(), failure.error_id());
    assert_eq!(tagged.context["agentConnectionStage"], "protocol");
    let auth = agents::authentication_required(failure.clone().into());
    let auth = ModelDiscoveryContext::catalog_error(auth);
    assert!(agents::is_expected_authentication(&auth));
    assert!(scope.capture(auth).context["agentConnectionStage"].is_null());
    failure.handling_failed(scope.message("release failed"));
    let combined = ModelDiscoveryContext::catalog_error(failure.clone().into());
    assert!(combined.has_handling_failure());
    let combined = scope.capture(combined);
    assert_eq!(combined.error_id(), failure.error_id());
    assert!(combined.context["agentConnectionStage"].is_null());
}

#[test]
fn access_failure_keeps_the_protocol_id_and_never_hides_failed_cleanup() {
    let scope = sdable_core::error::ErrorScope::named("agentTurnFailed");
    for method in ["initialize", "session/new", "session/set_config_option"] {
        let mut refusal = scope.message("catalog refused");
        refusal.context["acp"] = json!({"method":method,"phase":"response","requestId":37});
        let tagged = scope.capture(ModelDiscoveryContext::access_error(refusal.clone().into()));
        assert_eq!(tagged.error_id(), refusal.error_id());
        assert_eq!(tagged.context["acp"], refusal.context["acp"]);
        assert_eq!(tagged.context["agentConnectionStage"], "protocol");

        refusal.handling_failed(scope.message("release failed"));
        let combined = ModelDiscoveryContext::access_error(refusal.clone().into());
        assert!(combined.has_handling_failure());
        let failure = scope.capture(combined);
        assert_eq!(failure.error_id(), refusal.error_id());
        assert!(failure.context["agentConnectionStage"].is_null());
    }
}
