use super::*;
use crate::commands::{agent_authentication, node_runtime};

pub(super) fn run(root: &Path, step: &str) {
    crate::isolated_host::run_isolated(root, |app, application, resources, git, node| {
        let opened = crate::application_storage::open_application_with_git(
            &application,
            &git,
            &mut |_| Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut diagnostics = vec![];
        let state =
            crate::app_initialization::initialize_at(app, &mut diagnostics, opened, resources, git)
                .unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        if step == "refuse" {
            crate::isolated_host::select_node(&state, &node);
            seed(&state, root);
        }
        assert!(app.manage(state));
        task_supervisor::install(app);
        inspect(app, root, step, &node);
    });
}

fn seed(state: &RegistryState, root: &Path) {
    let cursor = root.join("cursor.mjs");
    fs::write(&cursor,r#"import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
createInterface({input:process.stdin}).on('line',line=>{
 const {id,method}=JSON.parse(line);
 appendFileSync(new URL('./calls',import.meta.url),(process.env.SELECTED_NODE||'A')+':'+method+'\n');
 console.log(JSON.stringify({id,result:{}}));
});"#).unwrap();
    let node = root.join("node");
    fs::write(
        &node,
        "#!/bin/sh\nSELECTED_NODE=B exec \"$SDABLE_TEST_NODE\" \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    let cli = root.join("codex");
    let inputs = json!({"entries":{
        "codex:codex-cli":{"command":cli,"version":"1.0.0"},
        "codex:codex-app":{"command":root.join("app"),"version":"1.0.0"},
        "cursor:cursor-sdk":{"command":cursor,"version":"1.0.0"}
    }});
    state
        .agent_availability_confirmations
        .verified()
        .unwrap()
        .commit(serde_json::from_value(inputs).unwrap())
        .unwrap();
    let mut metadata = state.agent_metadata.lock().unwrap();
    for (adapter, executable_path) in [("codex", cli), ("cursor", cursor)] {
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
    metadata.persist(&state.agent_metadata_path).unwrap();
}

fn inspect(app: &tauri::AppHandle, root: &Path, step: &str, node: &Path) {
    let state = app.state::<RegistryState>();
    let next = root.join("node");
    let select_node = || {
        drive(
            app,
            node_runtime::select_node_runtime(
                app.clone(),
                state.clone(),
                Some(next.display().to_string()),
            ),
        )
    };
    let select_auth = || {
        agent_authentication::set_agent_authentication_selection(
            state.clone(),
            "codex".into(),
            "api-key".into(),
        )
    };
    let select_runtime = || {
        drive(
            app,
            agent_connection::use_codex_app_executable(state.clone()),
        )
    };
    let config = || agent_connection::get_agent_configuration(state.clone()).unwrap();
    let selected = || {
        state
            .node_runtime_configuration
            .verified()
            .unwrap()
            .selected_command()
            .unwrap()
            .to_owned()
    };
    let qualified = || {
        let metadata = state.agent_metadata.lock().unwrap();
        ["cursor", "codex"].map(|id| metadata.configured_entry(id).is_ok())
    };
    let calls = || fs::read_to_string(root.join("calls")).unwrap_or_default();
    if step == "refuse" {
        let revision = config().revision;
        let path = &state.agent_metadata_path;
        let backup = root.join("verified");
        fs::rename(path, &backup).unwrap();
        fs::create_dir(path).unwrap();
        let error = |result: Result<(), crate::response::CommandError>| {
            let Err(crate::response::CommandError::Failure(error)) = result else {
                panic!("expected refusal")
            };
            json!({"id":error.error_id(),"reason":error.technical_detail})
        };
        let auth = error(select_auth().map(drop));
        let runtime = error(select_runtime().map(drop));
        let node_error = error(select_node().map(drop));
        fs::remove_dir(path).unwrap();
        fs::rename(backup, path).unwrap();
        print_record(
            "selectionRefusal",
            json!({"auth":auth,"runtime":runtime,"node":node_error,"before":revision,"after":config().revision,"actual":config().data,"selectedNode":selected(),"verified":qualified()}),
        );
        assert_eq!(revision, config().revision);
        assert_eq!(selected(), node);
        assert_eq!(qualified(), [true, true]);
        return;
    }
    if step == "change" {
        assert_eq!(selected(), node);
        assert_eq!(qualified(), [true, true]);
        assert!(!config().uses_api_key("codex"));
        assert_eq!(config().runtime_selection("codex").unwrap(), "codex-cli");
        select_auth().unwrap();
        assert_eq!(qualified(), [true, false]);
        select_runtime().unwrap();
        agent_model_discovery::start_connections(app.clone());
        revisions::settle(app);
        assert_eq!(calls(), "A:initialize\n");
        select_node().unwrap();
    } else {
        assert_eq!(step, "restart");
        agent_model_discovery::start_connections(app.clone());
        revisions::settle(app);
    }
    print_record(
        "selectionRestart",
        json!({"phase":step,"node":selected(),"configuration":config().data,"verified":qualified(),"calls":calls()}),
    );
    assert_eq!(selected(), next);
    assert!(config().uses_api_key("codex"));
    assert_eq!(config().runtime_selection("codex").unwrap(), "codex-app");
    assert_eq!(qualified(), [false, false]);
    assert_eq!(calls(), "A:initialize\n");
    if step == "restart" {
        drive(
            app,
            agent_connection::prepare_agent_target(app.clone(), state.clone(), "cursor".into()),
        )
        .unwrap();
        revisions::settle(app);
        assert_eq!(qualified(), [true, false]);
        assert_eq!(calls(), "A:initialize\nB:initialize\n");
        print_record(
            "selectionExplicit",
            json!({"calls":calls(),"verified":qualified()}),
        );
    }
}
