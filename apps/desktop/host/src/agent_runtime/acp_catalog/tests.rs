#![cfg(test)]
#![cfg(unix)]
use super::*;
use connection_capabilities::{CapabilityFact, CapabilityStatus, ConnectionCapability as C};

#[test]
fn catalog_session_rejects_malformed_model_selections_without_partial_results() {
    let parse = |configs: Value| {
        advertised_session_models(
            &json!({"sessionId":"catalog","configOptions":configs}),
            ProviderModelSelection::SessionConfig("model"),
            "fixture",
        )
    };
    for configs in [
        json!("invalid"),
        json!([null]),
        json!([{"category":"model","id":42,"type":"select","options":[]}]),
        json!([{"id":"model","type":"boolean"}]),
        json!([{"id":"model","type":"select"}]),
        json!([{"id":"model","type":"select","currentValue":false,"options":[]}]),
    ] {
        assert!(parse(configs.clone()).is_err(), "{configs}");
    }
    for options in [
        json!("not-an-array"),
        json!(null),
        json!([{"value":"valid"}, "malformed"]),
        json!([{"value":null}]),
        json!([{"value":"valid","name":false}]),
        json!([{"value":"valid","description":{}}]),
        json!([{"group":"g","options":"not-an-array"}]),
        json!([{"group":false,"options":[]}]),
        json!([{"options":[{"value":"valid"},{}]}]),
        json!([{"options":[{"options":[{"value":"nested"}]}]}]),
    ] {
        let configs = json!([{"category":"model","id":"engine","type":"select","options":options}]);
        assert!(parse(configs).is_err(), "{options}");
    }
}

#[test]
fn catalog_session_distinguishes_missing_empty_and_grouped_model_options() {
    let parse = |response: Value| {
        advertised_session_models(
            &response,
            ProviderModelSelection::SessionConfig("model"),
            "fixture",
        )
        .unwrap()
    };
    assert!(parse(json!({"sessionId":"catalog"})).is_none());
    assert!(parse(json!({"configOptions":[{"id":"mode","type":"select","options":[]}]})).is_none());
    let empty =
        parse(json!({"configOptions":[{"id":"model","type":"select","options":[]}]})).unwrap();
    assert!(empty.options.is_empty());
    let grouped = parse(json!({"configOptions":[{
        "id":"engine", "category":"model", "type":"select", "currentValue":"",
        "options":[{"group":"all","name":"All","options":[
            {"value":"","name":"Default","description":null},
            {"value":"other","description":"Alternative"}
        ]}]
    }]}))
    .unwrap();
    assert_eq!(grouped.current.as_deref(), Some(""));
    assert_eq!(
        grouped.options,
        vec![
            (String::new(), "Default".to_string(), None),
            (
                "other".to_string(),
                "other".to_string(),
                Some("Alternative".to_string())
            ),
        ]
    );
}

struct CatalogFixture {
    controller: SessionController,
    server: Arc<AcpServer>,
    directory: tempfile::TempDir,
}

impl CatalogFixture {
    fn new(mode: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let script = directory.path().join("catalog.mjs");
        std::fs::write(&script, r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const mode=process.env.CATALOG_MODE;
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
const fail=(id,message)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32000,message}})+'\n');
let opened=0;
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 appendFileSync(process.env.CATALOG_LOG,r.method+'\n');
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'fixture',version:'actual'},
   agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
 else if(r.method==='session/new') {
   opened++;
   if(mode==='disconnect') return process.exit(0);
   if(mode==='new-error'||(mode==='retry'&&opened===1)) return fail(r.id,'fixture catalog open failed');
   send(r.id,{sessionId:'catalog-'+opened,configOptions:mode==='missing'||mode==='combined'?[]:[
     {id:'model',category:'model',type:'select',currentValue:'actual-model',options:[{value:'actual-model',name:'Actual model'}]}
   ]});
 } else if(r.method==='session/close') {
   if(mode==='close-error'||mode==='combined') return fail(r.id,'fixture catalog close failed');
   send(r.id,{});
 } else throw Error('Unexpected catalog request: '+r.method);
});
"#).unwrap();
        let mut config = direct_acp_launch_config(
            "custom",
            "fixture",
            AcpProviderId::Custom,
            Some(Path::new("node")),
            Path::new("node"),
            &directory.path().join("unused"),
        );
        config.args = vec![script.into_os_string()];
        config.current_dir = directory.path().to_path_buf();
        config
            .environment
            .insert("CATALOG_MODE".into(), mode.into());
        config.environment.insert(
            "CATALOG_LOG".into(),
            directory.path().join("requests.log").into_os_string(),
        );
        let controller = SessionController::default();
        let host =
            Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
        let server = host
            .ensure_session_server(
                "catalog-owner",
                "",
                agents::AgentPermissionMode::RequestApproval,
            )
            .unwrap();
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("custom".into(), host);
        Self {
            controller,
            server,
            directory,
        }
    }

    fn snapshot(&self) -> connection_capabilities::ConnectionCapabilities {
        let mut snapshots = self.controller.connection_capabilities("custom").unwrap();
        assert_eq!(snapshots.len(), 1);
        let snapshot = snapshots.pop().unwrap();
        assert_eq!(snapshot.instance_id, self.server.process.instance_id);
        snapshot.capabilities
    }

    fn discover(&self) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        self.server.discover_model_catalog(self.directory.path())
    }

    fn requests(&self) -> Vec<String> {
        std::fs::read_to_string(self.directory.path().join("requests.log"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for CatalogFixture {
    fn drop(&mut self) {
        let _ = self
            .controller
            .force_close_agent_connections(Duration::from_secs(2));
    }
}

#[test]
fn catalog_result_updates_only_its_connection_and_close_invalidates_availability() {
    let first = CatalogFixture::new("success");
    let second = CatalogFixture::new("success");
    assert_ne!(
        first.server.process.instance_id,
        second.server.process.instance_id
    );
    let before = first.snapshot();
    assert_eq!(
        before.facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
    let models = first.discover().unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "actual-model");
    assert!(
        models[0].input_modalities.is_empty(),
        "ACP catalog must leave undeclared input modalities unknown"
    );
    let observed = first.snapshot();
    let fact = &observed.facts[&C::ModelDiscovery];
    assert_eq!(fact.status, CapabilityStatus::Supported);
    assert!(fact.source.contains("session/new"));
    assert!(fact.reason.is_none());
    assert_eq!(observed.actual_declaration, before.actual_declaration);
    for (key, value) in &before.facts {
        if *key != C::ModelDiscovery {
            assert_eq!(&observed.facts[key], value);
        }
    }
    assert_eq!(
        second.snapshot().facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
    assert_eq!(second.requests(), ["initialize"]);
    assert_eq!(
        first.requests(),
        ["initialize", "session/new", "session/close"]
    );

    first
        .controller
        .force_close_agent_connections(Duration::from_secs(2))
        .unwrap();
    let closed = first.server.connection_capabilities.lock().unwrap().clone();
    assert_eq!(
        closed.facts[&C::ModelDiscovery].status,
        CapabilityStatus::Failed
    );
    assert_eq!(closed.facts[&C::ModelDiscovery].source, fact.source);
    assert_eq!(
        second.snapshot().facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
}

#[test]
fn catalog_result_failure_tracks_open_parse_and_close_without_reclassifying_errors() {
    for (mode, detail) in [
        ("new-error", "fixture catalog open failed"),
        ("missing", "catalog omitted model options"),
        ("close-error", "fixture catalog close failed"),
        ("combined", "catalog omitted model options"),
    ] {
        let fixture = CatalogFixture::new(mode);
        let before = fixture.snapshot();
        let error = fixture.discover().unwrap_err();
        let expected_reason = error.as_error().to_string();
        let error = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(error);
        assert!(error.technical_detail.contains(detail), "{mode}: {error:?}");
        let observed = fixture.snapshot();
        let fact = &observed.facts[&C::ModelDiscovery];
        assert_eq!(fact.status, CapabilityStatus::Failed, "{mode}");
        assert_eq!(
            fact.reason.as_deref(),
            Some(expected_reason.as_str()),
            "{mode}"
        );
        assert!(fact.source.contains("session/new"));
        assert_eq!(
            observed.facts[&C::SessionRestore],
            before.facts[&C::SessionRestore]
        );
        assert_eq!(observed.actual_declaration, before.actual_declaration);
        if mode == "combined" {
            assert_eq!(
                error.diagnostic_data()["handlingErrors"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
        assert_eq!(
            fixture
                .requests()
                .iter()
                .filter(|method| *method == "session/close")
                .count(),
            usize::from(mode != "new-error")
        );
    }
}

#[test]
fn catalog_result_keeps_access_only_unknown_and_explicit_unsupported() {
    let fixture = CatalogFixture::new("success");
    let before = fixture.snapshot().facts[&C::ModelDiscovery].clone();
    fixture
        .server
        .verify_catalog_access(fixture.directory.path())
        .unwrap();
    assert_eq!(fixture.snapshot().facts[&C::ModelDiscovery], before);
    let unsupported = CapabilityFact::unsupported(
        "fixture explicitly excludes model discovery",
        "fixture contract",
    );
    fixture
        .server
        .connection_capabilities
        .lock()
        .unwrap()
        .facts
        .insert(C::ModelDiscovery, unsupported.clone());
    let requests = fixture.requests();
    assert!(fixture.discover().is_err());
    assert_eq!(fixture.snapshot().facts[&C::ModelDiscovery], unsupported);
    assert_eq!(
        fixture.requests(),
        requests,
        "unsupported discovery must not execute"
    );
}

#[test]
fn catalog_result_successful_retry_recovers_only_the_same_live_instance() {
    let fixture = CatalogFixture::new("retry");
    assert!(fixture.discover().is_err());
    assert_eq!(
        fixture.snapshot().facts[&C::ModelDiscovery].status,
        CapabilityStatus::Failed
    );
    let models = fixture.discover().unwrap();
    assert_eq!(models[0].id, "actual-model");
    assert_eq!(
        fixture.snapshot().facts[&C::ModelDiscovery].status,
        CapabilityStatus::Supported
    );
    let replacement = CatalogFixture::new("success");
    assert_ne!(
        replacement.server.process.instance_id,
        fixture.server.process.instance_id
    );
    assert_eq!(
        replacement.snapshot().facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
}

#[test]
fn catalog_result_disconnect_is_a_failed_probe_and_cannot_revive_support() {
    let fixture = CatalogFixture::new("disconnect");
    let before = fixture.snapshot();
    assert_eq!(
        before.facts[&C::ModelDiscovery].status,
        CapabilityStatus::Unknown
    );
    assert!(fixture.discover().is_err());
    let failed = fixture
        .server
        .connection_capabilities
        .lock()
        .unwrap()
        .clone();
    let fact = &failed.facts[&C::ModelDiscovery];
    assert_eq!(fact.status, CapabilityStatus::Failed);
    assert!(
        fact.reason
            .as_deref()
            .is_some_and(|reason| !reason.is_empty())
    );
    assert!(fact.source.contains("session/new"));
    let mut matrix = fixture.server.connection_capabilities.lock().unwrap();
    assert!(!matrix.record_probe(C::ModelDiscovery, CapabilityFact::supported("late result")));
    assert_eq!(&matrix.facts[&C::ModelDiscovery], fact);
}

#[cfg(target_os = "macos")]
#[test]
fn discovery_refusing_eof_remains_in_the_application_connection_owner() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("catalog-refuser.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'fixture'},agentCapabilities:{}});
 else if(r.method==='session/new') send(r.id,{sessionId:'catalog',configOptions:[{id:'model',category:'model',type:'select',currentValue:'default',options:[{value:'default',name:'Default'}]}]});
});
setInterval(()=>{},1000);
"#).unwrap();
    let controller = SessionController::default();
    controller
        .discover_claude_models_with_budget(
            Path::new("node"),
            &script,
            Path::new("node"),
            directory.path(),
            None,
            agents::ModelDiscoveryBudget::new(Duration::from_secs(2)),
        )
        .unwrap();
    assert_eq!(controller.connection_work_count().unwrap(), 1);
    assert_eq!(
        controller
            .request_close_agent_connections(Duration::from_millis(20))
            .unwrap()
            .pending
            .len(),
        1
    );
    assert!(
        controller
            .force_close_agent_connections(Duration::from_secs(2))
            .unwrap()
            .pending
            .is_empty()
    );
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}
