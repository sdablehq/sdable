#![cfg(test)]
#![cfg(unix)]
use super::*;
use crate::agent_runtime::SessionController;
use agents::{
    AgentConfiguration, AgentInitializationState, AgentMetadataCache, AgentRuntimeIdentity,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, time::Duration};

const PEER: &str = r#"
import {appendFileSync, readFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
const spec=JSON.parse(readFileSync(process.env.CATALOG_SPEC,'utf8'));
const log=value=>appendFileSync(process.env.CATALOG_LOG,JSON.stringify(value)+'\n');
log({started:true,args:process.argv.slice(2),marker:process.env.CATALOG_MARKER});
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
let current='base';
const config=()=>[{id:'engine',category:'model',type:'select',currentValue:current,
 options:[{group:'visible',name:'Visible models',options:spec.models.map(value=>({value,name:value}))}]}];
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line); log(r);
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'controlled-custom',version:'fixture'},agentCapabilities:{sessionCapabilities:{close:true}}});
 else if(r.method==='session/new') {
  if(spec.waitForClose) return;
  if(spec.auth) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32000,message:'authentication required'}})+'\n');
  else if(spec.failure) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32042,message:'controlled catalog failure'}})+'\n');
  else setTimeout(()=>send(r.id,{sessionId:'catalog',...(spec.missing?{}:{configOptions:config()})}),spec.newDelay||0);
 } else if(r.method==='session/set_config_option') {
  if(r.params.configId!=='engine') throw Error('invented model config id');
  current=r.params.value;
  if(spec.setCode) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:spec.setCode,message:'controlled model selection refused'}})+'\n');
  else if(spec.setResult) send(r.id,spec.setResult);
  else setTimeout(()=>send(r.id,{configOptions:config()}),spec.setDelay||0);
 } else if(r.method==='session/close') {
  if(spec.closeCode) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:spec.closeCode,message:'controlled close failure',data:{owner:'close'}}})+'\n');
  else send(r.id,{});
 }
 else if(r.id!=null) throw Error('unexpected RPC '+r.method);
});
"#;

struct Fixture {
    directory: tempfile::TempDir,
    configuration: AgentConfiguration,
    metadata: AgentMetadataCache,
    sessions: SessionController,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let peer = directory.path().join("catalog.mjs");
        let launcher = directory.path().join("launch.sh");
        std::fs::write(&peer, PEER).unwrap();
        std::fs::write(&launcher, "exec node \"$@\"\n").unwrap();
        let custom = agents::CustomAgentDefinition {
            id: "controlled-custom".into(),
            name: "Controlled custom".into(),
            program: "/bin/sh".into(),
            args: vec![
                launcher.to_string_lossy().into(),
                peer.to_string_lossy().into(),
                "configured-argument".into(),
            ],
            env: BTreeMap::from([
                (
                    "CATALOG_SPEC".into(),
                    directory.path().join("spec.json").to_string_lossy().into(),
                ),
                (
                    "CATALOG_LOG".into(),
                    directory
                        .path()
                        .join("requests.jsonl")
                        .to_string_lossy()
                        .into(),
                ),
                ("CATALOG_MARKER".into(), "configured-environment".into()),
            ]),
        };
        let mut configuration = AgentConfiguration::default();
        configuration.custom_agents.push(custom);
        let mut fixture = Self {
            directory,
            configuration,
            metadata: AgentMetadataCache::default(),
            sessions: SessionController::default(),
        };
        fixture.qualify();
        fixture
    }

    fn qualify(&mut self) {
        self.metadata
            .record_initialized_runtime(
                "controlled-custom",
                &self.configuration,
                AgentRuntimeIdentity {
                    executable_path: "/bin/sh".into(),
                    version: "1.0".into(),
                    version_major: Some(1),
                },
            )
            .unwrap();
    }

    fn spec(&self, spec: Value) {
        std::fs::write(self.directory.path().join("spec.json"), spec.to_string()).unwrap();
    }

    fn discover(
        &self,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        discover_catalog(
            &self.sessions,
            self.metadata.configured_entry("controlled-custom").unwrap(),
            Some(&self.configuration.custom_agents[0]),
            Some(Path::new("node")),
            None,
            None,
            budget,
        )
    }

    fn round(&mut self, request: DiscoveryRequest) {
        let generation = request
            .begin(&mut self.metadata, "controlled-custom")
            .unwrap()
            .unwrap();
        assert_eq!(
            DiscoveryRequest::Ensure
                .begin(&mut self.metadata, "controlled-custom")
                .unwrap(),
            None
        );
        let result = self.discover(agents::ModelDiscoveryBudget::default());
        assert!(
            self.metadata
                .finish_model_discovery("controlled-custom", generation, result)
        );
    }

    fn frames(&self) -> Vec<Value> {
        std::fs::read_to_string(self.directory.path().join("requests.jsonl"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn ids(&self) -> Vec<&str> {
        self.metadata.entries["controlled-custom"]
            .models
            .iter()
            .map(|model| model.id.as_str())
            .collect()
    }
}

#[test]
fn custom_startup_and_explicit_retry_read_actual_acp_catalog_and_keep_failures_terminal() {
    let mut fixture = Fixture::new();
    assert!(agents::adapter_chat_capability_implemented(
        "controlled-custom"
    ));
    fixture.spec(json!({"models":["base"]}));
    fixture.round(DiscoveryRequest::Ensure);
    assert!(
        fixture.metadata.usable_entry("controlled-custom").is_ok(),
        "startup catalog failure: {:?}",
        fixture
            .metadata
            .usable_entry("controlled-custom")
            .unwrap_err()
    );
    assert_eq!(fixture.ids(), ["base"]);
    assert_eq!(
        fixture.metadata.initialization_state("controlled-custom"),
        AgentInitializationState::Ready
    );
    fixture.spec(json!({"models":["base","new-upstream-model"]}));
    fixture.round(DiscoveryRequest::Refresh);
    assert_eq!(fixture.ids(), ["base", "new-upstream-model"]);

    for spec in [
        json!({"models":[]}),
        json!({"models":[],"missing":true}),
        json!({"models":[],"failure":true}),
    ] {
        let opened = spec["failure"] != true;
        fixture.spec(spec);
        fixture.round(DiscoveryRequest::Refresh);
        assert_eq!(
            fixture.metadata.initialization_state("controlled-custom"),
            AgentInitializationState::Failed
        );
        assert!(fixture.ids().is_empty());
        assert!(
            fixture
                .metadata
                .configured_entry("controlled-custom")
                .is_ok()
        );
        assert!(fixture.metadata.usable_entry("controlled-custom").is_err());
        assert_eq!(
            DiscoveryRequest::Ensure
                .begin(&mut fixture.metadata, "controlled-custom")
                .unwrap(),
            None
        );
        let diagnostic = fixture.metadata.model_discovery["controlled-custom"]
            .diagnostic
            .as_ref()
            .unwrap();
        let scoped = SCOPE.capture(diagnostic.clone());
        assert!(!independent_failure(&scoped));
        assert!(crate::commands::agent_preparation::is_connection_error(
            &scoped
        ));
        assert_eq!(scoped.context["acp"]["method"], "session/new");
        assert_eq!(scoped.context["acp"]["phase"], "response");
        assert_eq!(scoped.context["agentConnectionStage"], "protocol");
        if opened {
            assert_eq!(scoped.context["acp"]["providerSessionId"], "catalog");
            assert_eq!(fixture.frames().last().unwrap()["method"], "session/close");
        }
    }
    assert!(
        fixture.metadata.model_discovery["controlled-custom"]
            .detail
            .as_ref()
            .unwrap()
            .contains("controlled catalog failure")
    );
    fixture.spec(json!({"models":["base","recovered"]}));
    fixture.round(DiscoveryRequest::Refresh);
    assert_eq!(fixture.ids(), ["base", "recovered"]);
    let frames = fixture.frames();
    let starts: Vec<_> = frames
        .iter()
        .filter(|frame| frame["started"] == true)
        .collect();
    assert_eq!(starts.len(), 6);
    assert!(
        starts
            .iter()
            .all(|frame| frame["args"] == json!(["configured-argument"])
                && frame["marker"] == "configured-environment")
    );
    assert_eq!(
        frames
            .iter()
            .filter(|frame| frame["method"] == "session/new")
            .count(),
        6
    );
    assert_eq!(
        frames
            .iter()
            .filter(|frame| frame["method"] == "session/close")
            .count(),
        5
    );
    assert!(
        frames
            .iter()
            .any(|frame| frame["method"] == "session/set_config_option"
                && frame["params"]["configId"] == "engine"
                && frame["params"]["value"] == "new-upstream-model")
    );
    assert!(
        agents::discover_models_with_budget(
            "controlled-custom",
            Path::new("/bin/sh"),
            Some(Path::new("node")),
            agents::ModelDiscoveryBudget::default()
        )
        .is_err()
    );
}

#[test]
fn catalog_model_switch_failures_keep_the_actual_request_and_allow_retry() {
    for failure in [
        json!({"setCode":-32042}),
        json!({"setResult":{}}),
        json!({"setResult":{"configOptions":[{"id":"engine","currentValue":"base"}]}}),
        json!({"setResult":{"configOptions":[{"id":"engine","category":"model","type":"select","currentValue":"other","options":"invalid"}]}}),
    ] {
        let mut fixture = Fixture::new();
        let mut spec = failure;
        spec["models"] = json!(["base", "other"]);
        fixture.spec(spec);
        fixture.round(DiscoveryRequest::Ensure);
        assert!(fixture.ids().is_empty());
        let diagnostic = fixture.metadata.model_discovery["controlled-custom"]
            .diagnostic
            .as_ref()
            .unwrap();
        let error = SCOPE.capture(diagnostic.clone());
        let frames = fixture.frames();
        let request = frames
            .iter()
            .find(|frame| frame["method"] == "session/set_config_option")
            .unwrap();
        assert_eq!(request["params"]["value"], "other");
        assert_eq!(frames.last().unwrap()["method"], "session/close");
        assert_eq!(error.context["acp"]["method"], request["method"]);
        assert_eq!(error.context["acp"]["requestId"], request["id"]);
        assert_eq!(error.context["acp"]["providerSessionId"], "catalog");
        assert_eq!(error.context["acp"]["phase"], "response");
        assert_eq!(error.context["agentConnectionStage"], "protocol");
        assert!(!independent_failure(&error));
        fixture.spec(json!({"models":["base","other"]}));
        fixture.round(DiscoveryRequest::Refresh);
        assert_eq!(fixture.ids(), ["base", "other"]);
        assert!(
            fixture.metadata.model_discovery["controlled-custom"]
                .diagnostic
                .is_none()
        );
    }
}

#[test]
fn custom_discovery_keeps_shared_deadline_and_fences_superseded_results() {
    let mut fixture = Fixture::new();
    fixture.spec(json!({"models":["base","other"],"newDelay":80,"setDelay":1500}));
    let generation = DiscoveryRequest::Ensure
        .begin(&mut fixture.metadata, "controlled-custom")
        .unwrap()
        .unwrap();
    let error = fixture
        .discover(agents::ModelDiscoveryBudget::new(Duration::from_millis(
            1100,
        )))
        .unwrap_err();
    let error = SCOPE.capture(error);
    assert_eq!(
        error.code,
        sdable_core::error::ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code,
        "{error:?}"
    );
    assert_eq!(error.context["stage"], "session/set_config_option");
    assert_eq!(error.context["acp"]["method"], "session/set_config_option");
    assert_eq!(error.context["acp"]["phase"], "wait");
    assert_eq!(
        crate::commands::agent_preparation::is_connection_error(&error),
        !ErrorInput::from(error.clone()).has_handling_failure()
    );
    assert_eq!(error.context["timeoutMs"], 1100);
    assert!(fixture.metadata.finish_model_discovery(
        "controlled-custom",
        generation,
        Err(error.into())
    ));
    fixture.spec(json!({"models":["base"]}));
    let old = DiscoveryRequest::Refresh
        .begin(&mut fixture.metadata, "controlled-custom")
        .unwrap()
        .unwrap();
    let old_result = fixture.discover(agents::ModelDiscoveryBudget::default());
    assert!(old_result.is_ok());
    fixture
        .metadata
        .invalidate_configuration("controlled-custom")
        .unwrap();
    assert!(
        DiscoveryRequest::Refresh
            .begin(&mut fixture.metadata, "controlled-custom")
            .is_err()
    );
    fixture.qualify();
    fixture.spec(json!({"models":["base","current"]}));
    fixture.round(DiscoveryRequest::Ensure);
    assert!(
        !fixture
            .metadata
            .finish_model_discovery("controlled-custom", old, old_result)
    );
    assert!(!fixture.metadata.finish_model_discovery(
        "controlled-custom",
        old,
        Err("late failure".into())
    ));
    assert_eq!(fixture.ids(), ["base", "current"]);
}

mod closing_tests;

#[test]
fn custom_production_discovery_authentication_requirement_blocks_catalog_and_can_retry() {
    let mut fixture = Fixture::new();
    fixture.spec(json!({"models": ["base"], "auth": true}));
    fixture.round(DiscoveryRequest::Ensure);
    assert_eq!(
        fixture.metadata.initialization_state("controlled-custom"),
        AgentInitializationState::AuthenticationRequired
    );
    assert!(fixture.metadata.usable_entry("controlled-custom").is_err());
    fixture.spec(json!({"models": ["base"]}));
    fixture.round(DiscoveryRequest::Refresh);
    assert!(fixture.metadata.usable_entry("controlled-custom").is_ok());
    let frames = fixture.frames();
    assert!(frames.iter().any(|frame| frame["method"] == "session/new"));
    assert!(
        !frames
            .iter()
            .any(|frame| frame["method"] == "session/prompt")
    );
}

#[test]
fn production_catalog_close_failure_is_not_authentication_even_for_acp_auth_code() {
    for code in [-32000, -32042] {
        let fixture = Fixture::new();
        fixture.spec(json!({"models": ["base"], "closeCode": code}));
        let error = fixture
            .discover(agents::ModelDiscoveryBudget::default())
            .unwrap_err();
        assert!(!agents::is_expected_authentication(&error));
        let scoped = SCOPE.capture(error.clone());
        assert!(scoped.context["agentConnectionStage"].is_null());
        assert_eq!(scoped.context["acp"]["method"], "session/close");
        assert!(independent_failure(&scoped));
        let rpc = error
            .find_source::<agents::RpcResponseError>()
            .expect("close RPC source");
        assert_eq!(rpc.error["code"], code);
        assert_eq!(rpc.error["data"]["owner"], "close");
        assert!(
            fixture
                .frames()
                .iter()
                .any(|frame| frame["method"] == "session/close")
        );
    }
}

#[test]
fn production_authentication_requirement_with_close_failure_keeps_handling_failure() {
    let fixture = Fixture::new();
    fixture.spec(json!({"models": ["base", "other"], "setCode": -32000, "closeCode": -32042}));
    let error = fixture
        .discover(agents::ModelDiscoveryBudget::default())
        .unwrap_err();
    assert!(agents::authentication_requirement(&error).is_some());
    assert!(!agents::is_expected_authentication(&error));
    let scoped = SCOPE.capture(error);
    assert!(scoped.context["agentConnectionStage"].is_null());
    assert!(independent_failure(&scoped));
    assert_eq!(
        scoped.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        fixture
            .frames()
            .iter()
            .any(|frame| frame["method"] == "session/close")
    );
}

#[test]
fn explicit_refresh_supersedes_old_discovery_and_keeps_version_on_model_failure() {
    let mut fixture = Fixture::new();
    let old = DiscoveryRequest::Ensure
        .begin(&mut fixture.metadata, "controlled-custom")
        .unwrap()
        .unwrap();
    let current = DiscoveryRequest::Refresh
        .begin(&mut fixture.metadata, "controlled-custom")
        .unwrap()
        .unwrap();
    assert_eq!(
        DiscoveryRequest::Refresh
            .begin(&mut fixture.metadata, "controlled-custom")
            .unwrap(),
        None
    );
    assert!(
        !fixture
            .metadata
            .model_discovery_is_current("controlled-custom", old)
    );
    assert!(
        fixture
            .metadata
            .model_discovery_is_current("controlled-custom", current)
    );
    publish_version(
        &mut fixture.metadata,
        "controlled-custom",
        &AgentRuntimeIdentity {
            executable_path: "/bin/sh".into(),
            version: "2.0.0".into(),
            version_major: Some(2),
        },
    );
    assert!(fixture.metadata.finish_model_discovery(
        "controlled-custom",
        current,
        Err("catalog failed".into())
    ));
    assert_eq!(
        fixture.metadata.entries["controlled-custom"].version_major,
        Some(2)
    );
    assert!(
        !fixture
            .metadata
            .finish_model_discovery("controlled-custom", old, Ok(vec![]))
    );
    let path = fixture.directory.path().join("metadata.json");
    fixture.metadata.persist(&path).unwrap();
    let reopened = AgentMetadataCache::load(&path).unwrap();
    assert_eq!(reopened.entries["controlled-custom"].version, "2.0.0");
    assert!(reopened.entries["controlled-custom"].models.is_empty());
}
