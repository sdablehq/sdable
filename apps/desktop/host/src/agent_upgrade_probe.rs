use super::*;
use crate::commands::{
    agent_availability, agent_connection, agent_model_discovery, projections_and_capture,
};
use crate::control_plane::task_supervisor;
use crate::isolated_host::{drive, run_probe_at};
use serde_json::{Value, json};
use std::{fs, path::Path};
use std::{
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};

mod catalog;
mod exit;
mod first_visit;
mod install;
mod keys;
mod parameters;
mod revisions;
mod selections;
mod sends;
mod settlement;
mod sources;

pub(crate) use revisions::StartupPause;
pub(crate) static TEST_LOGIN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub(crate) static TEST_SECURITY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn print_record(kind: &str, value: Value) {
    println!("{}", json!({"observation":kind,"value":value}));
}

pub fn run_agent_upgrade() {
    if let Some(phase) = std::env::args().nth(2) {
        let root = PathBuf::from(std::env::args_os().nth(3).unwrap());
        if matches!(
            phase.as_str(),
            "activation-partial" | "activation-invalidated"
        ) {
            return crate::startup_preparation::run_activation_probe(
                &root,
                phase == "activation-invalidated",
            );
        }
        if matches!(phase.as_str(), "recovery" | "recovery-critical") {
            return crate::startup_preparation::run_recovery_probe(
                &root,
                phase == "recovery-critical",
            );
        }
        if phase == "install" {
            return install::run(&root);
        }
        if phase == "exit" {
            return exit::launch(
                &root,
                Path::new(&std::env::var_os("SDABLE_TEST_RESOURCES").unwrap()),
            );
        }
        if let Some(step) = phase.strip_prefix("selections:") {
            return selections::run(&root, step);
        }
        if phase.starts_with("first-") {
            return run_probe_at(&root, |app, root, _| first_visit::run(app, root, &phase));
        }
        if let Some((scenario, step)) = phase.split_once(':') {
            return run_probe_at(&root, |app, root, _| match scenario {
                "exit" => exit::run(app, root, step),
                "sends" => sends::run(app, root, step),
                "catalog-builtin" => catalog::builtin(app, root, step),
                "settlement" => settlement::run(app, root, step),
                "catalog-local" => catalog::local(app, root, step),
                "catalog-bad" => catalog::malformed(app, root),
                "catalog-start" => catalog::startup(app, root),
                "keys" => keys::run(app, root, step),
                "parameters" => parameters::run(app, root, step),
                "catalog" => catalog::run(app, root),
                "custom" => revisions::custom(app, root, step),
                "optional" => revisions::optional(app, root),
                _ => sources::run(app, root, scenario, step),
            });
        }
        if phase == "seed" {
            return run_probe_at(&root, |app, root, _| seed(app, root));
        }
        return crate::isolated_host::run_isolated(&root, |app, application, resources, git, _| {
            use crate::startup_preparation::StartupPreparation;
            use tauri::Listener;
            if phase == "upgrade" {
                fs::write(root.join("held"), "").unwrap();
                let healthy =
                    crate::startup_preparation::healthy_project(&root, &application, &git);
                crate::startup_preparation::register_probe_projects(&application, &[&healthy]);
                assert!(app.manage(healthy));
            }
            if phase == "slow" {
                fs::write(root.join("hold-init"), "").unwrap();
            }
            let prior = fs::read_to_string(root.join("acp.calls"))
                .unwrap_or_default()
                .lines()
                .count();
            assert!(app.manage(git.clone()));
            assert!(app.manage(StartupPreparation::default()));
            let startup = app.state::<StartupPreparation>();
            let phases = Arc::new(Mutex::new(vec![
                startup.application().unwrap().lifecycle_phase.to_owned(),
            ]));
            let observed = phases.clone();
            app.listen("sdable-storage-preparation", move |event| {
                let snapshot: Value = serde_json::from_str(event.payload()).unwrap();
                if let Some(phase) = snapshot["lifecyclePhase"].as_str() {
                    let mut log = observed.lock().unwrap();
                    if log.last().unwrap() != phase {
                        log.push(phase.into());
                    }
                }
            });
            task_supervisor::install(app);
            task_supervisor::supervisor(app).unwrap().stop_maintenance();
            let fail_prepare = phase == "prepare-failure";
            let fail_activate = phase == "activate-failure";
            if fail_prepare {
                fs::write(&application, "not a directory").unwrap();
            }
            StartupPreparation::launch_application_with(
                app.clone(),
                move |_| Ok(application),
                move |app, diagnostics, opened| {
                    if fail_activate {
                        return Err(sdable_core::error::ErrorScope::named(
                            "startupInitializationFailed",
                        )
                        .message("controlled activation failure"));
                    }
                    crate::app_initialization::initialize_at(
                        app,
                        diagnostics,
                        opened,
                        resources,
                        git,
                    )
                },
            )
            .unwrap();
            drive(app, async {
                while startup.application().unwrap().status == "preparing" {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            });
            let snapshot = startup.application().unwrap();
            print_record(
                "startup",
                json!({"phase":phase,"lifecycle":phases.lock().unwrap().clone(),"status":snapshot.status,"business":app.try_state::<RegistryState>().is_some(),"maintenance":"disabled"}),
            );
            if fail_prepare || fail_activate {
                assert_eq!(snapshot.status, "blocked");
                assert_eq!(
                    snapshot.lifecycle_phase,
                    if fail_prepare {
                        "Preparing"
                    } else {
                        "Activating"
                    }
                );
                assert!(snapshot.error.is_some() && app.try_state::<RegistryState>().is_none());
                return;
            }
            assert!(startup.application_ready(), "{:?}", snapshot.error);
            assert_eq!(
                phases.lock().unwrap().as_slice(),
                ["Bootstrapping", "Preparing", "Activating", "Running"]
            );
            verify(app, &root, &phase, prior);
        });
    }
    let root = tempfile::tempdir().unwrap();
    let resources = root.path().join("resources");
    fs::create_dir(&resources).unwrap();
    let original = PathBuf::from(std::env::var_os("SDABLE_TEST_RESOURCES").unwrap());
    assert!(
        Command::new("cp")
            .arg("-R")
            .arg(original.join("git"))
            .arg(original.join("git-stage.json"))
            .arg(&resources)
            .status()
            .unwrap()
            .success()
    );
    for file in ["openspec", "sdable-mcp-host.mjs", "cursor-sdk"] {
        std::os::unix::fs::symlink(original.join(file), resources.join(file)).unwrap();
    }
    let bridge = resources.join("sdable-cursor-sdk.mjs");
    let source = fs::read_to_string(original.join("sdable-cursor-sdk.mjs")).unwrap();
    let trace = r#"import { appendFileSync, existsSync } from "node:fs";
const trace = (name) => appendFileSync(new URL("../cursor.calls",import.meta.url), name+"\n");
trace(process.argv[2]);
if (process.argv[2]==="status") {
 if (existsSync(new URL("../invalid-status",import.meta.url))) console.log("invalid-status");
 else console.log(JSON.stringify({isAuthenticated:true,checked:true}));
 process.exit(0);
}
if (process.argv[2]==="serve") setInterval(() => {
 if (existsSync(new URL("../exit-bridge",import.meta.url))) process.exit(0);
}, 20).unref();
if (process.argv[2]==="--version") {
 if (existsSync(new URL("../broken-version",import.meta.url))) {
   console.error("controlled version failure");
   process.exit(1);
 }
 if(process.env.PROBE_B) {
   trace("node-B");
   console.log("2.0.0");
   process.exit(0);
 }
 const until = Date.now()+10000;
 while (existsSync(new URL("../held",import.meta.url))) {
   if (process.ppid===1) process.exit(1);
   if (Date.now() > until) throw Error("concurrent check did not release the probe");
   await new Promise(resolve => setTimeout(resolve,10));
 }
}
if (process.argv[2]==="serve" && existsSync(new URL("../refuse",import.meta.url))) throw Error("controlled SDK refusal");
"#;
    let (shebang, body) = source.split_once('\n').unwrap();
    let body = body.replace(
        "request = JSON.parse(line);",
        r#"request = JSON.parse(line); trace(request.method);
        if(request.method==="initialize" && existsSync(new URL("../hold-init",import.meta.url))) {
          trace("held-init");
          return;
        }"#,
    );
    fs::write(&bridge, format!("{shebang}\n{trace}{body}")).unwrap();
    fs::set_permissions(&bridge, fs::Permissions::from_mode(0o755)).unwrap();
    exit::launch(root.path(), &resources);
    for phase in [
        "recovery",
        "recovery-critical",
        "activation-partial",
        "activation-invalidated",
        "custom:queued",
        "custom:stop",
        "custom:apply",
        "custom:verify",
        "custom:restart",
        "optional:version",
        "prepare-failure",
        "activate-failure",
        "seed",
        "upgrade",
        "failed",
        "reopen",
        "first-stop",
        "first-resume",
        "first-missing",
        "first-reopen",
        "slow",
        "catalog-start:missing",
        "catalog:refusal",
        "catalog-builtin:opencode",
        "catalog-builtin:codex",
        "settlement:timeout",
        "settlement:cancel",
        "catalog-local:missing",
        "catalog-local:empty",
        "catalog-local:switch",
        "catalog-local:invalid",
        "sends:success",
        "sends:failure",
        "sends:stale",
        "install",
        "catalog-bad:options",
        "keys:refuse",
        "keys:interrupt",
        "keys:restart",
        "parameters:intent",
        "parameters:draft",
        "selections:refuse",
        "selections:change",
        "selections:restart",
        "sqlite:seed",
        "sqlite:recover",
        "replace:seed",
        "replace:overlap",
        "replace:restart",
        "persist:seed",
        "persist:recover",
        "changed:seed",
        "changed:interrupted",
        "changed:failed",
        "changed:reopen",
        "missing:seed",
        "missing:missing",
        "missing:reopen",
    ] {
        let failure_root = if phase == "custom:queued" {
            root.path().join("queued")
        } else if phase.starts_with("sends:")
            || phase.starts_with("catalog-local:")
            || phase.starts_with("catalog-builtin:")
            || phase.starts_with("settlement:")
        {
            root.path().join(phase.replace(':', "-"))
        } else {
            root.path().join(phase.split(':').next().unwrap())
        };
        let data = if phase.starts_with("first-") {
            let dir = root
                .path()
                .join(if matches!(phase, "first-missing" | "first-reopen") {
                    "empty"
                } else {
                    "mixed"
                });
            fs::create_dir_all(&dir).unwrap();
            first_visit::launch(&dir, phase, &resources);
            continue;
        } else if phase == "install"
            || phase.starts_with("activation-")
            || phase.starts_with("recovery")
            || phase.ends_with("-failure")
            || phase.contains(':')
        {
            fs::create_dir_all(&failure_root).unwrap();
            failure_root.as_path()
        } else {
            root.path()
        };
        let mut child = Command::new(std::env::current_exe().unwrap());
        if phase == "optional:version" {
            child.env("SHELL", data.join("shell"));
        }
        let status = child
            .args(["--agent-upgrade", phase])
            .arg(data)
            .env(
                "SDABLE_TEST_RESOURCES",
                if phase.starts_with("activation-")
                    || phase.starts_with("recovery")
                    || phase.starts_with("sends:")
                    || phase.starts_with("catalog-builtin:")
                    || phase.starts_with("settlement:")
                    || phase == "install"
                {
                    &original
                } else {
                    &resources
                },
            )
            .env(
                "SDABLE_CURSOR_SDK_STATE_ROOT",
                root.path().join("sdk-state"),
            )
            .status()
            .unwrap();
        if matches!(phase, "custom:stop" | "keys:interrupt") {
            assert_eq!(status.code(), Some(74));
        } else {
            assert!(status.success(), "Agent upgrade phase {phase}: {status}");
        }
    }
}

fn seed(app: &tauri::AppHandle, root: &Path) {
    let state = app.state::<RegistryState>();
    let peer = root.join("opencode");
    fs::write(&peer, r#"#!/usr/bin/env node
import {createInterface} from 'node:readline';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
if (existsSync(new URL('./hold-init',import.meta.url))) {
 const deadline = Date.now()+5000;
 while (!readFileSync(new URL('./cursor.calls',import.meta.url),'utf8').includes('held-init')) {
  if(Date.now()>deadline) process.exit(1);
  await new Promise(resolve=>setTimeout(resolve,10));
 }
}
if(process.argv.includes('models')) {
 appendFileSync(new URL('./acp.calls',import.meta.url),'models\n');
 console.log('fixture/base\n{}');
 process.exit(0);
}
createInterface({input:process.stdin}).on('line', line => {
 const {method,id}=JSON.parse(line);
 appendFileSync(new URL('./acp.calls',import.meta.url),method+'\n');
 const result = method === 'initialize'
   ? {protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{sessionCapabilities:{close:true}}}
   : method === 'session/new'
   ? {sessionId:'catalog',configOptions:[{id:'model',category:'model',type:'select',currentValue:'base',options:[{value:'base',name:'Base'}]}]}
   : {};
 console.log(JSON.stringify({jsonrpc:'2.0',id,result}));
});
"#).unwrap();
    fs::set_permissions(&peer, fs::Permissions::from_mode(0o755)).unwrap();
    let old = root.join("cursor-agent");
    let mut config = state.agent_configuration.verified().unwrap();
    let mut next = config.clone();
    next.runtime_selections
        .insert("cursor".into(), "cursor-cli".into());
    next.custom_agents.push(agents::CustomAgentDefinition {
        id: "example".into(),
        name: "Example".into(),
        program: peer.clone(),
        args: vec![],
        env: Default::default(),
    });
    next.runtime_selections
        .insert("example".into(), "obsolete".into());
    config.commit(next).unwrap();
    drop(config);
    state.agent_availability_confirmations.verified().unwrap().commit(serde_json::from_value(json!({
        "entries":{"codex:codex-cli":{"command":peer,"version":"1.0.0"},"cursor:cursor-cli":{"command":old,"version":"1"},"opencode:opencode-cli":{"command":peer,"version":"1.0.0"}}
    })).unwrap()).unwrap();
    let mut metadata = state.agent_metadata.lock().unwrap();
    for (adapter, executable_path) in [("opencode", peer.clone()), ("codex", peer), ("cursor", old)]
    {
        metadata
            .record_initialized_runtime(
                adapter,
                &agents::AgentConfiguration::default(),
                agents::AgentRuntimeIdentity {
                    executable_path,
                    version: "1.0.0".into(),
                    version_major: Some(1),
                },
            )
            .unwrap();
    }
    metadata.record_authentication(
        "cursor",
        agents::AgentAuthenticationOptionStatus {
            authentication_id: "account".into(),
            state: agents::AgentAuthenticationPreparationState::Ready,
            account: None,
            detail: None,
            diagnostic: None,
        },
    );
    let cursor = metadata.entries.get_mut("cursor").unwrap();
    cursor.probe.runtime_contract = "cursor-agent-acp".into();
    cursor.runtime_fingerprint.runtime = "cursor-agent-acp".into();
    metadata.persist(&state.agent_metadata_path).unwrap();
    fs::write(&state.agent_connection_first_discovery_path, json!({
        "completed":true,"settled":["cursor:cursor-cli","opencode:opencode-cli","claude:claude-cli","codex:codex-cli","codex:codex-app"]
    }).to_string()).unwrap();
    print_record(
        "seed",
        json!({"verified":"cursor-agent-acp","entry":"cursor:cursor-cli","completed":true}),
    );
}

fn verify(app: &tauri::AppHandle, root: &Path, phase: &str, prior: usize) {
    let state = app.state::<RegistryState>();
    let calls = || fs::read_to_string(root.join("cursor.calls")).unwrap();
    let diagnostics = || projections_and_capture::get_startup_diagnostics(app.state());
    let owner = task_supervisor::supervisor(app).unwrap();
    let settle = || {
        assert!(
            drive(
                app,
                owner.wait_settled(Instant::now() + Duration::from_secs(30), false)
            )
            .unwrap()
        )
    };
    let catalog = || {
        serde_json::to_value(
            drive(app, agent_connection::get_agent_catalog(state.clone())).unwrap(),
        )
        .unwrap()
    };
    let layer = || {
        catalog()["connectionLayers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["adapter"] == "cursor")
            .unwrap()
            .clone()
    };
    let warning = || layer()["connectionWarning"].clone();
    let connect = || {
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "cursor".into()),
        )
    };
    let refusal = root.join("refuse");
    let held = root.join("held");
    if phase == "upgrade" {
        assert_eq!(warning()["stage"], "runtime");
        assert_eq!(
            crate::commands::agent_preparation::warmup_adapters(app).unwrap(),
            ["codex", "opencode"]
        );
    }
    let acp_calls = || fs::read_to_string(root.join("acp.calls")).unwrap_or_default();
    let projects = projections_and_capture::list_projects(state.clone()).unwrap();
    assert!(state.project_data.lock().unwrap().is_empty());
    let cursor_verified = state
        .agent_metadata
        .lock()
        .unwrap()
        .configured_entry("cursor")
        .is_ok();
    print_record(
        "projectsAtRunning",
        json!({
            "phase":phase,"projects":projects,"active":0,"held":held.exists(),
            "cursorVerified":cursor_verified,
            "cursorCalls":fs::read_to_string(root.join("cursor.calls")).unwrap_or_default(),
            "cursorWarning":warning()["stage"],"diagnostics":diagnostics().len()
        }),
    );
    if phase == "slow" {
        let since = Instant::now();
        let ready = drive(app, async {
            while since.elapsed() < Duration::from_secs(9) {
                if calls().contains("held-init")
                    && acp_calls().lines().skip(prior).any(|v| v == "models")
                    && state
                        .agent_metadata
                        .lock()
                        .unwrap()
                        .usable_entry("opencode")
                        .is_ok()
                {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            false
        });
        print_record(
            "heldHandshake",
            json!({"ready":ready,"methods":acp_calls().lines().skip(prior).collect::<Vec<_>>(),"held":calls().contains("held-init"),"elapsedMs":since.elapsed().as_millis()}),
        );
        assert!(ready);
        let other = drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "opencode".into()),
        )
        .unwrap();
        assert_eq!(other, agent_connection::AgentTargetPreparation::Connected);
        assert!(state.sessions.is_connected("opencode"));
        assert!(warning().is_null());
        assert!(since.elapsed() < Duration::from_secs(15));
        print_record(
            "beforeTimeout",
            json!({"opencode":"connected","catalog":"ready","elapsedMs":since.elapsed().as_millis()}),
        );
        drive(
            app,
            owner.wait_settled(Instant::now() + Duration::from_secs(38), false),
        )
        .map(|v| assert!(v))
        .unwrap();
        let timed = warning();
        assert_eq!(timed["stage"], "protocol");
        assert!(
            timed.to_string().contains("did not answer initialize"),
            "{timed}"
        );
        assert!(diagnostics().is_empty());
        fs::remove_file(root.join("hold-init")).unwrap();
        connect().unwrap();
        assert!(warning().is_null());
        assert!(state.sessions.is_connected("cursor") && state.sessions.is_connected("opencode"));
        print_record(
            "afterTimeout",
            json!({"cursor":timed["detail"],"retry":"connected","elapsedMs":since.elapsed().as_millis(),"global":0}),
        );
        return;
    }
    if phase == "upgrade" {
        drive(
            app,
            agent_availability::check_agent_runtime(
                app.clone(),
                state.clone(),
                "cursor".into(),
                Some("cursor-sdk".into()),
            ),
        )
        .unwrap();
        drive(
            app,
            agent_availability::discover_agent_connection_sources(app.clone(), state.clone()),
        )
        .unwrap();
        let selected = drive(
            app,
            agent_connection::use_system_agent_executable(state.clone(), "cursor".into()),
        )
        .unwrap();
        assert_eq!(
            selected.runtime_selection("cursor").as_deref(),
            Some("cursor-sdk")
        );
        let mut edited = selected.custom_agents.clone();
        edited[0].args.push("changed".into());
        agent_connection::set_custom_agents(
            state.clone(),
            edited,
            selected.revision.clone().unwrap(),
        )
        .unwrap();
        fs::remove_file(&held).unwrap();
    }
    settle();
    let startup_calls = acp_calls();
    let sdk = layer();
    assert!(
        startup_calls
            .lines()
            .skip(prior)
            .any(|method| method == "models")
    );
    let codex = catalog()["connectionLayers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["adapter"] == "codex")
        .unwrap()
        .clone();
    assert_eq!(codex["connectionWarning"]["stage"], "component");
    assert_eq!(sdk["availability"]["state"], "available");
    assert!(diagnostics().is_empty());
    print_record(
        "projectsBeforeWorkspace",
        json!({"startup":startup_calls.lines().skip(prior).collect::<Vec<_>>(),"cursor":sdk["availability"],"action":sdk["nextAction"],"diagnostics":diagnostics().len()}),
    );
    let custom = drive(
        app,
        agent_connection::use_system_agent_executable(state.clone(), "example".into()),
    );
    let custom = custom.unwrap();
    assert_eq!(
        custom.runtime_selection("example").as_deref(),
        Some("custom-acp")
    );
    print_record(
        "customReselection",
        json!({"persisted":state.agent_configuration.verified().unwrap().runtime_selection("example"), "componentFailure":codex["connectionWarning"]["stage"]}),
    );
    agent_model_discovery::start_workspace_agent_discovery(app.clone(), state.clone()).unwrap();
    settle();
    assert_eq!(acp_calls(), startup_calls);
    assert!(projections_and_capture::list_projects(state.clone()).is_ok());
    print_record(
        "catalog",
        json!({"methods":acp_calls(),"reentry":"unchanged"}),
    );
    print_record(
        "readback",
        json!({"diagnostics":diagnostics().iter().map(|d| &d.technical_detail).collect::<Vec<_>>()}),
    );
    assert!(diagnostics().is_empty(), "{:?}", diagnostics());
    assert!(
        state
            .agent_metadata
            .lock()
            .unwrap()
            .usable_entry("opencode")
            .is_ok()
    );
    let acp = fs::read_to_string(root.join("acp.calls")).unwrap();
    assert!(
        acp.lines().all(|method| matches!(
            method,
            "initialize" | "models" | "session/new" | "session/close"
        )),
        "{acp}"
    );
    let refused = match phase {
        "upgrade" => {
            assert_eq!(calls(), "--version\n");
            assert_eq!(warning()["stage"], "runtime");
            assert!(
                state
                    .agent_metadata
                    .lock()
                    .unwrap()
                    .configured_entry("cursor")
                    .is_err()
            );
            assert_eq!(layer()["nextAction"], "connect");
            fs::write(&refusal, "").unwrap();
            let crate::response::CommandError::Failure(failed) = connect().unwrap_err() else {
                panic!("expected connection failure")
            };
            let issue = warning();
            assert_eq!(
                issue["diagnostic"]["data"]["errorId"],
                failed.error_id().unwrap()
            );
            issue
        }
        "failed" => warning(),
        "reopen" => {
            assert!(warning().is_null());
            assert!(
                state
                    .agent_metadata
                    .lock()
                    .unwrap()
                    .configured_entry("cursor")
                    .is_ok()
            );
            Value::Null
        }
        _ => unreachable!(),
    };
    if phase != "reopen" {
        assert_eq!(refused["stage"], "protocol");
        assert_eq!(layer()["nextAction"], "connect");
        assert_eq!(layer()["connection"]["state"], "failed");
        let data = &refused["diagnostic"]["data"];
        assert_eq!(data["context"]["agent"], "cursor");
        assert_eq!(data["context"]["runtime"], "cursor-sdk");
        let local_id = data["errorId"].as_str().unwrap();
        let visible = projections_and_capture::read_host_diagnostics(None).unwrap();
        print_record(
            "refusal",
            json!({"detail":refused["detail"],"inTextLog":visible.content.contains("controlled SDK refusal"),"id":local_id}),
        );
        assert!(
            data.to_string().contains("controlled SDK refusal"),
            "{data}"
        );
        assert!(!visible.content.contains("controlled SDK refusal"));
        if phase == "upgrade"
            && let Some(path) = std::env::var_os("SDABLE_TEST_CURSOR_LAYER")
        {
            fs::write(path, serde_json::to_vec(&layer()).unwrap()).unwrap();
        }
        assert!(!visible.content.contains(local_id));
        assert!(!visible.content.contains("agentConnectionObservation"));
        assert!(diagnostics().is_empty());
        assert!(projections_and_capture::list_projects(state.clone()).is_ok());
        if phase == "upgrade" {
            let project = app.state::<sdable_core::Project>();
            assert!(
                projects
                    .iter()
                    .any(|item| item.id == project.id && item.available)
            );
            crate::startup_preparation::check_health(app, &project);
            assert_eq!(warning()["diagnostic"]["data"]["errorId"], local_id);
        }
        fs::remove_file(&refusal).unwrap();
        assert_eq!(
            connect().unwrap(),
            agent_connection::AgentTargetPreparation::Connected
        );
        assert!(warning().is_null());
        if phase == "upgrade" {
            fs::write(&refusal, "").unwrap();
        }
    }
    settle();
    print_record(
        "readback",
        json!({"diagnostics":diagnostics().iter().map(|d| &d.technical_detail).collect::<Vec<_>>()}),
    );
    assert!(diagnostics().is_empty(), "{:?}", diagnostics());
    let expected = match phase {
        "upgrade" => 1,
        "failed" => 2,
        _ => 3,
    };
    for rpc in ["models", "session/new", "session/close"] {
        assert_eq!(
            acp.lines().filter(|cmd| *cmd == rpc).count(),
            expected,
            "{acp}"
        );
    }
    assert_eq!(calls().lines().filter(|cmd| *cmd == "--version").count(), 1);
    assert_eq!(
        calls().lines().filter(|cmd| *cmd == "serve").count(),
        (expected * 2).min(5)
    );
    assert!(
        calls()
            .lines()
            .all(|cmd| matches!(cmd, "--version" | "serve" | "initialize")),
        "{}",
        calls()
    );
    assert_eq!(
        calls().lines().filter(|cmd| *cmd == "initialize").count(),
        expected
    );
    assert_eq!(state.sessions.active_turn_count(), 0);
    print_record(
        "upgradeCalls",
        json!({
            "phase":phase, "cursor":calls(), "opencode":acp, "activeTurns":state.sessions.active_turn_count(),
            "cursorWarning":warning(), "diagnostics":diagnostics().len(),
            "schedule":serde_json::from_slice::<Value>(&fs::read(&state.agent_connection_first_discovery_path).unwrap()).unwrap()
        }),
    );
    if phase == "reopen" {
        assert!(state.sessions.is_connected("cursor"));
        let exit = root.join("exit-bridge");
        fs::write(&exit, "").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while state.sessions.is_connected("cursor") && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::remove_file(exit).unwrap();
        assert!(!state.sessions.is_connected("cursor"));
        fs::write(&refusal, "").unwrap();
        let rejected = connect();
        fs::remove_file(&refusal).unwrap();
        let stage = warning()["stage"].clone();
        let retry = connect();
        print_record(
            "reconnect",
            json!({"rejected":rejected.is_err(),"stage":stage,"connected":retry.is_ok(),"methods":calls()}),
        );
        assert!(rejected.is_err());
        assert_eq!(stage, "protocol");
        assert_eq!(
            retry.unwrap(),
            agent_connection::AgentTargetPreparation::Connected
        );
        assert!(warning().is_null());
        assert!(state.sessions.is_connected("cursor"));
        let live_calls = calls();
        connect().unwrap();
        connect().unwrap();
        assert_eq!(calls(), live_calls);
        let node = |command| {
            drive(
                app,
                crate::commands::node_runtime::select_node_runtime(
                    app.clone(),
                    state.clone(),
                    Some(command),
                ),
            )
            .unwrap()
        };
        node(root.join("missing-node").display().to_string());
        print_record(
            "missingNode",
            json!({"connected":state.sessions.is_connected("cursor"),"action":layer()["nextAction"],"verified":state.agent_metadata.lock().unwrap().configured_entry("cursor").is_ok()}),
        );
        assert!(!state.sessions.is_connected("cursor"));
        assert_eq!(layer()["nextAction"], "node");
        assert!(
            state
                .agent_metadata
                .lock()
                .unwrap()
                .configured_entry("cursor")
                .is_err()
        );
        assert!(
            state
                .agent_metadata
                .lock()
                .unwrap()
                .usable_entry("opencode")
                .is_ok()
        );
        node(std::env::var("SDABLE_TEST_NODE").unwrap());
        assert_eq!(layer()["nextAction"], "connect");
        assert_eq!(
            connect().unwrap(),
            agent_connection::AgentTargetPreparation::Connected
        );
        fs::write(&refusal, "").unwrap();
        let refresh = drive(
            app,
            crate::commands::agent_authentication::refresh_agent_account_authentication(
                app.clone(),
                state.clone(),
                "cursor".into(),
            ),
        );
        let crate::response::CommandError::Failure(error) = refresh.unwrap_err() else {
            panic!("expected refusal after authentication")
        };
        assert_eq!(
            warning()["diagnostic"]["data"]["errorId"],
            error.error_id().unwrap()
        );
        assert_eq!(warning()["stage"], "protocol");
        assert!(diagnostics().is_empty());
        fs::remove_file(&refusal).unwrap();
        connect().unwrap();
        assert!(warning().is_null());
        assert_eq!(calls().lines().filter(|cmd| *cmd == "--version").count(), 1);
        print_record(
            "recovered",
            json!({"afterNode":layer()["connection"]["state"],"accountReadyReconnectFailure":error.error_id(),"cursor":calls(),"repeatedPrepare":"no extra calls","openCode":"ready"}),
        );
        let invalid = root.join("invalid-status");
        fs::write(&invalid, "").unwrap();
        let refresh = || {
            drive(
                app,
                crate::commands::agent_authentication::refresh_agent_account_authentication(
                    app.clone(),
                    state.clone(),
                    "cursor".into(),
                ),
            )
        };
        let crate::response::CommandError::Failure(e) = refresh().unwrap_err() else {
            panic!("expected invalid response")
        };
        let authentication = layer()["authentication"].clone();
        let diagnostic = &authentication["diagnostic"]["data"];
        let model = state
            .agent_metadata
            .lock()
            .unwrap()
            .initialization_state("cursor");
        print_record(
            "authProbe",
            json!({"id":e.error_id(),"stage":diagnostic["context"]["agentConnectionStage"],"rowId":diagnostic["errorId"],"model":format!("{model:?}"),"detail":authentication["detail"]}),
        );
        assert_eq!(diagnostic["errorId"], e.error_id().unwrap());
        assert_eq!(
            diagnostic["context"]["agentConnectionStage"],
            "authentication"
        );
        assert_eq!(format!("{model:?}"), "AuthenticationRequired");
        assert!(diagnostics().is_empty());
        fs::remove_file(invalid).unwrap();
        refresh().unwrap();
        assert!(layer()["authentication"]["diagnostic"].is_null());
        assert!(state.sessions.is_connected("cursor"));
        let custom = drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "example".into()),
        )
        .unwrap();
        assert_eq!(custom, agent_connection::AgentTargetPreparation::Connected);
        settle();
        print_record(
            "customConnected",
            json!({"calls":acp_calls(),"global":diagnostics().len()}),
        );
        assert!(diagnostics().is_empty(), "{:?}", diagnostics());
    }
    let independent = sdable_core::error::ErrorScope::named("prepare_agent_target")
        .message("independent Host failure");
    let id = independent.error_id().unwrap().to_owned();
    task_supervisor::report(app, independent);
    assert_eq!(diagnostics().len(), 1);
    assert_eq!(diagnostics()[0].id, id);
    let visible = projections_and_capture::read_host_diagnostics(None).unwrap();
    assert!(visible.content.contains(&id));
    assert!(!visible.content.contains("controlled SDK refusal"));
    assert!(!visible.content.contains("agentConnectionObservation"));
    print_record(
        phase,
        json!({"cursorCalls":calls(),"openCodeCalls":acp,"refusalStage":refused["stage"],"warningCleared":true,"projects":"available","hostDiagnostics":"independent-only","hostTextLog":"local excluded, independent retained","activeTurns":0}),
    );
    state
        .sessions
        .close_agent_connections(Duration::from_secs(10))
        .unwrap();
}
