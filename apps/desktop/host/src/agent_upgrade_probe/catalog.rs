use super::*;
use tauri::Listener;

mod builtin;
mod local_failures;

pub(super) fn builtin(app: &tauri::AppHandle, root: &Path, step: &str) {
    builtin::run(app, root, step);
}

pub(super) fn malformed(app: &tauri::AppHandle, root: &Path) {
    local_failures::run(app, root, "bad-options");
}

pub(super) fn local(app: &tauri::AppHandle, root: &Path, step: &str) {
    local_failures::run(app, root, step);
}

const REFUSAL: &str = "catalog initialization refused";
const PEER: &str = r#"#!/usr/bin/env node
import {createInterface} from 'node:readline';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
const healthy=process.argv.includes('--healthy');
const malformed=process.argv.includes('--malformed');
const local=process.argv.includes('--catalog-local');
const adapter=local?'catalog-local':malformed?'malformed':healthy?'healthy':'opencode';
const calls=new URL('./'+adapter+'.calls',import.meta.url);
const trace=method=>appendFileSync(calls,method+'\n');
const enabled=name=>existsSync(new URL(name,import.meta.url));
const wait=async stage=>{
 const key='hold-'+stage;
 if(!enabled(key)) return;
 trace('held-'+stage+'-'+(process.env.PROBE_B?'B':'A'));
 const until=Date.now()+5000;
 while(enabled(key)) {
   if(Date.now()>until) throw Error('catalog barrier timed out');
   await new Promise(resolve=>setTimeout(resolve,10));
 }
};
if(process.argv.includes('--version')) {
 trace('--version');
 if(enabled('hold-version')) {
   await wait('version');
   if(enabled('fail-version')) {
     console.error('late version failure');
     process.exit(7);
   }
   console.log('9.9.9');
 } else console.log(process.env.PROBE_B?'1.2.0':'1.0.0');
 process.exit(0);
}
if(process.argv.includes('models')) {
 trace('models');
 console.log('fixture/base\n{}');
 process.exit(0);
}
createInterface({input:process.stdin}).on('line',async line=>{
 const {method,id,params}=JSON.parse(line);
 trace(method);
 if(local || malformed) appendFileSync(new URL('./catalog.requests',import.meta.url),JSON.stringify({method,id})+'\n');
 if(adapter==='opencode' && enabled('refuse-init') && method==='initialize' && readFileSync(calls,'utf8')==='initialize\ninitialize\n') {
  console.log(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32603,message:'catalog initialization refused'}}));
  return;
 }
 if(method==='session/new') await wait('open');
 if(!healthy && method==='session/new' && enabled('omit-id')) {
  console.log(JSON.stringify({jsonrpc:'2.0',id,result:{}}));
  return;
 }
 if(method==='session/new' && enabled('refuse-open')) {
  console.log(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32603,message:'catalog open refused'}}));
  return;
 }
 if(!healthy && method==='session/close' && enabled('refuse-close')) {
  console.log(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32603,message:'catalog close refused'}}));
  return;
 }
 const result=method==='initialize'
   ? {protocolVersion:1,agentInfo:{name:local?'Catalog Local':malformed?'Malformed':healthy?'Healthy':'OpenCode',version:'1.0.0'},agentCapabilities:{sessionCapabilities:{close:true}}}
   : method==='session/new'
   ? {sessionId:'catalog',configOptions:[{id:'model',category:'model',type:'select',currentValue:'base',options:[{value:'base',name:process.env.PROBE_B?'Base B':'Base'}]}]}
   : {};
 if(malformed && method==='session/new' && enabled('bad-options')) result.configOptions[0].options='not-an-array';
 if(local && (method==='session/new' || method==='session/set_config_option')) {
  const selecting=method==='session/set_config_option';
  if(selecting && (params.sessionId!=='catalog' || params.configId!=='model' || params.value!=='second')) throw Error('unexpected model selection');
  if(selecting && enabled('switch')) {
   console.log(JSON.stringify({jsonrpc:'2.0',id,error:{code:-32042,message:'catalog model switch refused'}}));
   return;
  }
  if(!selecting && enabled('missing')) delete result.configOptions;
  else if(!selecting && enabled('empty')) result.configOptions[0].options=[];
  else if(!selecting || !enabled('invalid')) result.configOptions=[{
    id:'model',category:'model',type:'select',currentValue:selecting?'second':'base',
    options:[{value:'base',name:'Base'},{value:'second',name:'Second'}]
  }];
 }
 console.log(JSON.stringify({jsonrpc:'2.0',id,result}));
});
"#;

fn seed_catalog(state: &RegistryState, root: &Path, adapter_id: &str, name: &str) {
    let peer = root.join("opencode");
    fs::write(&peer, PEER).unwrap();
    fs::set_permissions(&peer, fs::Permissions::from_mode(0o755)).unwrap();
    seed_pair(state, adapter_id, name, &peer, "opencode", &peer);
}

fn seed_pair(
    state: &RegistryState,
    adapter_id: &str,
    name: &str,
    custom: &Path,
    builtin: &str,
    peer: &Path,
) {
    let mut config = state.agent_configuration.verified().unwrap();
    let mut next = config.clone();
    next.custom_agents.push(agents::CustomAgentDefinition {
        id: adapter_id.into(),
        name: name.into(),
        program: custom.to_owned(),
        args: vec![format!("--{adapter_id}")],
        env: Default::default(),
    });
    config.commit(next).unwrap();
    let entries = json!({"entries":{(format!("{builtin}:{builtin}-cli")):{"command":peer,"version":"1.0.0"}}});
    let mut confirmations = state.agent_availability_confirmations.verified().unwrap();
    confirmations
        .commit(serde_json::from_value(entries).unwrap())
        .unwrap();
    let mut metadata = state.agent_metadata.lock().unwrap();
    for adapter in [builtin, adapter_id] {
        let identity = confirmations.runtime_identity(&config, adapter).unwrap();
        metadata
            .record_initialized_runtime(adapter, &config, identity)
            .unwrap();
    }
    metadata.persist(&state.agent_metadata_path).unwrap();
}

fn warning<'a>(catalog: &'a Value, adapter: &str) -> &'a Value {
    let row = catalog["connectionLayers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["adapter"] == adapter)
        .unwrap();
    &row["connectionWarning"]
}

fn switch_during_refresh(
    app: &tauri::AppHandle,
    root: &Path,
    adapter: &str,
    stage: &str,
) -> Result<(), crate::response::CommandError> {
    let select = |command| {
        crate::commands::node_runtime::select_node_runtime(app.clone(), app.state(), Some(command))
    };
    drive(app, select(std::env::var("SDABLE_TEST_NODE").unwrap())).unwrap();
    let calls = root.join(format!("{adapter}.calls"));
    let start = fs::read_to_string(&calls).unwrap().len();
    let held = root.join(format!("hold-{stage}"));
    fs::write(&held, "").unwrap();
    drive(app, async {
        let refresh =
            agent_model_discovery::refresh_agent_models(app.clone(), app.state(), adapter.into());
        let (result, ()) = tokio::join!(refresh, async {
            let deadline = Instant::now() + Duration::from_secs(5);
            let marker = format!("held-{stage}-A");
            while !fs::read_to_string(&calls).unwrap()[start..].contains(&marker) {
                assert!(
                    Instant::now() < deadline,
                    "{adapter} did not pause at {stage}"
                );
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            select(root.join("node").display().to_string())
                .await
                .unwrap();
            fs::remove_file(held).unwrap();
        });
        result
    })
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path) {
    fs::write(root.join("refuse-init"), "").unwrap();
    check_catalog(app, root, false);
}

pub(super) fn startup(app: &tauri::AppHandle, root: &Path) {
    fs::write(root.join("omit-id"), "").unwrap();
    check_catalog(app, root, true);
}

fn observe_diagnostics(app: &tauri::AppHandle) -> Arc<Mutex<Vec<String>>> {
    task_supervisor::install(app);
    let events = Arc::new(Mutex::new(Vec::new()));
    let observed = events.clone();
    app.listen("sdable-host-diagnostics-changed", move |event| {
        observed.lock().unwrap().push(event.payload().to_owned());
    });
    events
}

fn settled_catalog(app: &tauri::AppHandle) -> Value {
    settle_tasks(app);
    serde_json::to_value(drive(app, agent_connection::get_agent_catalog(app.state())).unwrap())
        .unwrap()
}

fn settle_tasks(app: &tauri::AppHandle) {
    let owner = task_supervisor::supervisor(app).unwrap();
    assert!(
        drive(
            app,
            owner.wait_settled(Instant::now() + Duration::from_secs(30), false)
        )
        .unwrap()
    );
}

fn check_catalog(app: &tauri::AppHandle, root: &Path, missing_at_startup: bool) {
    let events = observe_diagnostics(app);
    let state = app.state::<RegistryState>();
    seed_catalog(&state, root, "healthy", "Healthy");
    let settle = || settle_tasks(app);
    let catalog = || {
        serde_json::to_value(
            drive(app, agent_connection::get_agent_catalog(state.clone())).unwrap(),
        )
        .unwrap()
    };
    let calls = |adapter: &str| fs::read_to_string(root.join(format!("{adapter}.calls"))).unwrap();
    let projects = || {
        projections_and_capture::list_projects(state.clone())
            .unwrap()
            .len()
    };
    let before = projects();
    agent_model_discovery::start_connections(app.clone());
    settle();
    let failed = catalog();
    let issue = warning(&failed, "opencode");
    let data = &issue["diagnostic"]["data"];
    let context = &data["context"];
    let diagnostic = &failed["modelDiscoveryDiagnostics"]["opencode"]["data"];
    let id = diagnostic["errorId"].as_str().unwrap();
    let assert_isolated = |id: &str| {
        assert_eq!(projects(), before);
        let startup = projections_and_capture::get_startup_diagnostics(app.state());
        assert!(startup.is_empty(), "{startup:?}");
        assert!(events.lock().unwrap().is_empty());
        let display = projections_and_capture::read_host_diagnostics(None).unwrap();
        assert!(display.error.is_none() && !display.has_more);
        assert!(
            !display.content.contains(id)
                && !display.content.contains(REFUSAL)
                && !display.content.contains("catalog open refused")
                && !display.content.contains("omitted its sessionId")
                && !display.content.contains("late version failure")
        );
    };
    let healthy = calls("healthy");
    assert_eq!(
        healthy,
        "initialize\ninitialize\nsession/new\nsession/close\n"
    );
    assert_eq!(failed["modelDiscovery"]["healthy"]["state"], "ready");
    assert_eq!(failed["conversationAvailable"]["healthy"], true);
    assert!(warning(&failed, "healthy").is_null());
    assert_eq!(failed["modelDiscovery"]["opencode"]["state"], "failed");
    assert_eq!(issue["stage"], "protocol", "{issue}");
    assert_eq!(data["errorId"], id);
    assert_eq!(context["agent"], "opencode");
    assert_eq!(context["runtime"], "opencode-cli");
    assert_eq!(context["agentConnectionStage"], "protocol");
    if missing_at_startup {
        assert_eq!(calls("opencode"), "initialize\ninitialize\nsession/new\n");
        assert_eq!(context["acp"]["method"], "session/new");
        assert_eq!(context["acp"]["phase"], "response");
        assert_eq!(context["acp"]["provider"], "OpenCode");
        assert!(context["acp"]["requestId"].is_number());
        assert!(
            issue["detail"]
                .as_str()
                .unwrap()
                .contains("omitted its sessionId")
        );
    } else {
        assert_eq!(calls("opencode"), "initialize\ninitialize\n");
        assert_eq!(context["acp"]["method"], "initialize");
        assert_eq!(context["acp"]["rpcError"]["message"], REFUSAL);
        assert!(issue["detail"].as_str().unwrap().contains(REFUSAL));
    }
    let raw = crate::runtime_log::host_diagnostics::read(None);
    assert!(raw.error.is_none() && !raw.has_more);
    let record = raw
        .content
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|entry| entry["data"]["errorId"] == id && entry["component"] == "agentModelDiscovery")
        .unwrap();
    assert_eq!(record["kind"], "agentConnectionObservation");
    assert_isolated(id);
    print_record(
        if missing_at_startup {
            "catalogStartupMissingSessionId"
        } else {
            "catalogRefusal"
        },
        json!({"openCode":calls("opencode"),"healthy":healthy,
        "modelId":id,"warningId":data["errorId"],"context":context,"detail":issue["detail"],"logKind":record["kind"],
        "events":events.lock().unwrap().len(),"projects":before,"global":0}),
    );
    let refresh = || {
        agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), "opencode".into())
    };
    if missing_at_startup {
        if let Some(path) = std::env::var_os("SDABLE_TEST_CATALOG_LAYER") {
            fs::write(path, serde_json::to_vec(&failed).unwrap()).unwrap();
        }
        fs::remove_file(root.join("omit-id")).unwrap();
        drive(app, refresh()).unwrap();
        settle();
        let recovered = catalog();
        assert_eq!(
            calls("opencode"),
            "initialize\ninitialize\nsession/new\n--version\ninitialize\nsession/new\nsession/close\nmodels\n"
        );
        assert_eq!(calls("healthy"), healthy);
        assert_eq!(recovered["modelDiscovery"]["opencode"]["state"], "ready");
        assert_eq!(recovered["conversationAvailable"]["opencode"], true);
        assert!(warning(&recovered, "opencode").is_null());
        assert!(recovered["modelDiscoveryDiagnostics"]["opencode"].is_null());
        assert_isolated(id);
        print_record(
            "catalogStartupRetry",
            json!({"openCode":calls("opencode"),"healthyUnchanged":true,
           "models":recovered["modelDiscovery"],"warning":warning(&recovered,"opencode"),"global":0}),
        );
        return;
    }
    fs::write(root.join("refuse-open"), "").unwrap();
    let crate::response::CommandError::Failure(error) = drive(app, refresh()).unwrap_err() else {
        panic!("expected catalog access failure")
    };
    settle();
    let refused = catalog();
    let retry_id = error.error_id().unwrap();
    assert_ne!(retry_id, id);
    assert_eq!(error.context["agentConnectionStage"], "protocol");
    assert_eq!(error.context["acp"]["method"], "session/new");
    assert_eq!(
        warning(&refused, "opencode")["diagnostic"]["data"]["errorId"],
        retry_id
    );
    assert_eq!(
        refused["modelDiscoveryDiagnostics"]["opencode"]["data"]["errorId"],
        retry_id
    );
    assert_isolated(retry_id);
    print_record(
        "catalogRetryRefused",
        json!({"id":retry_id,"context":error.context,"global":0}),
    );
    fs::remove_file(root.join("refuse-open")).unwrap();
    fs::write(root.join("omit-id"), "").unwrap();
    let crate::response::CommandError::Failure(missing) = drive(app, refresh()).unwrap_err() else {
        panic!("expected malformed session/new result")
    };
    settle();
    let malformed = catalog();
    let missing_id = missing.error_id().unwrap();
    let local = warning(&malformed, "opencode");
    let rpc = &missing.context["acp"];
    assert_eq!(rpc["method"], "session/new");
    assert_eq!(rpc["phase"], "response");
    assert_eq!(rpc["provider"], "OpenCode");
    assert!(rpc["requestId"].is_number());
    assert_eq!(local["stage"], "protocol");
    assert_eq!(local["diagnostic"]["data"]["errorId"], missing_id);
    assert_eq!(
        malformed["modelDiscoveryDiagnostics"]["opencode"]["data"]["errorId"],
        missing_id
    );
    assert!(missing.technical_detail.contains("omitted its sessionId"));
    assert_isolated(missing_id);
    print_record(
        "catalogMissingSessionId",
        json!({"id":missing_id,"context":missing.context,"detail":missing.technical_detail,"global":0}),
    );
    fs::remove_file(root.join("omit-id")).unwrap();
    drive(app, refresh()).unwrap();
    settle();
    let ready = catalog();
    assert_eq!(
        calls("opencode"),
        "initialize\ninitialize\n--version\ninitialize\nsession/new\n--version\ninitialize\nsession/new\n--version\ninitialize\nsession/new\nsession/close\nmodels\n"
    );
    assert_eq!(calls("healthy"), healthy);
    assert_eq!(ready["modelDiscovery"]["opencode"]["state"], "ready");
    assert_eq!(ready["conversationAvailable"]["opencode"], true);
    assert!(warning(&ready, "opencode").is_null());
    assert!(ready["modelDiscoveryDiagnostics"]["opencode"].is_null());
    assert_isolated(retry_id);
    print_record(
        "catalogRetry",
        json!({"openCode":calls("opencode"),"healthyUnchanged":true,
        "models":ready["modelDiscovery"],"warning":warning(&ready,"opencode"),"global":0}),
    );
    let node = root.join("node");
    fs::write(
        &node,
        "#!/bin/sh\nPROBE_B=1 exec \"$SDABLE_TEST_NODE\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    switch_during_refresh(app, root, "opencode", "version").unwrap();
    settle();
    let version = || {
        state
            .agent_availability_confirmations
            .verified()
            .unwrap()
            .entries["opencode:opencode-cli"]
            .version
            .clone()
            .unwrap()
    };
    assert_eq!(version(), "1.0.0");
    assert_eq!(catalog()["entries"]["opencode"]["version"], "1.0.0");
    drive(app, refresh()).unwrap();
    settle();
    assert_eq!(version(), "1.2.0");
    assert_eq!(catalog()["entries"]["opencode"]["version"], "1.2.0");
    assert_isolated(retry_id);
    print_record(
        "catalogVersion",
        json!({"discarded":"9.9.9","current":version()}),
    );
    for (adapter, stage, failure) in [
        ("opencode", "version", Some("fail-version")),
        ("opencode", "open", None),
        ("opencode", "open", Some("refuse-open")),
        ("healthy", "open", None),
        ("healthy", "open", Some("refuse-open")),
    ] {
        if let Some(flag) = failure {
            fs::write(root.join(flag), "").unwrap();
        }
        switch_during_refresh(app, root, adapter, stage).unwrap();
        settle();
        let stale = catalog();
        assert_eq!(stale["modelDiscovery"][adapter]["state"], "pending");
        assert!(
            stale["entries"][adapter]["models"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(warning(&stale, adapter).is_null());
        assert!(stale["modelDiscoveryDiagnostics"][adapter].is_null());
        assert_isolated(missing_id);
        if let Some(flag) = failure {
            fs::remove_file(root.join(flag)).unwrap();
        }
        drive(
            app,
            agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), adapter.into()),
        )
        .unwrap();
        settle();
        let retried = catalog();
        assert_eq!(retried["modelDiscovery"][adapter]["state"], "ready");
        assert!(warning(&retried, adapter).is_null());
        if adapter == "healthy" {
            assert_eq!(retried["entries"][adapter]["models"][0]["name"], "Base B");
        } else {
            assert_eq!(version(), "1.2.0");
        }
        assert_isolated(missing_id);
        print_record(
            "catalogNodeChanged",
            json!({"adapter":adapter,"stage":stage,"failure":failure,"discarded":stale["modelDiscovery"][adapter],"retry":retried["modelDiscovery"][adapter],"global":0}),
        );
    }
    let healthy = calls("healthy");
    fs::write(root.join("refuse-close"), "").unwrap();
    let crate::response::CommandError::Failure(stale_close) =
        switch_during_refresh(app, root, "opencode", "open").unwrap_err()
    else {
        panic!("expected independent cleanup failure after Node change")
    };
    settle();
    let stale_close_id = stale_close.error_id().unwrap();
    assert_eq!(stale_close.context["acp"]["method"], "session/close");
    assert_eq!(catalog()["modelDiscovery"]["opencode"]["state"], "pending");
    assert!(warning(&catalog(), "opencode").is_null());
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.contains(stale_close_id))
    );
    assert!(
        projections_and_capture::get_startup_diagnostics(app.state())
            .iter()
            .any(|d| d.id == stale_close_id)
    );
    print_record(
        "catalogStaleCleanup",
        json!({"global":stale_close_id,"context":stale_close.context}),
    );
    let crate::response::CommandError::Failure(close) = drive(app, refresh()).unwrap_err() else {
        panic!("expected catalog cleanup failure")
    };
    settle();
    let close_id = close.error_id().unwrap();
    assert!(
        close.technical_detail.contains("catalog close refused"),
        "{close:?}"
    );
    assert!(warning(&catalog(), "opencode").is_null());
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.contains(close_id))
    );
    assert!(
        projections_and_capture::get_startup_diagnostics(app.state())
            .iter()
            .any(|d| d.id == close_id)
    );
    assert!(
        projections_and_capture::read_host_diagnostics(None)
            .unwrap()
            .content
            .contains(close_id)
    );
    assert_eq!(calls("healthy"), healthy);
    print_record(
        "catalogCleanupFailure",
        json!({"global":close_id,"events":events.lock().unwrap().len()}),
    );
}
