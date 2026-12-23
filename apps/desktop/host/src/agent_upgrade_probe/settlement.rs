use super::*;
use crate::agent_runtime::{ConnectorOccupancy, PROBE_TRANSPORT_CLOSE_TIMEOUT};
use sha2::{Digest, Sha256};

const SHARED: &str = "opencode";
const TARGET: &str = "claude";
const PACKAGE: &str = "@agentclientprotocol/claude-agent-acp";
const SELECT: &str = "session/set_config_option";
const PEER: &str = include_str!("sends/peer.mjs");

fn seed(app: &tauri::AppHandle, root: &Path, step: &str) -> PathBuf {
    let state = app.state::<RegistryState>();
    let shared = root.join("shared.mjs");
    let cli = root.join("claude");
    for path in [&shared, &cli] {
        fs::write(path, PEER).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let entries = json!({"entries":{
        "opencode:opencode-cli":{"command":shared,"version":"1.0.0"},
        "claude:claude-cli":{"command":cli,"version":"1.0.0"}
    }});
    state
        .agent_availability_confirmations
        .verified()
        .unwrap()
        .commit(serde_json::from_value(entries).unwrap())
        .unwrap();
    assert_eq!(
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), app.state(), SHARED.into())
        )
        .unwrap(),
        agent_connection::AgentTargetPreparation::Connected
    );
    revisions::settle(app);
    let until = Instant::now() + PROBE_TRANSPORT_CLOSE_TIMEOUT;
    while state.sessions.probe_processes().len() > 1 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let before = ownership(&state);
    let calls = frames(root);
    agent_model_discovery::start_connections(app.clone());
    revisions::settle(app);
    let borrowed = ownership(&state);
    print_record(
        "settingsBorrow",
        json!({"before":before,"after":borrowed,"calls":calls}),
    );
    assert_eq!(before, borrowed);
    assert_eq!(calls, frames(root));

    let target = state.agent_connector_root.join(TARGET);
    fs::create_dir_all(&target).unwrap();
    let code = PEER
        .replace(
            "trace(method, {sessionId, markers,",
            "trace(method, {id, sessionId, requestedSession:params?.sessionId, markers,",
        )
        .replace(
            "name:'OpenCode',version:'1'",
            &format!("name:'{PACKAGE}',version:'1.12.2'"),
        )
        .replace(
            "options:[{value:'fixture/base',name:'Base'}]",
            "options:[{value:'fixture/base',name:'Base'},{value:'second',name:'Second'}]",
        )
        .replace(
            "if (method === 'initialize') {",
            r#"
  if (method === 'session/set_config_option') {
    if (params.value !== 'second') throw Error('unexpected selection')
    if (existsSync(file('cancel'))) {
      await delay(750)
      send({id, error:{code:-32800, message:'controlled catalog request cancelled'}})
    }
    continue
  }
  if (method === 'initialize') {"#,
        )
        .replace(
            "send({id, result:{configOptions}})",
            "send({id, result:{}}); trace('close-reply', {id, sessionId})",
        );
    fs::write(target.join("peer.mjs"), &code).unwrap();
    fs::write(target.join(step), "").unwrap();
    fs::write(
        target.join("artifact.json"),
        json!({
            "package":PACKAGE, "version":"1.12.2", "entry":"peer.mjs",
            "sha256":format!("{:x}", Sha256::digest(code.as_bytes()))
        })
        .to_string(),
    )
    .unwrap();
    let config = state.agent_configuration.verified().unwrap();
    assert!(!config.uses_api_key(TARGET));
    let mut metadata = state.agent_metadata.lock().unwrap();
    metadata
        .record_initialized_runtime(
            TARGET,
            &config,
            agents::AgentRuntimeIdentity {
                executable_path: cli,
                version: "1.0.0".into(),
                version_major: Some(1),
            },
        )
        .unwrap();
    metadata.persist(&state.agent_metadata_path).unwrap();
    target
}

fn frames(dir: &Path) -> Vec<Value> {
    fs::read_to_string(dir.join("wire"))
        .unwrap_or_default()
        .split_terminator('\n')
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn alive(pid: &Value) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.as_u64().unwrap().to_string()])
        .output()
        .unwrap()
        .status
        .success()
}

fn ownership(state: &RegistryState) -> Value {
    let sessions = &state.sessions;
    let inspect = |adapter| {
        json!({
            "connected":sessions.is_connected(adapter),
            "occupancy":format!("{:?}",sessions.connector_occupancy(adapter).unwrap()),
            "allowsPublish":sessions.with_idle_connector(adapter,|| Ok(())).is_ok(),
            "maintenance":sessions.connector_maintenance_active(adapter),
            "generation":sessions.preparation_generation(adapter).unwrap()
        })
    };
    json!({"owners":sessions.probe_processes(),"shared":inspect(SHARED),"target":inspect(TARGET),
        "activeTurns":sessions.active_turn_count()})
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, step: &str) {
    assert!(matches!(step, "cancel" | "timeout"));
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    assert!(state.sessions.probe_processes().is_empty());
    let target = seed(app, root, step);
    let owner = task_supervisor::supervisor(app).unwrap();
    let budget = agents::ModelDiscoveryBudget::default().timeout();
    let baseline = ownership(&state);
    print_record(
        "settingsBaseline",
        json!({"step":step,"state":baseline,"calls":frames(root)}),
    );
    assert_eq!(baseline["owners"].as_array().unwrap().len(), 1);
    let business = &baseline["owners"][0];
    assert!(alive(&business["pid"]));
    assert_eq!(baseline["shared"]["connected"], true);
    assert_eq!(
        state.sessions.connector_occupancy(SHARED).unwrap(),
        ConnectorOccupancy::Probe
    );
    assert_eq!(baseline["shared"]["allowsPublish"], false);
    let started = Instant::now();
    drive(app, async {
        let mut refresh = Box::pin(agent_model_discovery::refresh_agent_models(
            app.clone(),
            app.state(),
            TARGET.into(),
        ));
        tokio::select! {
            result=&mut refresh => panic!("discovery returned before selection: {result:?}"),
            _=async {
                while !frames(&target).iter().any(|f| f["method"]==SELECT) {
                    assert!(started.elapsed()<Duration::from_secs(8),"no selection: {:?}",frames(&target));
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }=>{}
        }
        let pending = ownership(&state);
        let wire = frames(&target);
        let pid = &wire[0]["pid"];
        print_record(
            "settingsPending",
            json!({"step":step,"state":pending,"calls":wire,"elapsedMs":started.elapsed().as_millis()}),
        );
        let processes = pending["owners"].as_array().unwrap();
        assert_eq!(processes.len(), 2);
        assert!(processes.contains(business));
        let temp = processes.iter().find(|p| p["pid"] == *pid).unwrap();
        assert_eq!(temp["artifact"], format!("{PACKAGE}@1.12.2"));
        assert_eq!(temp["discovery"], TARGET);
        assert_eq!(pending["target"]["allowsPublish"], false);
        assert!(
            matches!(state.sessions.connector_occupancy(TARGET).unwrap(),
            ConnectorOccupancy::InUse(reason) if reason.contains(&pid.to_string()))
        );
        assert_eq!(pending["shared"], baseline["shared"]);
        assert_ne!(temp["instance"], business["instance"]);
        assert!(alive(pid) && alive(&business["pid"]));
        assert_eq!(wire.len(), 3);
        let interrupted = if step == "cancel" {
            drop(refresh);
            Instant::now()
        } else {
            let result = refresh.await;
            let returned = Instant::now();
            print_record(
                "settingsTimeout",
                json!({"result":result,"elapsedMs":started.elapsed().as_millis()}),
            );
            assert!(result.is_err());
            returned
        };
        let until = interrupted + PROBE_TRANSPORT_CLOSE_TIMEOUT;
        let settled = owner.wait_settled(until, false).await.unwrap();
        while Instant::now() < until
            && (state.sessions.probe_processes().contains(temp) || alive(pid))
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let after = ownership(&state);
        let calls = frames(&target);
        let live = alive(pid);
        let shared_live = alive(&business["pid"]);
        let in_time = Instant::now() <= until;
        print_record(
            "settingsSettlement",
            json!({"step":step,"state":after,"calls":calls,
            "elapsedMs":started.elapsed().as_millis(),"budgetMs":budget.as_millis(),
            "cleanupMs":interrupted.elapsed().as_millis(),"requestDropped":step=="cancel",
            "closeBudgetMs":PROBE_TRANSPORT_CLOSE_TIMEOUT.as_millis(),"settled":settled,
            "inTime":in_time,"temporaryAlive":live,"sharedAlive":shared_live,"control":frames(root)}),
        );
        assert!(settled && in_time && !live && shared_live);
        assert_eq!(after, baseline);
        assert_eq!(after["activeTurns"], 0);
        assert_eq!(after["target"]["allowsPublish"], true);
        assert_eq!(
            state.sessions.connector_occupancy(TARGET).unwrap(),
            ConnectorOccupancy::Idle
        );
        assert_eq!(
            calls
                .iter()
                .map(|f| f["method"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "initialize",
                "session/new",
                SELECT,
                "session/close",
                "close-reply"
            ]
        );
        assert!(
            calls
                .iter()
                .all(|f| f["pid"] == *pid && f["sessionId"] == calls[1]["sessionId"])
        );
        assert!(calls[1]["sessionId"].is_string());
        assert_eq!(calls[2]["requestedSession"], calls[1]["sessionId"]);
        assert_eq!(calls[3]["requestedSession"], calls[1]["sessionId"]);
        assert!(calls[3]["id"].is_number());
        assert_eq!(calls[3]["id"], calls[4]["id"]);
        assert_ne!(calls[3]["id"], calls[2]["id"]);
        assert!(!frames(root).iter().any(|f| f["method"] == "session/prompt"));
    });
    let catalog =
        serde_json::to_value(drive(app, agent_connection::get_agent_catalog(app.state())).unwrap())
            .unwrap();
    let diagnostic = &catalog["modelDiscoveryDiagnostics"][TARGET]["data"];
    print_record(
        "settingsDiagnostic",
        json!({"step":step,"diagnostic":diagnostic}),
    );
    let context = &diagnostic["context"];
    let calls = frames(&target);
    assert_eq!(context["acp"]["method"], SELECT);
    assert_eq!(context["acp"]["requestId"], calls[2]["id"]);
    assert_eq!(context["acp"]["providerSessionId"], calls[1]["sessionId"]);
    assert_eq!(context["agent"], TARGET);
    if step == "timeout" {
        assert_eq!(context["acp"]["phase"], "wait");
        assert_eq!(context["timeoutMs"], budget.as_millis() as u64);
        assert!(started.elapsed() >= budget);
        assert!(
            context["discoveryElapsedMs"].as_u64().unwrap()
                <= (budget + PROBE_TRANSPORT_CLOSE_TIMEOUT).as_millis() as u64
        );
    } else {
        assert_eq!(context["acp"]["phase"], "response");
        assert_eq!(context["acp"]["rpcError"]["code"], -32800);
        assert!(started.elapsed() < budget);
    }
}
