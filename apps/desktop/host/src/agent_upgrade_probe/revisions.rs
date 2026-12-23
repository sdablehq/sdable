use super::*;

fn executable(path: &Path, code: &str) {
    fs::write(path, code).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn deny_update(root: &Path, kind: &str) -> rusqlite::Connection {
    let db = rusqlite::Connection::open(crate::application_storage::database_path(
        &root.join("application"),
    ))
    .unwrap();
    db.execute_batch(&format!("CREATE TRIGGER refuse_settings BEFORE UPDATE ON configuration_values WHEN OLD.kind='{kind}' BEGIN SELECT RAISE(ABORT, 'controlled configuration refusal'); END")).unwrap();
    db
}

pub(super) fn settle(app: &tauri::AppHandle) {
    let owner = task_supervisor::supervisor(app).unwrap();
    assert!(
        drive(
            app,
            owner.wait_settled(Instant::now() + Duration::from_secs(20), false)
        )
        .unwrap()
    );
}

fn layer(app: &tauri::AppHandle, id: &str) -> Value {
    let catalog =
        serde_json::to_value(drive(app, agent_connection::get_agent_catalog(app.state())).unwrap())
            .unwrap();
    catalog["connectionLayers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["adapter"] == id)
        .unwrap()
        .clone()
}

pub(super) fn refuse_entry(app: &tauri::AppHandle, root: &Path) {
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let script = root.join("old-sdk");
    fs::write(&script,"import {writeFileSync} from 'node:fs';writeFileSync(new URL('./obsolete-started',import.meta.url),'');process.exit(1);").unwrap();
    let db = deny_update(root, "app.agent-entrypoints");
    let stored = || {
        db.query_row(
            "SELECT envelope FROM configuration_values WHERE kind='app.agent-entrypoints'",
            [],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .unwrap()
    };
    let before = stored();
    let failure = agent_availability::reconcile(&state).unwrap_err();
    assert_eq!(before, stored());
    let projected = layer(app, "cursor");
    let other = layer(app, "opencode");
    let attempt = drive(
        app,
        agent_connection::prepare_agent_target(app.clone(), state.clone(), "cursor".into()),
    );
    let warning = layer(app, "cursor")["connectionWarning"].clone();
    let invoked = root.join("obsolete-started").exists();
    print_record(
        "entryRefusal",
        json!({"database":failure.as_error().to_string(),"oldRowUnchanged":true,"oldCalled":invoked,"availability":projected["availability"]["state"],"other":other["availability"]["state"],"stage":warning["stage"]}),
    );
    assert!(!invoked);
    assert_eq!(
        attempt.unwrap(),
        agent_connection::AgentTargetPreparation::RuntimeUnavailable
    );
    assert_eq!(warning["stage"], "runtime");
    assert_ne!(projected["availability"]["state"], "available");
    assert_eq!(other["availability"]["state"], "available");
    db.execute_batch("DROP TRIGGER refuse_settings").unwrap();
    agent_availability::after_ready(app).unwrap();
    settle(app);
    agent_availability::after_ready(app).unwrap();
    settle(app);
    let config = state.agent_configuration.verified().unwrap();
    let entries = state.agent_availability_confirmations.verified().unwrap();
    assert_eq!(
        entries
            .runtime_identity(&config, "opencode")
            .unwrap()
            .executable_path,
        root.join("healthy")
    );
    assert_eq!(
        entries
            .runtime_identity(&config, "cursor")
            .unwrap()
            .executable_path,
        state.resource_dir.join("sdable-cursor-sdk.mjs")
    );
    assert_ne!(before, stored());
    assert!(!state.sessions.is_connected("cursor"));
    print_record(
        "entryRetry",
        json!({"restored":"cursor-sdk","other":"healthy","verified":state.agent_metadata.lock().unwrap().configured_entry("cursor").is_ok()}),
    );
}

#[derive(Default)]
pub(crate) struct StartupPause {
    selected: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl StartupPause {
    pub(crate) async fn wait(&self) {
        self.selected.notify_one();
        self.release.notified().await;
    }
}

pub(super) fn custom(app: &tauri::AppHandle, root: &Path, step: &str) {
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let config = || state.agent_configuration.view().unwrap();
    let read = || fs::read_to_string(root.join("calls")).unwrap_or_default();
    let verified = || {
        state
            .agent_metadata
            .lock()
            .unwrap()
            .configured_entry("local")
            .is_ok()
    };
    let connect = || {
        assert_eq!(
            drive(
                app,
                agent_connection::prepare_agent_target(app.clone(), state.clone(), "local".into())
            )
            .unwrap(),
            agent_connection::AgentTargetPreparation::Connected
        );
        settle(app);
        assert!(verified());
    };
    let save = |value: &str| {
        agent_connection::set_custom_agents(
            state.clone(),
            vec![agents::CustomAgentDefinition {
                id: "local".into(),
                name: "Local".into(),
                program: root.join("peer.mjs"),
                args: vec![value.into()],
                env: std::collections::BTreeMap::from([("REVISION".into(), value.into())]),
            }],
            config().revision.unwrap(),
        )
    };
    if matches!(step, "stop" | "queued") {
        executable(
            &root.join("peer.mjs"),
            r#"#!/usr/bin/env node
import {createInterface} from "node:readline";
import {appendFileSync} from "node:fs";
createInterface({input:process.stdin}).on("line",line=>{
 const {method,id}=JSON.parse(line);
 appendFileSync(new URL("./calls",import.meta.url),[process.argv[2],process.env.REVISION,method].join(":")+"\n");
 const result=method==="initialize"?{protocolVersion:1,agentInfo:{name:"local",version:"1"},agentCapabilities:{sessionCapabilities:{close:true}}}:
 method==="session/new"?{sessionId:"catalog",configOptions:[{id:"model",category:"model",type:"select",currentValue:"base",options:[{value:"base",name:"Base"}]}]}:{};
 console.log(JSON.stringify({jsonrpc:"2.0",id,result}));
});
"#,
        );
        save("A").unwrap();
        connect();
        if step == "queued" {
            assert!(app.manage(StartupPause::default()));
            let pause = app.state::<StartupPause>();
            agent_model_discovery::start_connections(app.clone());
            drive(app, pause.selected.notified());
            let previous = read();
            save("B").unwrap();
            assert!(!verified());
            pause.release.notify_one();
            settle(app);
            let calls = read();
            print_record(
                "queuedStartup",
                json!({"callsAfterSave":&calls[previous.len()..],"verified":verified(),"connected":state.sessions.is_connected("local")}),
            );
            assert_eq!(previous, calls);
            assert!(!verified() && !state.sessions.is_connected("local"));
            connect();
            let explicit = read();
            assert!(explicit[previous.len()..].starts_with("B:B:initialize"));
            print_record(
                "queuedExplicit",
                json!({"calls":&explicit[previous.len()..],"verified":verified()}),
            );
            return;
        }
        let first = config().revision;
        let backup = root.join("verified");
        fs::rename(&state.agent_metadata_path, &backup).unwrap();
        fs::create_dir(&state.agent_metadata_path).unwrap();
        let crate::response::CommandError::Failure(error) = save("B").unwrap_err() else {
            panic!("expected verification write error")
        };
        fs::remove_dir(&state.agent_metadata_path).unwrap();
        fs::rename(backup, &state.agent_metadata_path).unwrap();
        print_record(
            "verificationWrite",
            json!({"error":error.error_id(),"reason":error.technical_detail,"before":first,"after":config().revision,"activeInput":config().custom_agents[0].args}),
        );
        assert_eq!(first, config().revision);
        assert!(verified());
        let db = deny_update(root, "app.agents");
        let crate::response::CommandError::Failure(error) = save("B").unwrap_err() else {
            panic!("expected configuration error")
        };
        assert_eq!(first, config().revision);
        assert!(!verified() && !state.sessions.is_connected("local"));
        assert!(
            agents::AgentMetadataCache::load(&state.agent_metadata_path)
                .unwrap()
                .configured_entry("local")
                .is_err()
        );
        print_record(
            "betweenWrites",
            json!({"error":error.error_id(),"reason":error.technical_detail,"revision":config().revision,"verified":verified(),"calls":read()}),
        );
        db.execute_batch("DROP TRIGGER refuse_settings").unwrap();
        std::process::exit(74);
    }
    let previous = read();
    let version = config().custom_agents[0].args[0].clone();
    agent_model_discovery::start_connections(app.clone());
    settle(app);
    let current = read();
    let added = &current[previous.len()..];
    print_record(
        "customRevision",
        json!({"phase":step,"argument":version,"revision":config().revision,"verified":verified(),"startupCalls":added}),
    );
    match step {
        "apply" => {
            assert!(added.is_empty() && !verified());
            assert_eq!(version, "A");
            save("B").unwrap();
            assert!(!verified());
        }
        "verify" => {
            assert!(added.is_empty() && !verified());
            assert_eq!(version, "B");
            connect();
            assert!(read().contains("B:B:initialize"));
        }
        "restart" => {
            assert!(verified());
            assert_eq!(
                added,
                "B:B:initialize\nB:B:initialize\nB:B:session/new\nB:B:session/close\n"
            );
            agent_model_discovery::start_workspace_agent_discovery(app.clone(), state.clone())
                .unwrap();
            settle(app);
            assert_eq!(current, read());
        }
        _ => unreachable!(),
    }
}

pub(super) fn optional(app: &tauri::AppHandle, root: &Path) {
    task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let calls = || fs::read_to_string(root.join("versions")).unwrap_or_default();
    executable(
        &root.join("shell"),
        r#"#!/bin/sh
printf '\036SDABLE_EXECUTABLE=opencode=%s/opencode\n' "$(dirname "$0")"
"#,
    );
    executable(&root.join("opencode"), "#!/usr/bin/env node\n");
    let select = |version: &str| {
        let bin = root.join(version);
        fs::create_dir(&bin).unwrap();
        let node = bin.join("node");
        executable(
            &node,
            r#"#!/bin/sh
if [ "${1##*/}" = opencode ]; then
 root="$(dirname "$1")"
 v=$(basename "$(dirname "$0")")
 echo "$v" >> "$root/versions"
 while [ "$v" = A ] && [ -f "$root/hold" ]; do sleep 0.02; done
 echo "$v"
else
 exec "$SDABLE_TEST_NODE" "$@"
fi
"#,
        );
        drive(
            app,
            crate::commands::node_runtime::select_node_runtime(
                app.clone(),
                state.clone(),
                Some(node.display().to_string()),
            ),
        )
        .unwrap();
    };
    let check = || {
        drive(
            app,
            agent_availability::check_agent_runtime(
                app.clone(),
                state.clone(),
                "opencode".into(),
                Some("opencode-cli".into()),
            ),
        )
        .unwrap()
    };
    let wait = |value: &str| {
        drive(app, async {
            let until = Instant::now() + Duration::from_secs(3);
            while !calls().contains(value) && Instant::now() < until {
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        })
    };
    select("A");
    fs::write(root.join("hold"), "").unwrap();
    check();
    wait("A");
    assert_eq!(calls(), "A\n");
    select("B");
    check();
    check();
    wait("B");
    let until = Instant::now() + Duration::from_secs(2);
    while layer(app, "opencode")["availability"]["checking"] == true && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let before = layer(app, "opencode")["availability"]["options"][0]["version"].clone();
    fs::remove_file(root.join("hold")).unwrap();
    settle(app);
    let after = layer(app, "opencode")["availability"]["options"][0]["version"].clone();
    print_record(
        "optionalNodeVersion",
        json!({"commands":calls(),"beforeRelease":before,"afterRelease":after}),
    );
    assert_eq!(calls(), "A\nB\n");
    assert_eq!(before, "B");
    assert_eq!(after, before);
}
