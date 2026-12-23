use super::*;
use crate::agent_connectors::test_registry::Registry;
use crate::commands::{agent_authentication, agent_connector_updates, agent_preparation};
const AGENT: &str = "claude";

const PEER: &str = r#"const fs=require("node:fs");
const root=ROOT;
require("node:readline").createInterface({input:process.stdin}).on("line",line=>{
 const {method,id}=JSON.parse(line);
 fs.appendFileSync(root+"/calls",process.pid+" "+method+"\n");
 if(method==="initialize"&&fs.existsSync(root+"/reject")){
  console.log(JSON.stringify({jsonrpc:"2.0",id,error:{code:-32603,message:fs.readFileSync(root+"/reject","utf8")}}));
  return;
 }
 const result=method==="initialize"?{protocolVersion:1,agentInfo:{name:"@agentclientprotocol/claude-agent-acp",version:"1.12.2"},agentCapabilities:{sessionCapabilities:{close:true}}}:method==="session/new"?{sessionId:"catalog",configOptions:[{id:"model",category:"model",type:"select",currentValue:"default",options:[{value:"default",name:"Default"}]}]}:{};
 console.log(JSON.stringify({jsonrpc:"2.0",id,result}));
});"#;

fn check_released(calls: &str, keep: Option<&str>) {
    let deadline = Instant::now() + Duration::from_secs(5);
    for line in calls.lines().filter(|line| line.ends_with(" initialize")) {
        let pid = line.split_whitespace().next().unwrap();
        let alive = || {
            Command::new("/bin/kill")
                .args(["-0", pid])
                .output()
                .unwrap()
                .status
                .success()
        };
        if keep == Some(pid) {
            assert!(alive());
        } else {
            while alive() {
                assert!(Instant::now() < deadline, "unreleased pid {pid}, {calls}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    print_record(
        "probeProcesses",
        json!({"calls":calls,"liveBusiness":keep,"temporaryReleased":true}),
    );
}

fn layer(snapshot: &Value) -> &Value {
    snapshot["connectionLayers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|layer| layer["adapter"] == AGENT)
        .unwrap()
}

pub(super) fn run(root: &Path) {
    crate::isolated_host::run_isolated(root, |app, application, resources, git, node| {
        let registry = Registry::with_node(node.clone());
        let opened = crate::application_storage::open_application_with_git(
            &application,
            &git,
            &mut |_| Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut diagnostics = vec![];
        let mut state =
            crate::app_initialization::initialize_at(app, &mut diagnostics, opened, resources, git)
                .unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        state.application_configuration.connectors = registry.configuration.clone();
        crate::isolated_host::select_node(&state, &node);
        let cli = root.join("claude");
        fs::write(
            &cli,
            r##"#!/bin/sh
cd "$(dirname "$0")" || exit 2
echo "$*" >> client
case "$*" in
"auth login") exit 0;;
"auth status") echo '{"loggedIn":true,"email":"test@example.invalid"}';;
*) exit 4;;
esac
"##,
        )
        .unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        TEST_LOGIN.set(cli.clone()).unwrap();
        let inputs = json!({"entries":{"claude:claude-cli":{"command":cli,"version":"2.0.0"},"opencode:opencode-cli":{"command":root.join("other"),"version":"1.0.0"}}});
        state
            .agent_availability_confirmations
            .verified()
            .unwrap()
            .commit(serde_json::from_value(inputs).unwrap())
            .unwrap();
        assert!(app.manage(state));
        task_supervisor::install(app);
        let state = app.state::<RegistryState>();
        let generation = || state.sessions.preparation_generation(AGENT).unwrap();
        let entries = || {
            serde_json::to_value(&*state.agent_availability_confirmations.verified().unwrap())
                .unwrap()
        };
        let before = entries();
        let calls = || fs::read_to_string(root.join("calls")).unwrap_or_default();
        let catalog = || {
            serde_json::to_value(
                drive(app, agent_connection::get_agent_catalog(app.state())).unwrap(),
            )
            .unwrap()
        };
        let peer = PEER.replace("ROOT", &json!(root).to_string());
        let install = |version: &str| {
            registry.publish_entry(AGENT, version, None, peer.as_bytes());
            registry.publish_catalog();
            let updates = drive(
                app,
                agent_connector_updates::check_agent_connector_updates(app.clone()),
            )
            .unwrap();
            let candidate = updates
                .iter()
                .find(|item| item.adapter == AGENT)
                .unwrap()
                .candidate
                .as_ref()
                .unwrap_or_else(|| panic!("no candidate {updates:?}"));
            assert_eq!(candidate.definition.version, version);
            drive(
                app,
                agent_connector_updates::install_agent_connector(
                    app.clone(),
                    AGENT.into(),
                    candidate.confirmation_token.clone(),
                ),
            )
            .unwrap();
            revisions::settle(app);
        };
        let reject = root.join("reject");
        fs::write(&reject, "controlled upgrade refusal").unwrap();
        let start = generation();
        install("1.12.2");
        let failed = catalog();
        let row = layer(&failed);
        let warning = &row["connectionWarning"];
        let id = warning["diagnostic"]["data"]["errorId"]
            .as_str()
            .unwrap_or_else(|| panic!("missing warning {row}"));
        print_record(
            "installVerification",
            json!({"warning":warning,"connector":row["connectorUpdate"],"calls":calls(),"nextAction":row["nextAction"],"occupation":format!("{:?}",state.sessions.connector_occupancy(AGENT).unwrap()),"generations":[start,generation()]}),
        );
        assert!(generation() > start);
        assert_eq!(entries(), before);
        assert_eq!(warning["stage"], "protocol");
        assert_eq!(row["authentication"]["state"], "unknown");
        assert_eq!(row["nextAction"], "connect");
        assert!(warning.to_string().contains("controlled upgrade refusal"));
        assert_eq!(row["connectorUpdate"]["state"], "unchecked");
        assert!(
            row["connectorUpdate"]["detail"].is_null()
                && row["connectorUpdate"]["diagnostic"].is_null()
        );
        assert_eq!(
            state.sessions.connector_occupancy(AGENT).unwrap(),
            crate::agent_runtime::ConnectorOccupancy::Idle
        );
        assert!(projections_and_capture::get_startup_diagnostics(app.state()).is_empty());
        check_released(&calls(), None);
        fs::remove_file(&reject).unwrap();
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), app.state(), AGENT.into()),
        )
        .unwrap();
        revisions::settle(app);
        let ensure = || {
            drive(
                app,
                agent_model_discovery::ensure_agent_models(app.clone(), app.state(), AGENT.into()),
            )
            .unwrap();
            revisions::settle(app);
        };
        let business = calls()
            .lines()
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned();
        let reconnected = catalog();
        assert!(layer(&reconnected)["connectionWarning"].is_null());
        assert!(!reconnected.to_string().contains(id));
        ensure();
        let recovered = catalog();
        assert!(layer(&recovered)["connectionWarning"].is_null());
        assert!(
            !recovered.to_string().contains(id)
                && !recovered.to_string().contains("controlled upgrade refusal")
        );
        assert!(state.sessions.is_connected(AGENT));
        assert_eq!(
            recovered["modelDiscovery"][AGENT]["state"], "ready",
            "{}",
            recovered["modelDiscovery"]
        );
        let connected = generation();
        fs::write(&reject, "controlled warmup refusal").unwrap();
        let error = drive(
            app,
            agent_preparation::warmup_one(state.sessions.clone(), AGENT.into()),
        )
        .unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("controlled warmup refusal"),
            "{error:?}"
        );
        fs::remove_file(&reject).unwrap();
        check_released(&calls(), Some(&business));
        let warm = catalog();
        assert!(state.sessions.is_connected(AGENT));
        assert!(layer(&warm)["connectionWarning"].is_null());
        assert_eq!(warm["modelDiscovery"][AGENT]["state"], "ready");
        assert!(projections_and_capture::get_startup_diagnostics(app.state()).is_empty());
        print_record(
            "upgradeReconnect",
            json!({"oldId":id,"reconnected":true,"warmFailure":error.as_error().to_string(),"warning":layer(&warm)["connectionWarning"],"calls":calls(),"models":warm["modelDiscovery"][AGENT]}),
        );
        if let Some(path) = std::env::var_os("SDABLE_TEST_INSTALL_LAYER") {
            fs::write(
                path,
                serde_json::to_vec(&json!({"failed":failed,"recovered":recovered,"warm":warm}))
                    .unwrap(),
            )
            .unwrap();
        }
        let before_login = calls().len();
        let observed = drive(
            app,
            agent_authentication::run_agent_login(app.clone(), app.state(), AGENT.into()),
        )
        .unwrap();
        revisions::settle(app);
        assert_eq!(
            observed.state,
            agents::AgentAuthenticationPreparationState::Ready
        );
        assert!(generation() > connected);
        ensure();
        let log = calls();
        let restored = log[before_login..].split_whitespace().next().unwrap();
        assert_ne!(business, restored);
        check_released(&log, Some(restored));
        let after = catalog();
        assert!(state.sessions.is_connected(AGENT));
        assert_eq!(after["modelDiscovery"][AGENT]["state"], "ready");
        assert_eq!(before, entries());
        let client = fs::read_to_string(root.join("client")).unwrap();
        assert_eq!(client, "auth login\nauth status\n");
        print_record(
            "controlledLogin",
            json!({"generations":[connected,generation()],"models":after["modelDiscovery"][AGENT],"client":client,"calls":calls(),"entries":entries(),"connected":true}),
        );
    });
}
