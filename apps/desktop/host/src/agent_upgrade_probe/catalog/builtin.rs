use super::*;
use crate::agent_connectors::{
    self,
    test_registry::Registry,
    updates::{ConnectorUpdateBasis, ConnectorUpdateOwner},
};

const SCRIPT: &str = r#"#!/usr/bin/env node
(async()=>{
const fs=await import('node:fs');
const root=ROOT;
const args=process.argv.slice(2).join(' ');
const log=frame=>fs.appendFileSync(root+'/builtin.jsonl',JSON.stringify(frame)+'\n');
const enabled=flag=>fs.existsSync(root+'/'+flag);
if(args==='--version'){
 if(enabled('fail-version')){log({args,status:7});console.error('fixture version refused');process.exit(7)}
 if(enabled('empty-version')){log({args,status:0,stdout:''});process.exit(0)}
 log({args});console.log('1.0.0');process.exit(0)
}
if(args==='login status'){log({args});console.log('Logged in using Fixture');process.exit(0)}
if(args==='models --verbose'){
 const stdout=enabled('empty')?'':'fixture/base\n{}\n';
 log({args,stdout,status:0}); process.stdout.write(stdout); return;
}
const server=args==='app-server --stdio';
const provider=server?'app-server':args==='acp'?'OpenCode':'@agentclientprotocol/codex-acp';
(await import('node:readline')).createInterface({input:process.stdin}).on('line',line=>{
 const {id,method}=JSON.parse(line);
 if(id==null){log({provider,method});return}
 let result={};
 if(method==='initialize') result=server?{userAgent:'fixture'}:{protocolVersion:1,agentInfo:{name:provider,version:'1.12.2'},agentCapabilities:{sessionCapabilities:{close:true}}};
 if(method==='session/new') result={sessionId:'catalog'};
 if(method==='model/list') result={data:enabled('empty')?[]:[{model:'fixture-base',displayName:'Fixture Base',isDefault:true}]};
 const reply=method==='session/close' && enabled('refuse-close')
    ?{jsonrpc:'2.0',id,error:{code:-32603,message:'builtin catalog close refused'}}
    :{jsonrpc:'2.0',id,result};
 log({provider,method,reply});
 console.log(JSON.stringify(reply));
});
})();
"#;

fn install_codex(app: &tauri::AppHandle, target: &Path, script: &str) {
    let node = PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap());
    let npm = node.parent().unwrap().join("npm");
    let registry = Registry::with_node(node.clone());
    registry.publish_entry("codex", "1.12.2", None, script.as_bytes());
    registry.publish_catalog();
    let directory = drive(
        app,
        agent_connectors::npm_directory::read_directory(&registry.configuration, &npm, &node),
    )
    .unwrap();
    let basis = ConnectorUpdateBasis {
        node_digest: "fixture Node".into(),
        selected_client: None,
    };
    let mut owner = ConnectorUpdateOwner::default();
    assert!(
        owner.begin(
            1,
            ["codex", "claude"]
                .map(|id| (id.to_owned(), basis.clone()))
                .into()
        )
    );
    assert!(owner.finish(1, 1, target, Ok(directory), 0));
    let updates = owner.snapshot();
    let candidate = updates
        .iter()
        .find(|item| item.adapter == "codex")
        .unwrap()
        .candidate
        .as_ref()
        .unwrap_or_else(|| panic!("no candidate {updates:?}"));
    drive(
        app,
        agent_connectors::install_selected(
            target,
            candidate,
            &registry.configuration,
            &npm,
            &node,
            move || Ok(basis.clone()),
            |publish| publish(),
        ),
    )
    .unwrap();
}

fn readback(app: &tauri::AppHandle) -> Value {
    let startup = projections_and_capture::get_startup_diagnostics(app.state());
    let display = projections_and_capture::read_host_diagnostics(None).unwrap();
    let raw = crate::runtime_log::host_diagnostics::read(None);
    json!({"startup":startup,"display":display,"raw":raw})
}

fn observe(
    app: &tauri::AppHandle,
    root: &Path,
    adapter: &str,
    phase: &str,
    events: &Mutex<Vec<String>>,
    result: Option<&Result<(), crate::response::CommandError>>,
) -> (Value, Value) {
    let catalog = settled_catalog(app);
    let logs = readback(app);
    let projects = projections_and_capture::list_projects(app.state()).map(|items| items.len());
    let calls = fs::read_to_string(root.join("builtin.jsonl")).unwrap_or_default();
    print_record(
        "builtinCatalog",
        json!({
            "adapter":adapter,"phase":phase,"calls":calls,"result":result,
            "warning":warning(&catalog,adapter),"models":catalog["modelDiscovery"],
            "projects":projects,"available":catalog["conversationAvailable"],"connections":catalog["connectionStates"],
            "diagnostic":catalog["modelDiscoveryDiagnostics"][adapter],
            "healthy":fs::read_to_string(root.join("healthy.calls")).unwrap_or_default(),
            "events":events.lock().unwrap().clone(),"logs":logs
        }),
    );
    projects.unwrap();
    (catalog, logs)
}

fn check_local(catalog: &Value, logs: &Value, adapter: &str, stage: &str) -> String {
    let data = &catalog["modelDiscoveryDiagnostics"][adapter]["data"];
    let id = data["errorId"].as_str().unwrap();
    let issue = warning(catalog, adapter);
    assert_eq!(catalog["modelDiscovery"][adapter]["state"], "failed");
    assert_eq!(catalog["conversationAvailable"][adapter], false);
    assert_eq!(catalog["connectionStates"][adapter], "disconnected");
    assert_eq!(issue["stage"], stage, "{issue}");
    assert_eq!(issue["diagnostic"]["data"]["errorId"], id);
    assert_eq!(
        issue["diagnostic"]["data"]["technicalDetail"],
        data["technicalDetail"]
    );
    assert_eq!(data["context"]["agent"], adapter);
    assert_eq!(data["context"]["runtime"], format!("{adapter}-cli"));
    assert_eq!(data["context"]["agentConnectionStage"], stage);
    assert!(!issue["detail"].as_str().unwrap().trim().is_empty());
    let records = logs["raw"]["content"]
        .as_str()
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|row| row["data"]["errorId"] == id)
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0]["kind"], "agentConnectionObservation");
    assert_eq!(records[0]["component"], "agentModelDiscovery");
    id.to_owned()
}

fn check_readback(logs: &Value, local: &[&str], global: Option<&str>) {
    assert_eq!(logs["startup"], json!([]));
    for source in ["raw", "display"] {
        assert!(logs[source]["error"].is_null());
        assert_eq!(logs[source]["hasMore"], false);
    }
    let displayed = logs["display"]["content"].as_str().unwrap();
    for id in local {
        assert!(logs["raw"]["content"].as_str().unwrap().contains(*id));
        assert!(!displayed.contains(*id));
    }
    if let Some(id) = global {
        assert!(displayed.contains(id));
    }
}

fn reopen(app: &tauri::AppHandle, root: &Path) {
    let ids: Vec<String> =
        serde_json::from_slice(&fs::read(root.join("ids.json")).unwrap()).unwrap();
    let logs = readback(app);
    print_record("builtinCatalogReopened", json!({"ids":ids,"logs":logs}));
    let (global, local) = ids.split_last().unwrap();
    check_readback(
        &logs,
        &local.iter().map(String::as_str).collect::<Vec<_>>(),
        Some(global),
    );
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    let export = match step {
        "reopen" => return reopen(app, root),
        "opencode" => "SDABLE_TEST_OPENCODE_LAYER",
        "codex" => "SDABLE_TEST_CODEX_LAYER",
        _ => panic!("unknown builtin catalog step {step}"),
    };
    let events = observe_diagnostics(app);
    let state = app.state::<RegistryState>();
    let cli = root.join(step);
    let healthy = root.join("healthy");
    let script = SCRIPT.replace("ROOT", &json!(root.canonicalize().unwrap()).to_string());
    for (path, source) in [(&cli, script.as_str()), (&healthy, PEER)] {
        fs::write(path, source).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    if step == "codex" {
        install_codex(app, &state.agent_connector_root, &script);
    }
    seed_pair(&state, "healthy", "Healthy", &healthy, step, &cli);
    let projects = || {
        projections_and_capture::list_projects(state.clone())
            .unwrap()
            .len()
    };
    let before = projects();
    let empty = root.join("empty");
    fs::write(&empty, "").unwrap();
    let refresh = || {
        drive(
            app,
            agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), step.into()),
        )
    };
    agent_model_discovery::start_connections(app.clone());
    let (failed, first_logs) = observe(app, root, step, "startup", &events, None);
    let first_id = check_local(&failed, &first_logs, step, "protocol");
    let mut ids = vec![first_id.clone()];
    if step == "opencode" {
        let flag = root.join("empty-version");
        fs::write(&flag, "").unwrap();
        let result = refresh();
        let (snapshot, logs) = observe(app, root, step, "empty-version", &events, Some(&result));
        fs::remove_file(flag).unwrap();
        ids.push(check_local(&snapshot, &logs, step, "runtime"));
        assert!(
            snapshot["modelDiscoveryDiagnostics"][step]["data"]["technicalDetail"]
                .as_str()
                .unwrap()
                .contains("did not report a version")
        );
        check_readback(&logs, &[&ids[0], &ids[1]], None);
    }
    let retry = refresh();
    let (refused, retry_logs) = observe(app, root, step, "retry", &events, Some(&retry));
    if let Some(path) = std::env::var_os(export) {
        fs::write(path, serde_json::to_vec(&refused).unwrap()).unwrap();
    }
    if step == "opencode" {
        let phase = "fail-version";
        let reason = "fixture version refused";
        let flag = root.join(phase);
        fs::write(&flag, "").unwrap();
        let result = refresh();
        let (snapshot, logs) = observe(app, root, step, phase, &events, Some(&result));
        fs::remove_file(flag).unwrap();
        if let Some(path) = std::env::var_os("SDABLE_TEST_OPENCODE_VERSION_LAYER") {
            fs::write(path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
        }
        let id = check_local(&snapshot, &logs, step, "runtime");
        let crate::response::CommandError::Failure(error) = result.unwrap_err() else {
            panic!("expected version refusal")
        };
        assert_eq!(error.error_id(), Some(id.as_str()));
        assert_eq!(error.context["discoveryPhase"], "version");
        assert!(error.technical_detail.contains(reason));
        assert!(!ids.contains(&id));
        ids.push(id);
        check_readback(
            &logs,
            &ids.iter().map(String::as_str).collect::<Vec<_>>(),
            None,
        );
        assert!(events.lock().unwrap().is_empty());
        assert_eq!(snapshot["conversationAvailable"]["healthy"], true);
        assert!(warning(&snapshot, "healthy").is_null());
        assert_eq!(projects(), before);
    }
    fs::remove_file(&empty).unwrap();
    let recovery = refresh();
    let (ready, recovered_logs) = observe(app, root, step, "recovered", &events, Some(&recovery));
    if step == "opencode"
        && let Some(path) = std::env::var_os("SDABLE_TEST_OPENCODE_RECOVERED_LAYER")
    {
        fs::write(path, serde_json::to_vec(&ready).unwrap()).unwrap();
    }
    let calls = fs::read_to_string(root.join("builtin.jsonl")).unwrap();
    let records = calls
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    let outputs = records
        .iter()
        .filter(|r| r["args"] == "models --verbose" || r["method"] == "model/list")
        .collect::<Vec<_>>();
    assert_eq!(outputs.len(), 3, "{calls}");
    let acp = records
        .iter()
        .filter(|r| r["provider"] != "app-server")
        .filter_map(|r| r["method"].as_str())
        .collect::<Vec<_>>();
    let mut expected = vec!["initialize"];
    if step == "codex" {
        expected.push("_codex/hooks/list");
    }
    for _ in 0..3 {
        expected.extend(["initialize", "session/new", "session/close"]);
    }
    assert_eq!(acp, expected);
    for (i, record) in outputs.iter().enumerate() {
        if step == "codex" {
            assert_eq!(record["reply"]["id"], 2);
            assert_eq!(
                record["reply"]["result"]["data"].as_array().unwrap().len(),
                usize::from(i == 2)
            );
        } else {
            assert_eq!(record["status"], 0);
            assert_eq!(record["stdout"].as_str().unwrap().is_empty(), i < 2);
        }
    }
    let retry_id = check_local(&refused, &retry_logs, step, "protocol");
    assert_ne!(first_id, retry_id);
    let crate::response::CommandError::Failure(error) = retry.unwrap_err() else {
        panic!("expected catalog refusal")
    };
    assert_eq!(error.error_id(), Some(retry_id.as_str()));
    assert_eq!(error.context["agentConnectionStage"], "protocol");
    assert_eq!(
        error.technical_detail,
        refused["modelDiscoveryDiagnostics"][step]["data"]["technicalDetail"]
            .as_str()
            .unwrap()
    );
    check_readback(&first_logs, &[&first_id], None);
    check_readback(&retry_logs, &[&first_id, &retry_id], None);
    check_readback(&recovered_logs, &[&first_id, &retry_id], None);
    assert!(events.lock().unwrap().is_empty());
    assert_eq!(projects(), before);
    recovery.unwrap();
    assert_eq!(ready["modelDiscovery"][step]["state"], "ready");
    assert_eq!(
        ready["entries"][step]["models"][0]["id"],
        if step == "codex" {
            "fixture-base"
        } else {
            "fixture/base"
        }
    );
    assert_eq!(ready["conversationAvailable"][step], true);
    assert!(ready["modelDiscoveryDiagnostics"][step].is_null());
    assert!(warning(&ready, step).is_null());
    for snapshot in [&failed, &refused, &ready] {
        assert_eq!(snapshot["conversationAvailable"]["healthy"], true);
        assert_eq!(snapshot["modelDiscovery"]["healthy"]["state"], "ready");
        assert!(warning(snapshot, "healthy").is_null());
    }
    assert_eq!(
        fs::read_to_string(root.join("healthy.calls")).unwrap(),
        "initialize\ninitialize\nsession/new\nsession/close\n"
    );
    fs::write(root.join("refuse-close"), "").unwrap();
    let cleanup = refresh();
    let (closed, logs) = observe(app, root, step, "close", &events, Some(&cleanup));
    let crate::response::CommandError::Failure(close) = cleanup.unwrap_err() else {
        panic!("expected close failure")
    };
    let global = close.error_id().unwrap();
    assert_eq!(
        closed["modelDiscoveryDiagnostics"][step]["data"]["errorId"],
        global
    );
    assert_eq!(close.context["acp"]["method"], "session/close");
    assert!(
        close
            .technical_detail
            .contains("builtin catalog close refused")
    );
    assert!(warning(&closed, step).is_null());
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.contains(global))
    );
    assert!(
        logs["startup"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == global)
    );
    assert!(
        logs["display"]["content"]
            .as_str()
            .unwrap()
            .contains(global)
    );
    let next = root.join("reopen");
    fs::create_dir_all(next.join("diagnostics")).unwrap();
    fs::copy(
        root.join("diagnostics/host-diagnostics.log"),
        next.join("diagnostics/host-diagnostics.log"),
    )
    .unwrap();
    ids.extend([retry_id, global.to_owned()]);
    fs::write(next.join("ids.json"), serde_json::to_vec(&ids).unwrap()).unwrap();
    assert!(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--agent-upgrade", "catalog-builtin:reopen"])
            .arg(next)
            .status()
            .unwrap()
            .success()
    );
}
