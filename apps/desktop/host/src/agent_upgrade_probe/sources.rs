use super::*;

const KEY: &str = "cursor:cursor-sdk";

pub(super) fn run(app: &tauri::AppHandle, root: &Path, scenario: &str, step: &str) {
    let state = app.state::<RegistryState>();
    let path = &state.agent_connection_first_discovery_path;
    let control = root.parent().unwrap();
    let log = control.join("cursor.calls");
    let count = || {
        fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|v| *v == "--version")
            .count()
    };
    let baseline = root.join("baseline");
    if step == "seed" {
        let mut contracts = std::collections::BTreeMap::new();
        for definition in agents::integration_definitions() {
            for option in definition.runtime_options {
                contracts.insert(
                    format!("{}:{}", definition.adapter, option.id),
                    option.runtime_contract,
                );
            }
        }
        contracts.insert(KEY.to_owned(), "retired-sdk".to_owned());
        let old = json!({"version":1,"active":true,"completed":true,"settled":contracts.keys().collect::<Vec<_>>(),"contracts":contracts});
        fs::write(path, old.to_string()).unwrap();
        let entries = json!({"entries":{(KEY):{"command":root.join("old-sdk"),"version":"0"}}});
        state
            .agent_availability_confirmations
            .verified()
            .unwrap()
            .commit(serde_json::from_value(entries).unwrap())
            .unwrap();
        fs::write(baseline, count().to_string()).unwrap();
        if scenario == "persist" || scenario == "sqlite" {
            let mut entries = state.agent_availability_confirmations.verified().unwrap();
            let mut candidate = entries.clone();
            candidate.entries.insert(
                "opencode:opencode-cli".into(),
                serde_json::from_value(json!({"command":root.join("healthy"),"version":"1"}))
                    .unwrap(),
            );
            entries.commit(candidate).unwrap();
            drop(entries);
            *state.agent_connection_first_discovery.lock().unwrap() =
                Some(agent_availability::FirstDiscoveryRecord::load(path).unwrap());
            let mut metadata = state.agent_metadata.lock().unwrap();
            metadata
                .record_initialized_runtime(
                    "cursor",
                    &agents::AgentConfiguration::default(),
                    agents::AgentRuntimeIdentity {
                        executable_path: root.join("old-sdk"),
                        version: "0".into(),
                        version_major: Some(0),
                    },
                )
                .unwrap();
            metadata
                .entries
                .get_mut("cursor")
                .unwrap()
                .runtime_fingerprint
                .runtime = "retired-sdk".into();
            metadata.persist(&state.agent_metadata_path).unwrap();
            drop(metadata);
            if scenario == "sqlite" {
                revisions::refuse_entry(app, root);
                return;
            }
            let backup = root.join("old-metadata");
            fs::rename(&state.agent_metadata_path, &backup).unwrap();
            fs::create_dir(&state.agent_metadata_path).unwrap();
            let failure = agent_availability::reconcile(&state).unwrap_err();
            fs::remove_dir(&state.agent_metadata_path).unwrap();
            fs::rename(backup, &state.agent_metadata_path).unwrap();
            let store = state.agent_availability_confirmations.verified().unwrap();
            let old = store.entries.contains_key(KEY);
            let other = store.entries.contains_key("opencode:opencode-cli");
            drop(store);
            print_record(
                "persistError",
                json!({"oldPathVisible":old,"otherVisible":other,"failure":failure.as_error().to_string()}),
            );
            assert!(!old && other);
            assert!(
                !state
                    .agent_connection_first_discovery
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .settled
                    .contains(KEY)
            );
            let input = state.agent_configuration.verified().unwrap();
            let store = state.agent_availability_confirmations.verified().unwrap();
            assert!(store.runtime_identity(&input, "cursor").is_err());
            assert_eq!(
                store
                    .runtime_identity(&input, "opencode")
                    .unwrap()
                    .executable_path,
                root.join("healthy")
            );
            assert!(
                state
                    .agent_metadata
                    .lock()
                    .unwrap()
                    .configured_entry("cursor")
                    .is_err()
            );
        }
        return;
    }
    let initial = fs::read_to_string(baseline)
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let calls = || count() - initial;
    let persisted = || serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap();
    let settled = || {
        persisted()["settled"]
            .as_array()
            .unwrap()
            .iter()
            .any(|key| key == KEY)
    };
    let saved = || {
        state
            .agent_availability_confirmations
            .verified()
            .unwrap()
            .entries
            .contains_key(KEY)
    };
    task_supervisor::install(app);
    let owner = task_supervisor::supervisor(app).unwrap();
    let wait = || {
        assert!(
            drive(
                app,
                owner.wait_settled(Instant::now() + Duration::from_secs(15), false)
            )
            .unwrap()
        )
    };
    let lose_node = || {
        drive(
            app,
            crate::commands::node_runtime::select_node_runtime(
                app.clone(),
                state.clone(),
                Some(root.join("missing-node").display().to_string()),
            ),
        )
        .unwrap();
    };
    let held = control.join("held");
    let broken = control.join("broken-version");
    let explicit = || {
        drive(
            app,
            agent_availability::check_agent_runtime(
                app.clone(),
                state.clone(),
                "cursor".into(),
                Some("cursor-sdk".into()),
            ),
        )
        .unwrap()
    };
    if step == "restart" || step == "recover" {
        agent_availability::after_ready(app).unwrap();
        wait();
        assert!(settled() && saved());
        assert_eq!(calls(), if step == "restart" { 2 } else { 1 });
        assert!(
            state
                .agent_metadata
                .lock()
                .unwrap()
                .configured_entry("cursor")
                .is_err()
        );
        print_record(
            "sourceRestart",
            json!({"scenario":scenario,"step":step,"saved":saved(),"calls":calls(),"verified":false}),
        );
        return;
    }
    if step != "reopen" {
        assert!(!saved() && !settled());
    }
    match step {
        "interrupted" | "overlap" => fs::write(&held, "").unwrap(),
        "failed" => fs::write(&broken, "").unwrap(),
        "missing" => lose_node(),
        "reopen" => assert!(settled()),
        _ => unreachable!(),
    }
    agent_availability::after_ready(app).unwrap();
    if matches!(step, "interrupted" | "overlap") {
        drive(app, async {
            while calls() == 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        if step == "overlap" {
            let b = root.join("node");
            fs::write(
                &b,
                "#!/bin/sh\nPROBE_B=1 exec \"$SDABLE_TEST_NODE\" \"$@\"\n",
            )
            .unwrap();
            fs::set_permissions(&b, fs::Permissions::from_mode(0o755)).unwrap();
            drive(
                app,
                crate::commands::node_runtime::select_node_runtime(
                    app.clone(),
                    state.clone(),
                    Some(b.display().to_string()),
                ),
            )
            .unwrap();
            explicit();
            explicit();
            drive(app, async {
                let deadline = Instant::now() + Duration::from_secs(3);
                while !saved() && Instant::now() < deadline {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            });
            print_record(
                "concurrentRefresh",
                json!({"beforeRelease":calls(),"savedB":saved(),"versionCallsB":fs::read_to_string(&log).unwrap().lines().filter(|v|*v=="node-B").count()}),
            );
            assert!(saved() && settled());
            assert_eq!(
                fs::read_to_string(&log)
                    .unwrap()
                    .lines()
                    .filter(|v| *v == "node-B")
                    .count(),
                1
            );
            fs::remove_file(held).unwrap();
            wait();
            assert_eq!(calls(), 2);
            assert!(settled());
            assert_eq!(
                state
                    .agent_availability_confirmations
                    .verified()
                    .unwrap()
                    .entries[KEY]
                    .version
                    .as_deref(),
                Some("2.0.0")
            );
            return;
        }
        lose_node();
        fs::remove_file(held).unwrap();
    }
    wait();
    assert_eq!(settled(), step != "interrupted");
    let expected = match step {
        "interrupted" => 1,
        _ if scenario == "changed" => 2,
        _ => 0,
    };
    assert_eq!(calls(), expected);
    let row = || {
        let catalog = serde_json::to_value(
            drive(app, agent_connection::get_agent_catalog(state.clone())).unwrap(),
        )
        .unwrap();
        catalog["connectionLayers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["adapter"] == "cursor")
            .unwrap()
            .clone()
    };
    let layer = row();
    let option = &layer["availability"]["options"][0];
    assert!(layer["connectionWarning"].is_null());
    assert!(projections_and_capture::get_startup_diagnostics(app.state()).is_empty());
    if step == "failed" {
        assert!(option["diagnostic"].is_object(), "{option}");
        assert!(
            !persisted()
                .to_string()
                .contains("controlled version failure")
        );
        fs::remove_file(broken).unwrap();
    }
    if step == "missing" {
        print_record(
            "absentSdk",
            json!({"action":layer["nextAction"],"repair":layer["availability"]["repair"],"configured":saved()}),
        );
        assert_eq!(layer["nextAction"], "node");
        assert!(layer["availability"]["repair"].is_null());
        assert!(option["diagnostic"].is_null());
        assert_eq!(option["available"], false);
    }
    print_record(
        "sourceSchedule",
        json!({"scenario":scenario,"step":step,"settled":settled(),"saved":saved(),"calls":calls(),"diagnostic":option["diagnostic"].is_object()}),
    );
    if step == "reopen" {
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
        wait();
        assert_eq!(calls(), expected + 1);
        assert!(saved());
        assert_eq!(row()["availability"]["state"], "available");
        assert!(
            state
                .agent_metadata
                .lock()
                .unwrap()
                .configured_entry("cursor")
                .is_err()
        );
        print_record(
            "manualRecheck",
            json!({"scenario":scenario,"calls":calls(),"verified":false}),
        );
    }
}
