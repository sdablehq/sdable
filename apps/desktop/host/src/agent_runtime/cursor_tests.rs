#![cfg(test)]
use super::*;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[cfg(unix)]
#[test]
fn profile_authenticates_after_initialize_before_opening_a_session() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-auth-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-cursor-acp.mjs");
    let log = root.join("requests.log");
    fs::write(
            &cli,
            r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const rl = createInterface({ input: process.stdin });
let authenticated = false;
const configOptions = (value = "auto") => [{id:"model",category:"model",type:"select",currentValue:value,options:[{value:"auto",name:"Auto"}]}];
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
rl.on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentCapabilities: { loadSession: true },
      authMethods: [{ id: 'cursor_login', name: 'Cursor Login' }]
    }});
  } else if (request.method === 'authenticate') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.methodId + '\n');
    authenticated = request.params.methodId === 'cursor_login';
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  } else if (request.method === 'session/new') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + '\n');
    if (authenticated) {
      send({ jsonrpc: '2.0', id: request.id, result: { sessionId: 'cursor:one', configOptions:configOptions(), modes: {currentModeId:'agent', availableModes:[{id:'agent'},{id:'ask'}]} } });
    } else {
      send({ jsonrpc: '2.0', id: request.id, error: { code: -32000, message: 'Authentication required' } });
    }
  } else if (request.method === 'session/load') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.sessionId + '\n');
    send({ jsonrpc: '2.0', id: request.id, result: { configOptions:configOptions(), modes: {currentModeId:'agent', availableModes:[{id:'agent'},{id:'ask'}]} } });
  } else if (request.method === 'session/set_config_option') {
    send({jsonrpc:'2.0',id:request.id,result:{configOptions:configOptions(request.params.value)}});
  } else if (request.method === 'session/set_mode') {
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  }
});
"#,
        )
        .expect("fake Cursor ACP runtime");
    let mut permissions = fs::metadata(&cli)
        .expect("Cursor ACP metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).expect("make Cursor ACP executable");
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let host = AcpHost::start(config).expect("start Cursor ACP host");
    let server = host
        .ensure_server("auto", agents::AgentPermissionMode::RequestApproval)
        .expect("authenticate Cursor ACP server");
    let session_id = server
        .new_session(
            &root,
            "auto",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, _| Ok(()),
        )
        .expect("open authenticated Cursor session");
    assert_eq!(session_id, "cursor:one");
    let loaded = server
        .open_session(
            Some("cursor:existing"),
            &root,
            "auto",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, _| Ok(()),
        )
        .expect("load authenticated Cursor session");
    assert_eq!(loaded, "cursor:existing");
    assert_eq!(
        fs::read_to_string(&log).expect("Cursor ACP request log"),
        "authenticate:cursor_login\nsession/new\nsession/load:cursor:existing\n"
    );
    drop(server);
    drop(host);
    temporary_root
        .close()
        .expect("temporary Cursor ACP cleanup");
}

#[cfg(unix)]
fn cursor_parameterized_fixture(root: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let cli = root.join("fake-cursor-parameterized.mjs");
    let log = root.join("parameterized.log");
    fs::write(
        &cli,
        r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const log = process.env.CURSOR_ACP_LOG;
const flat = process.env.CURSOR_ACP_FLAT === '1';
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
const fail = (id, message) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32000,message}})+'\n');
const ids = ['default','grok-4.7','gpt-5.4','deepseek-v41-flash-1017','mismatch'];
const stale = process.env.CURSOR_ACP_STALE === '1';
const discovered = stale ? [...ids, 'stale-model'] : ids;
const names = {default:'Auto','grok-4.7':'Grok 4.7','gpt-5.4':'GPT 5.4','deepseek-v41-flash-1017':'DeepSeek V4.1 Flash 1017',mismatch:'Mismatch','stale-model':'Stale model'};
const defaults = {
 'grok-4.7': {context:'256k', reasoning_effort:'high', fast:'true'},
 'gpt-5.4': {reasoning:'medium', fast:'false'},
 'deepseek-v41-flash-1017': {reasoning_effort:'high'},
 mismatch: {reasoning_effort:'high', fast:'false'},
 default: {},
};
let model = 'default';
let values = {};
const modelOptions = () => flat
 ? [{value:'default[]',name:'Auto'},{value:'grok-4.7[reasoning_effort=high,fast=true]',name:'grok-4.7'},{value:'gpt-5.6-sol-high-fast',name:'GPT-5.6 Sol High Fast'}]
 : ids.map(id=>({value:id,name:names[id]}));
const parametersFor = (target, currentValues) => {
 const select=(id,name,current,values)=>({id,name,category:id==='fast'||id==='context'?'model_config':'thought_level',type:'select',currentValue:current,options:values.map(value=>({value,name:value}))});
 if (flat) return [];
 if (target==='grok-4.7') return [
  select('context','Context',currentValues.context,['256k','500k']),
  select('reasoning_effort','Reasoning Effort',currentValues.reasoning_effort,['low','medium','high','xhigh']),
  select('fast','Fast',currentValues.fast,['false','true']),
 ];
 if (target==='gpt-5.4') return [
  select('reasoning','Reasoning',currentValues.reasoning,['low','medium','high']),
  select('fast','Fast',currentValues.fast,['false','true']),
 ];
 if (target==='deepseek-v41-flash-1017') return [
  select('reasoning_effort','Reasoning Effort',currentValues.reasoning_effort,['none','low','medium','high','max']),
 ];
 if (target==='mismatch') return [
  select('reasoning_effort','Reasoning Effort',currentValues.reasoning_effort,['low','high']),
  select('fast','Fast',currentValues.fast,['false','true']),
 ];
 return [];
};
const parameterOptions = () => parametersFor(model, values);
const options = () => [
 {id:'mode',name:'Mode',category:'mode',type:'select',currentValue:'agent',options:[{value:'agent',name:'Agent'},{value:'plan',name:'Plan'}]},
 {id:'model',name:'Model',category:'model',type:'select',currentValue:flat ? (model==='default'?'default[]':model) : model,options:modelOptions()},
 ...parameterOptions(),
];
const modes = () => ({currentModeId:'agent',availableModes:[{id:'agent',name:'Agent'},{id:'plan',name:'Plan'}]});
createInterface({input:process.stdin}).on('line',line=>{
 const r = JSON.parse(line);
 const entry = {method:r.method};
 if (r.params && r.params.configId) entry.configId = r.params.configId;
 if (r.params && 'value' in r.params) entry.value = r.params.value;
 if (r.params && r.params.type) entry.type = r.params.type;
 appendFileSync(log, JSON.stringify(entry) + '\n');
 if (r.method==='initialize') {
  const picker = r.params?.clientCapabilities?._meta?.parameterizedModelPicker;
  appendFileSync(log, 'picker:' + String(picker) + '\n');
  send(r.id,{protocolVersion:1,agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}},authMethods:[{id:'cursor_login',name:'Cursor Login'}]});
 } else if (r.method==='authenticate') {
  send(r.id,{});
 } else if (r.method==='cursor/list_available_models') {
  if (process.env.CURSOR_ACP_NO_EXT === '1') return fail(r.id,'Method not found');
  send(r.id,{models:discovered.map(id=>({value:id,name:names[id],configOptions:parametersFor(id,{...defaults[id]})}))});
 } else if (r.method==='session/new') {
  send(r.id,{sessionId:'cursor:catalog',configOptions:options(),models:{currentModelId:model,availableModels:modelOptions()},modes:modes()});
 } else if (r.method==='session/set_config_option') {
  if (r.params.configId==='model') {
   if (!flat && !ids.includes(r.params.value)) return fail(r.id,'invalid model value: '+r.params.value);
   model = r.params.value;
   values = {...(defaults[model] || {})};
  } else if (!flat && !(r.params.configId in values)) {
   return fail(r.id,'unknown config option: '+r.params.configId);
  } else if (model!=='mismatch' || r.params.configId!=='fast') {
   values[r.params.configId] = r.params.value;
  }
  send(r.id,{configOptions:options()});
 } else if (r.method==='session/set_mode') {
  send(r.id,{});
 } else if (r.method==='session/close') {
  send(r.id,{});
 } else if (r.method==='session/prompt') {
  appendFileSync(log,'prompt\n');
  send(r.id,{stopReason:'end_turn'});
 } else {
  fail(r.id,'unexpected request: '+r.method);
 }
});
"#,
    )
    .expect("fake parameterized Cursor ACP runtime");
    let mut permissions = fs::metadata(&cli)
        .expect("Cursor ACP metadata")
        .permissions();
    #[cfg(unix)]
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).expect("make Cursor ACP executable");
    (cli, log)
}

#[cfg(unix)]
fn cursor_parameterized_server(
    cli: &Path,
    log: &Path,
    flat: bool,
    no_extension: bool,
    stale: bool,
) -> (tempfile::TempDir, AcpServer) {
    let config_root = cli.parent().expect("fixture root");
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        cli,
        &config_root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("CURSOR_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    if flat {
        config
            .environment
            .insert("CURSOR_ACP_FLAT".to_string(), "1".into());
    }
    if no_extension {
        config
            .environment
            .insert("CURSOR_ACP_NO_EXT".to_string(), "1".into());
    }
    if stale {
        config
            .environment
            .insert("CURSOR_ACP_STALE".to_string(), "1".into());
    }
    let server = AcpServer::start(
        &config,
        "default",
        agents::AgentPermissionMode::RequestApproval,
    )
    .expect("start parameterized Cursor ACP");
    let directory = tempfile::Builder::new()
        .prefix("cursor-catalog-root-")
        .tempdir()
        .expect("catalog cwd");
    (directory, server)
}

#[cfg(unix)]
#[test]
fn cursor_catalog_lists_parameterized_models_without_reading_parameters() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (directory, server) = cursor_parameterized_server(&cli, &log, false, false, false);
    let models = server
        .discover_model_catalog(directory.path())
        .expect("Cursor parameterized catalog");
    assert_eq!(
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>(),
        [
            "default",
            "grok-4.7",
            "gpt-5.4",
            "deepseek-v41-flash-1017",
            "mismatch"
        ]
    );
    assert_eq!(models[1].name, "Grok 4.7");
    assert_eq!(models[0].id, "default");
    assert!(models[0].is_default);
    assert!(
        models.iter().all(|model| {
            model.supported_reasoning_efforts.is_empty()
                && model.supported_service_tiers.is_empty()
                && model.default_reasoning_effort.is_none()
                && model.default_service_tier.is_none()
        }),
        "the on-demand model list must not read per-model parameters: {models:?}"
    );
    let requests = fs::read_to_string(&log).unwrap();
    assert!(requests.contains("picker:true"), "{requests}");
    assert!(
        requests.contains("cursor/list_available_models"),
        "the model list uses the official extension: {requests}"
    );
    assert!(
        !requests.contains("session/set_config_option"),
        "opening the model menu must not probe each model's parameters: {requests}"
    );
}

#[cfg(unix)]
#[test]
fn cursor_session_level_catalog_lists_models_without_switching_sessions() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (directory, server) = cursor_parameterized_server(&cli, &log, false, true, false);
    let models = server
        .discover_model_catalog(directory.path())
        .expect("Cursor session-level catalog");
    assert_eq!(
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>(),
        [
            "default",
            "grok-4.7",
            "gpt-5.4",
            "deepseek-v41-flash-1017",
            "mismatch"
        ]
    );
    assert!(
        models.iter().all(|model| {
            model.supported_reasoning_efforts.is_empty() && model.supported_service_tiers.is_empty()
        }),
        "the fallback lists the session's model select without reading parameters"
    );
    let requests = fs::read_to_string(&log).unwrap();
    assert!(
        !requests.contains("session/set_config_option"),
        "the fallback must not switch the discovery session per model: {requests}"
    );
}

#[cfg(unix)]
#[test]
fn cursor_selected_model_parameters_come_from_a_parameterized_session() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (directory, server) = cursor_parameterized_server(&cli, &log, false, false, false);
    fs::write(&log, "").unwrap();
    let grok = server
        .read_model_parameters(
            directory.path(),
            "grok-4.7",
            "grok-4.7",
            "Grok 4.7".into(),
            None,
            false,
        )
        .expect("Cursor selected model parameters");
    assert_eq!(
        grok.supported_reasoning_efforts,
        ["low", "medium", "high", "xhigh"]
    );
    assert_eq!(grok.default_reasoning_effort.as_deref(), Some("high"));
    assert_eq!(grok.supported_service_tiers, ["fast"]);
    assert_eq!(grok.default_service_tier.as_deref(), Some("fast"));
    let requests = fs::read_to_string(&log).unwrap();
    assert!(
        requests.contains("\"method\":\"session/new\""),
        "reading parameters opens a parameterized session: {requests}"
    );
    assert!(
        requests.contains("\"configId\":\"model\"") && requests.contains("\"value\":\"grok-4.7\""),
        "the selected model is applied to the session: {requests}"
    );
    assert!(
        requests.contains("\"method\":\"session/close\""),
        "the temporary parameter session is closed: {requests}"
    );
    assert!(!requests.contains("prompt"), "{requests}");
}

#[cfg(unix)]
#[test]
fn cursor_formal_session_missing_a_discovered_value_fails_before_prompt() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (directory, server) = cursor_parameterized_server(&cli, &log, false, false, true);
    let models = server
        .discover_model_catalog(directory.path())
        .expect("Cursor catalog with a stale value");
    assert!(models.iter().any(|model| model.id == "stale-model"));
    server
        .request(
            "session/new",
            json!({
                "cwd": directory.path(),
                "additionalDirectories": [],
                "mcpServers": [],
            }),
        )
        .unwrap();
    fs::write(&log, "").unwrap();
    let error = server
        .configure_session("cursor:catalog", "stale-model", None, None)
        .expect_err("a catalog value missing from the formal session must fail");
    let failure = sdable_core::error::ErrorScope::named("agentSessionConfigFailed").capture(error);
    assert!(
        failure.technical_detail.contains("stale-model"),
        "{failure:?}"
    );
    assert!(!fs::read_to_string(&log).unwrap().contains("prompt"));
}

#[cfg(unix)]
#[test]
fn cursor_flat_options_stay_indivisible_without_inferred_capabilities() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (directory, server) = cursor_parameterized_server(&cli, &log, true, true, false);
    let models = server
        .discover_model_catalog(directory.path())
        .expect("Cursor flat catalog");
    assert_eq!(
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>(),
        [
            "default[]",
            "grok-4.7[reasoning_effort=high,fast=true]",
            "gpt-5.6-sol-high-fast"
        ]
    );
    assert!(
        models
            .iter()
            .all(|model| model.supported_reasoning_efforts.is_empty())
    );
    assert!(
        models
            .iter()
            .all(|model| model.supported_service_tiers.is_empty())
    );
}

#[cfg(unix)]
#[test]
fn cursor_configuration_applies_model_then_native_parameters() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (_directory, server) = cursor_parameterized_server(&cli, &log, false, false, false);
    server.request("session/new", json!({})).unwrap();
    fs::write(&log, "").unwrap();
    server
        .configure_session("cursor:catalog", "gpt-5.4", Some("low"), Some("fast"))
        .expect("configure gpt");
    let entries = |path: &Path| -> Vec<Value> {
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };
    let requests = entries(&log);
    assert_eq!(
        requests
            .iter()
            .map(|entry| (
                entry["method"].as_str(),
                entry["configId"].as_str(),
                entry["value"].as_str()
            ))
            .collect::<Vec<_>>(),
        [
            (
                Some("session/set_config_option"),
                Some("model"),
                Some("gpt-5.4")
            ),
            (
                Some("session/set_config_option"),
                Some("reasoning"),
                Some("low")
            ),
            (
                Some("session/set_config_option"),
                Some("fast"),
                Some("true")
            ),
            (Some("session/set_mode"), None, None),
        ]
    );
    assert_eq!(
        requests[2]["value"],
        Value::String("true".into()),
        "Cursor's declared fast select keeps its native string type"
    );
    assert!(!fs::read_to_string(&log).unwrap().contains("prompt"));
    server
        .configure_session("cursor:catalog", "gpt-5.4", Some("low"), Some("fast"))
        .expect("reuse confirmed configuration");
    assert_eq!(entries(&log), requests);
    server
        .configure_session("cursor:catalog", "grok-4.7", Some("xhigh"), None)
        .expect("configure grok with standard speed");
    let switched = entries(&log);
    assert_eq!(
        switched[requests.len()..]
            .iter()
            .map(|entry| (entry["configId"].as_str(), entry["value"].as_str()))
            .collect::<Vec<_>>(),
        [
            (Some("model"), Some("grok-4.7")),
            (Some("reasoning_effort"), Some("xhigh")),
            (Some("fast"), Some("false")),
            (None, None),
        ]
    );
    server
        .configure_session(
            "cursor:catalog",
            "deepseek-v41-flash-1017",
            Some("max"),
            None,
        )
        .expect("configure deepseek effort");
    let deepseek = entries(&log);
    assert_eq!(
        deepseek[switched.len()..]
            .iter()
            .map(|entry| (entry["configId"].as_str(), entry["value"].as_str()))
            .collect::<Vec<_>>(),
        [
            (Some("model"), Some("deepseek-v41-flash-1017")),
            (Some("reasoning_effort"), Some("max")),
            (None, None),
        ],
        "a model without a declared fast option receives no speed request"
    );
    let before_rejection = entries(&log).len();
    let error = server
        .configure_session(
            "cursor:catalog",
            "deepseek-v41-flash-1017",
            Some("max"),
            Some("fast"),
        )
        .expect_err("undeclared speed must fail");
    let failure = sdable_core::error::ErrorScope::named("agentSessionConfigFailed").capture(error);
    assert!(
        failure.technical_detail.contains("service tier"),
        "{failure:?}"
    );
    assert_eq!(entries(&log).len(), before_rejection);
}

#[cfg(unix)]
#[test]
fn cursor_configuration_rejects_an_unconfirmed_native_value_before_prompt() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let (_directory, server) = cursor_parameterized_server(&cli, &log, false, false, false);
    server.request("session/new", json!({})).unwrap();
    fs::write(&log, "").unwrap();
    let error = server
        .configure_session("cursor:catalog", "mismatch", Some("high"), Some("fast"))
        .expect_err("unconfirmed fast value must fail");
    let failure = sdable_core::error::ErrorScope::named("agentSessionConfigFailed").capture(error);
    assert!(failure.technical_detail.contains("fast"), "{failure:?}");
    let requests = fs::read_to_string(&log).unwrap();
    assert!(!requests.contains("prompt"), "{requests}");
    server
        .configure_session("cursor:catalog", "mismatch", Some("high"), None)
        .expect("reselecting the standard speed confirms the latest configuration");
}

#[cfg(unix)]
#[test]
fn cursor_without_the_required_method_fails_closed_before_opening_a_session() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-auth-missing-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-cursor-acp.mjs");
    fs::write(
        &cli,
        r#"#!/usr/bin/env node
import { createInterface } from 'node:readline';
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
createInterface({ input: process.stdin }).on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentCapabilities: { loadSession: true },
      authMethods: [{ id: 'other_login', name: 'Other Login' }]
    }});
  }
});
"#,
    )
    .expect("fake Cursor ACP runtime");
    let mut permissions = fs::metadata(&cli)
        .expect("Cursor ACP metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).expect("make Cursor ACP executable");
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    let host = AcpHost::start(config).expect("start Cursor ACP host");
    let error = match host.ensure_server("auto", agents::AgentPermissionMode::RequestApproval) {
        Ok(_) => panic!("unadvertised Cursor login must fail closed"),
        Err(error) => error,
    };
    assert!(
        error
            .as_error()
            .to_string()
            .contains("did not advertise authentication method cursor_login"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
    drop(host);
    temporary_root
        .close()
        .expect("temporary Cursor ACP cleanup");
}

#[cfg(unix)]
#[test]
fn cursor_draft_model_session_is_handed_to_the_first_turn() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.path().join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("CURSOR_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let host = AcpHost::start(config).expect("start Cursor ACP host");
    let project = sdable_core::ProjectId::from("draft-project".to_string());
    let session = "turn:draft:open";
    fs::write(&log, "").unwrap();
    let parameters = host
        .prepare_draft_model(
            &project,
            session,
            agents::AgentPermissionMode::RequestApproval,
            root.path(),
            &[],
            "grok-4.7",
            "Grok 4.7".into(),
            None,
            false,
        )
        .expect("prepare the draft model session");
    assert_eq!(
        parameters.supported_reasoning_efforts,
        ["low", "medium", "high", "xhigh"]
    );
    assert_eq!(parameters.default_reasoning_effort.as_deref(), Some("high"));
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            session,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root.path(),
                prompt: "first message",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: Some("grok-4.7"),
                reasoning_effort: Some("xhigh"),
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("first Turn reuses the prepared draft session");
    assert!(output.provider_session_id.is_some());
    let requests = fs::read_to_string(&log).unwrap();
    assert_eq!(
        requests.matches("\"method\":\"session/new\"").count(),
        1,
        "the draft model session must be reused for the first Turn: {requests}"
    );
    assert!(
        !requests.contains("session/load") && !requests.contains("session/resume"),
        "the same native session must be handed over without replacement: {requests}"
    );
    assert_eq!(
        requests.matches("\"method\":\"session/prompt\"").count(),
        1,
        "{requests}"
    );
    drop(host);
    root.close().expect("Cursor draft cleanup");
}

#[cfg(unix)]
#[test]
fn cursor_exit_closes_a_prepared_draft_session_and_its_process() {
    let root = tempfile::tempdir().unwrap();
    let (cli, log) = cursor_parameterized_fixture(root.path());
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.path().join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("CURSOR_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config, Arc::clone(&owners)).expect("start Cursor ACP host");
    let project = sdable_core::ProjectId::from("exit-project".to_string());
    host.prepare_draft_model(
        &project,
        "turn:exit:open",
        agents::AgentPermissionMode::RequestApproval,
        root.path(),
        &[],
        "grok-4.7",
        "Grok 4.7".into(),
        None,
        false,
    )
    .expect("prepare the draft model session");
    let server = host
        .servers
        .lock()
        .unwrap()
        .get("turn:exit:open")
        .cloned()
        .expect("prepared draft connection");
    owners
        .request_stop(crate::control_plane::shutdown::StopMode::Normal)
        .expect("exit admission")
        .wait_settled_with(Instant::now() + Duration::from_secs(10), |_| Ok(()))
        .failures
        .is_empty()
        .then_some(())
        .expect("prepared draft connection closes without failures");
    assert!(server.process.is_settled());
    let requests = fs::read_to_string(&log).unwrap();
    assert!(
        requests.contains("\"method\":\"session/close\""),
        "the prepared native session is closed through the negotiated protocol: {requests}"
    );
    drop(host);
    root.close().expect("Cursor exit cleanup");
}

#[cfg(unix)]
#[test]
fn cursor_exit_closes_a_connection_waiting_for_session_new() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let cli = root.path().join("pending-session.mjs");
    let log = root.path().join("pending-session.log");
    fs::write(
        &cli,
        r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const log = process.env.CURSOR_ACP_LOG;
const send = (id, result) => process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
  const r = JSON.parse(line);
  if (r.method === 'initialize') send(r.id, {protocolVersion:1,agentCapabilities:{loadSession:true},authMethods:[{id:'cursor_login',name:'Cursor Login'}]});
  else if (r.method === 'authenticate') send(r.id, {});
  else if (r.method === 'session/new') appendFileSync(log, 'session/new\n');
  else if (r.method === 'session/close') send(r.id, {});
});
"#,
    )
    .unwrap();
    let mut permissions = fs::metadata(&cli).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).unwrap();
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.path().join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("CURSOR_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let owners = Arc::new(AcpProcessOwners::default());
    let host = Arc::new(AcpHost::start_owned(config, Arc::clone(&owners)).unwrap());
    let project = sdable_core::ProjectId::from("pending-exit-project".to_string());
    let worker = {
        let host = Arc::clone(&host);
        let cwd = root.path().to_path_buf();
        std::thread::spawn(move || {
            host.prepare_draft_model(
                &project,
                "turn:pending-exit:open",
                agents::AgentPermissionMode::RequestApproval,
                &cwd,
                &[],
                "grok-4.7",
                "Grok 4.7".into(),
                None,
                false,
            )
        })
    };
    for _ in 0..500 {
        if fs::read_to_string(&log).is_ok_and(|value| value.contains("session/new")) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let report = owners
        .request_stop(crate::control_plane::shutdown::StopMode::Normal)
        .expect("exit admission")
        .wait_settled_with(Instant::now() + Duration::from_secs(10), |_| Ok(()));
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(report.pending.is_empty(), "{:?}", report.pending);
    assert!(
        worker.join().unwrap().is_err(),
        "the pending session/new must end without a confirmed session"
    );
    drop(host);
    root.close().expect("pending session cleanup");
}
