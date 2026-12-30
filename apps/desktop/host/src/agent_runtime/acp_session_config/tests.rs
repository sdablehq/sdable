#![cfg(test)]
use super::*;

#[test]
fn later_config_notification_invalidates_pre_prompt_confirmation_without_changing_identity() {
    let mut state = AcpSessionConfigurations::default();
    state.sent(&json!({"id":1,"method":"session/new","params":{}}));
    state.response(
        1,
        &json!({"id":1,"result":{
            "sessionId":"original",
            "configOptions":[{"id":"model","currentValue":"a"}]
        }}),
    );
    state
        .confirmed
        .insert("original".into(), vec![("model".into(), json!("a"))]);
    state.verify_prompt("original").unwrap();
    state.notification(&json!({"params":{"sessionId":"original","update":{
        "sessionUpdate":"config_option_update",
        "configOptions":[{"id":"model","currentValue":"b"}]
    }}}));
    let error = state.verify_prompt("original").unwrap_err();
    let failure = CONFIG_SCOPE.capture(error);
    assert_eq!(failure.code, CONFIG_SCOPE.descriptor().code);
    assert!(failure.technical_detail.contains("model"));
    assert_eq!(
        state.current("original").unwrap()["configOptions"][0]["currentValue"],
        "b"
    );
    assert_eq!(state.observed.len(), 1);
}

#[test]
fn restore_discards_prior_responses_but_keeps_new_configuration_notifications() {
    for method in ["session/load", "session/resume"] {
        let mut state = AcpSessionConfigurations::default();
        state
            .sent(&json!({"id":1,"method":"session/set_config_option","params":{"sessionId":"a"}}));
        state.sent(&json!({"id":2,"method":method,"params":{"sessionId":"a"}}));
        state.notification(&json!({"params":{"sessionId":"a","update":{
            "sessionUpdate":"config_option_update",
            "configOptions":[{"id":"model","currentValue":"new"}]
        }}}));
        state.response(2, &json!({"id":2,"result":{}}));
        state.response(
            1,
            &json!({"id":1,"result":{
                "configOptions":[{"id":"model","currentValue":"old"}]
            }}),
        );
        state
            .verify("a", &[("model".into(), json!("new"))])
            .unwrap();
        assert!(state.verify_prompt("a").is_err());
    }
}

#[test]
fn codex_and_claude_defaults_do_not_infer_reset_from_previous_current_value() {
    let mut option = json!({
        "id":"effort","type":"select","currentValue":"high",
        "options":[{"value":"high"},{"value":"low"},{"value":"default"}]
    });
    let codex = provider_definition(AcpProviderId::Codex).local;
    assert!(codex.default_reasoning_effort(&option, true).is_err());
    option["_meta"] = json!({"jetbrains":{"air":{"version":1,"recommendedValue":"low"}}});
    assert_eq!(
        codex.default_reasoning_effort(&option, true).unwrap(),
        "low"
    );
    assert_eq!(
        provider_definition(AcpProviderId::Claude)
            .local
            .default_reasoning_effort(&option, true)
            .unwrap(),
        "default"
    );
    assert!(
        provider_definition(AcpProviderId::OpenCode)
            .local
            .default_reasoning_effort(&option, false)
            .is_err()
    );
}

#[test]
fn hot_configuration_uses_observations_and_model_reset_without_equal_requests() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("config.mjs");
    let log = root.path().join("requests.jsonl");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
let model='a', effort='low', fast=false;
const options=()=>[
 {id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'read-only',name:'Read only'}]},
 {id:'model',category:'model',type:'select',currentValue:model,options:['a','b','reject'].map(value=>({value,name:value}))},
 {id:'reasoning_effort',category:'thought_level',type:'select',currentValue:effort,options:['low','high'].map(value=>({value,name:value})),_meta:{jetbrains:{air:{version:1,recommendedValue:'low'}}}},
 {id:'fast-mode',category:'model_config',type:'boolean',currentValue:fast}];
const send=(id,result,error)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result,error})+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize')send(r.id,{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp'},agentCapabilities:{}});
 else if(r.method==='session/new')send(r.id,{sessionId:'same-provider',configOptions:options()});
 else if(r.method==='session/load'||r.method==='session/resume')send(r.id,{});
 else if(r.method==='session/set_config_option'){
  if(r.params.configId!=='mode')appendFileSync(process.env.CONFIG_LOG,JSON.stringify(r.params)+'\n');
  if(r.params.value==='reject'){send(r.id,undefined,{code:-32000,message:'rejected selection'});return;}
  if(r.params.configId==='model'){model=r.params.value;effort='high';fast=false;}
  else if(r.params.configId==='reasoning_effort')effort=r.params.value;
  else if(r.params.configId==='fast-mode')fast=r.params.value;
  send(r.id,{configOptions:options()});
 }
});
"#).unwrap();
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("/bin/true"),
        &root.path().join("unused.mjs"),
        None,
    );
    config.program = PathBuf::from("node");
    config.args = vec![script.into_os_string()];
    config
        .environment
        .insert("CONFIG_LOG".into(), log.clone().into_os_string());
    let server =
        AcpServer::start(&config, "a", agents::AgentPermissionMode::RequestApproval).unwrap();
    server.request("session/new", json!({})).unwrap();
    server
        .configure_session("same-provider", "a", None, None)
        .unwrap();
    server
        .configure_session("same-provider", "a", None, None)
        .unwrap();
    assert!(
        !log.exists(),
        "initial confirmed defaults require no equal request"
    );
    server
        .configure_session("same-provider", "a", Some("high"), Some("fast"))
        .unwrap();
    let first = std::fs::read_to_string(&log).unwrap();
    assert_eq!(first.lines().count(), 2);
    server
        .configure_session("same-provider", "a", Some("high"), Some("fast"))
        .unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), first);
    server
        .configure_session("same-provider", "b", None, Some("fast"))
        .unwrap();
    let switched = std::fs::read_to_string(&log).unwrap();
    let changes: Vec<Value> = switched
        .lines()
        .skip(2)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        changes
            .iter()
            .map(|v| v["configId"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["model", "reasoning_effort", "fast-mode"]
    );
    server
        .configurations
        .lock()
        .unwrap()
        .verify_prompt("same-provider")
        .unwrap();
    assert!(
        server
            .configure_session("same-provider", "reject", None, None)
            .is_err()
    );
    assert!(
        server
            .configurations
            .lock()
            .unwrap()
            .verify_prompt("same-provider")
            .is_err()
    );
    let fresh =
        AcpServer::start(&config, "a", agents::AgentPermissionMode::RequestApproval).unwrap();
    assert!(
        fresh
            .configurations
            .lock()
            .unwrap()
            .verify_prompt("same-provider")
            .is_err()
    );
    fresh.request("session/new", json!({})).unwrap();
    fresh
        .configure_session("same-provider", "b", None, Some("fast"))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap().lines().count(),
        switched.lines().count() + 4
    );
    for method in ["session/load", "session/resume"] {
        fresh.request("session/new", json!({})).unwrap();
        fresh
            .configure_session("same-provider", "b", None, Some("fast"))
            .unwrap();
        fresh
            .request(method, json!({"sessionId":"same-provider"}))
            .unwrap();
        assert!(
            fresh
                .configure_session("same-provider", "b", None, Some("fast"))
                .is_err()
        );
        let state = fresh.configurations.lock().unwrap();
        assert!(state.verify_prompt("same-provider").is_err());
        assert!(
            state
                .current("same-provider")
                .unwrap()
                .get("configOptions")
                .is_none()
        );
    }
}
