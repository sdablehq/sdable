#![cfg(test)]
use super::*;
use crate::config_store::ConfigurationStore;

#[test]
fn renamed_custom_entry_reopens_with_original_launch_inputs_after_sibling_removal() {
    use agents::AgentConfiguration;
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("app.sqlite3");
    let mut initial = AgentConfiguration::default();
    for id in ["local-one", "local-two"] {
        initial.custom_agents.push(agents::CustomAgentDefinition {
            id: id.into(),
            name: id.into(),
            program: "/fixture/agent".into(),
            args: vec!["--acp".into(), "  a b  ".into(), "".into(), "a\nb".into()],
            env: BTreeMap::from([("MODE".into(), format!("  {id}=test  "))]),
        });
    }
    let owner = ConfigurationStore::fixture(
        &path,
        AgentConfiguration::storage_identity(),
        initial.clone(),
        AgentConfiguration::validate_storage,
    )
    .unwrap();
    let mut next = initial.clone();
    next.custom_agents[0].name = "Renamed".into();
    next.custom_agents.pop();
    owner.verified().unwrap().commit(next).unwrap();
    drop(owner);
    let reopened = ConfigurationStore::<AgentConfiguration>::open(
        &path,
        AgentConfiguration::storage_identity(),
        AgentConfiguration::validate_storage,
    )
    .unwrap();
    let saved = reopened.verified().unwrap();
    assert_eq!(saved.custom_agents[0].name, "Renamed");
    assert_eq!(
        custom_launch(&saved, "local-one"),
        custom_launch(&initial, "local-one")
    );
    let entries = RuntimeEntries::default();
    assert_eq!(
        entries
            .runtime_identity(&saved, "local-one")
            .unwrap()
            .executable_path,
        initial.custom_agents[0].program
    );
    assert!(!entries.options(&saved).contains_key("local-two"));
    assert!(entries.runtime_identity(&saved, "local-two").is_err());
}

#[test]
fn discovered_entry_commits_and_reopens_without_a_version_requirement() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("app.sqlite3");
    let owner = ConfigurationStore::fixture(
        &path,
        RuntimeEntries::storage_identity(),
        RuntimeEntries::default(),
        |_| Ok(()),
    )
    .unwrap();
    let configuration = agents::AgentConfiguration::default();
    let mut result = AgentAvailabilityObservation::unknown();
    result.options.insert(
        "codex".into(),
        vec![agents::AgentRuntimeOptionProbe {
            id: "codex-cli".into(),
            label: "CLI".into(),
            available: true,
            checked: true,
            executable_path: Some("/fixture/codex".into()),
            version: None,
            detail: None,
            diagnostic: None,
        }],
    );
    let mut next = RuntimeEntries::default();
    next.record(&result, &configuration);
    owner.lock().unwrap().commit(next).unwrap();
    drop(owner);
    let reopened = ConfigurationStore::<RuntimeEntries>::open(
        &path,
        RuntimeEntries::storage_identity(),
        |_| Ok(()),
    )
    .unwrap();
    let identity = reopened
        .verified()
        .unwrap()
        .runtime_identity(&configuration, "codex")
        .unwrap();
    assert_eq!(identity.executable_path, PathBuf::from("/fixture/codex"));
    assert_eq!(identity.version, "");
}

#[cfg(unix)]
#[test]
fn a_normal_missing_source_settles_without_a_failure_report() {
    let configuration = agents::AgentConfiguration::default();
    let option = agents::integration_definition("codex")
        .unwrap()
        .runtime_options
        .into_iter()
        .find(|option| option.id == "codex-cli")
        .unwrap();
    let probe =
        agents::runtime_option_probe("codex", &option, None, Ok(None), Some(Path::new("/bin/sh")));
    assert!(probe.checked);
    assert!(!probe.available);
    assert!(probe.diagnostic.is_none());
    assert!(probe.detail.is_some());
    let mut observation = AgentAvailabilityObservation::unknown();
    observation.options.insert("codex".into(), vec![probe]);
    let settled = settle_check(Ok(observation), |candidate| {
        let mut entries = RuntimeEntries::default();
        entries.record(candidate, &configuration);
        assert!(entries.entries.is_empty());
        Ok(())
    });
    assert!(settled.is_ok());
}

#[cfg(unix)]
#[test]
fn explicit_check_reports_source_diagnostics_without_revoking_saved_entry() {
    use crate::control_plane::task_supervisor::{TaskLifetime, TaskSupervisor};
    use sdable_core::error::ErrorScope;
    use std::{os::unix::fs::PermissionsExt, sync::Arc, time::Duration};
    for case in ["resolution", "version"] {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("codex");
        std::fs::write(&program, "#!/bin/sh\nprintf 'codex-cli 0.158.0\\n'\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let configuration = agents::AgentConfiguration::default();
        let option = agents::integration_definition("codex")
            .unwrap()
            .runtime_options
            .into_iter()
            .find(|option| option.id == "codex-cli")
            .unwrap();
        let successful = agents::runtime_option_probe(
            "codex",
            &option,
            None,
            Ok(Some(program.clone())),
            Some(Path::new("/bin/sh")),
        );
        assert!(successful.available);
        let mut previous = AgentAvailabilityObservation::unknown();
        previous.options.insert("codex".into(), vec![successful]);
        let mut saved = RuntimeEntries::default();
        saved.record(&previous, &configuration);
        let path = root.path().join("app.sqlite3");
        let store =
            ConfigurationStore::fixture(&path, RuntimeEntries::storage_identity(), saved, |_| {
                Ok(())
            })
            .unwrap();
        let executable = match case {
            "missing" => Ok(None),
            "resolution" => Err(ErrorScope::named("refresh_agent_availability")
                .message("login shell resolution failed at parse")
                .into()),
            _ => {
                std::fs::write(
                    &program,
                    "#!/bin/sh\nprintf 'version probe failed' >&2\nexit 17\n",
                )
                .unwrap();
                Ok(Some(program.clone()))
            }
        };
        let probe = agents::runtime_option_probe(
            "codex",
            &option,
            None,
            executable,
            Some(Path::new("/bin/sh")),
        );
        let source = probe
            .diagnostic
            .as_ref()
            .unwrap()
            .find_source::<ScopedError>()
            .unwrap()
            .clone();
        assert!(source.error_id().is_some());
        let mut observation = AgentAvailabilityObservation::unknown();
        observation.options.insert("codex".into(), vec![probe]);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let reported = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&reported);
        let supervisor = TaskSupervisor::new(
            runtime.handle().clone(),
            || {},
            move |error| {
                sink.lock().unwrap().push(error);
            },
        );
        supervisor
            .submit(
                "agentAvailabilityRefresh",
                TaskLifetime::Work,
                async move { TaskOutcome::from_scoped_result(Ok(observation)) },
                move |outcome| async move {
                    settle_check(outcome.and_then(|result| result), |candidate| {
                        let mut owner = store.lock()?;
                        let mut next = owner.clone();
                        next.record(candidate, &configuration);
                        owner.commit(next)
                    })
                },
            )
            .unwrap();
        runtime
            .block_on(supervisor.finish_work(Duration::from_secs(3)))
            .unwrap();
        let reports = reported.lock().unwrap();
        assert_eq!(reports.len(), 1, "{case}");
        assert_eq!(reports[0].error_id(), source.error_id());
        assert_eq!(reports[0].code, source.code);
        assert_eq!(reports[0].technical_detail, source.technical_detail);
        let reopened = ConfigurationStore::<RuntimeEntries>::open(
            &path,
            RuntimeEntries::storage_identity(),
            |_| Ok(()),
        )
        .unwrap();
        let identity = reopened
            .verified()
            .unwrap()
            .runtime_identity(&agents::AgentConfiguration::default(), "codex")
            .unwrap();
        assert_eq!(identity.executable_path, program);
        if case == "version" {
            assert_eq!(identity.version, "codex-cli 0.158.0");
        }
    }
}

#[test]
fn opencode_saved_version_survives_reopen_and_stays_with_its_entry() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("app.sqlite3");
    let configuration = agents::AgentConfiguration::default();
    let mut entries = RuntimeEntries::default();
    entries.entries.insert(
        "opencode:native".into(),
        entrypoints::RuntimeEntry {
            command: "/fixture/opencode".into(),
            version: Some("2.0.1".into()),
        },
    );
    let option = configuration.runtime_selection("opencode").unwrap();
    let saved = entries.entries.remove("opencode:native").unwrap();
    entries.entries.insert(format!("opencode:{option}"), saved);
    let store =
        ConfigurationStore::fixture(&path, RuntimeEntries::storage_identity(), entries, |_| {
            Ok(())
        })
        .unwrap();
    drop(store);
    let reopened = ConfigurationStore::<RuntimeEntries>::open(
        &path,
        RuntimeEntries::storage_identity(),
        |_| Ok(()),
    )
    .unwrap();
    let identity = reopened
        .verified()
        .unwrap()
        .runtime_identity(&configuration, "opencode")
        .unwrap();
    assert_eq!(identity.version_major, Some(2));
    assert_eq!(identity.version, "2.0.1");
    let mut different = configuration;
    different
        .runtime_selections
        .insert("opencode".into(), "other-source".into());
    assert!(
        reopened
            .verified()
            .unwrap()
            .runtime_identity(&different, "opencode")
            .is_err()
    );
}

#[cfg(unix)]
#[test]
fn persisted_invalid_custom_and_builtin_selection_reject_before_process_start() {
    use std::os::unix::fs::PermissionsExt;
    for adapter in ["custom-check", "opencode"] {
        let root = tempfile::tempdir().unwrap();
        let marker = root.path().join("started");
        let program = root.path().join("agent");
        std::fs::write(
            &program,
            format!("#!/bin/sh\ntouch '{}'\nexit 7\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut configuration = agents::AgentConfiguration::default();
        configuration
            .custom_agents
            .push(agents::CustomAgentDefinition {
                id: "custom-check".into(),
                name: "Custom check".into(),
                program: program.clone(),
                args: vec![],
                env: BTreeMap::new(),
            });
        let default = configuration.runtime_selection(adapter).unwrap();
        let mut entries = RuntimeEntries::default();
        entries.entries.insert(
            format!("{adapter}:{default}"),
            entrypoints::RuntimeEntry {
                command: program.clone(),
                version: Some("1.0.0".into()),
            },
        );
        entries.entries.insert(
            format!("{adapter}:removed"),
            entrypoints::RuntimeEntry {
                command: program.clone(),
                version: Some("1.0.0".into()),
            },
        );
        configuration
            .runtime_selections
            .insert(adapter.into(), "removed".into());
        let path = root.path().join("app.sqlite3");
        let owner = ConfigurationStore::fixture(
            &path,
            agents::AgentConfiguration::storage_identity(),
            configuration,
            |_| Ok(()),
        )
        .unwrap();
        drop(owner);
        let owner = ConfigurationStore::<agents::AgentConfiguration>::open(
            &path,
            agents::AgentConfiguration::storage_identity(),
            |_| Ok(()),
        )
        .unwrap();
        let persisted = owner.verified().unwrap();
        let sessions = crate::agent_runtime::SessionController::default();
        let result = entries
            .runtime_identity(&persisted, adapter)
            .and_then(|identity| {
                sessions.prepare_at_generation(
                    adapter,
                    sessions.preparation_generation(adapter)?,
                    &identity.executable_path,
                    None,
                    None,
                    None,
                    None,
                    persisted
                        .custom_agents
                        .iter()
                        .find(|custom| custom.id == adapter),
                )
            });
        assert!(
            result
                .err()
                .expect("invalid runtime must reject")
                .as_error()
                .to_string()
                .contains("Invalid runtime selection")
        );
        assert!(
            !marker.exists(),
            "invalid selection must never launch its saved program"
        );
        let mut defaulted = persisted.clone();
        defaulted.runtime_selections.remove(adapter);
        assert_eq!(
            entries
                .runtime_identity(&defaulted, adapter)
                .unwrap()
                .executable_path,
            program
        );
        assert!(!defaulted.runtime_selections.contains_key(adapter));
        defaulted
            .runtime_selections
            .insert(adapter.into(), default.clone());
        assert!(entries.runtime_identity(&defaulted, adapter).is_ok());
        assert_eq!(defaulted.runtime_selections[adapter], default);
        assert_eq!(persisted.runtime_selections[adapter], "removed");
        let mut reselected = persisted.clone();
        drop(persisted);
        agents::set_runtime_selection(&mut reselected, adapter, &default).unwrap();
        owner.verified().unwrap().commit(reselected).unwrap();
        drop(owner);
        let reopened = ConfigurationStore::<agents::AgentConfiguration>::open(
            &path,
            agents::AgentConfiguration::storage_identity(),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(
            entries
                .runtime_identity(&reopened.verified().unwrap(), adapter)
                .unwrap()
                .executable_path,
            program
        );
        assert!(!marker.exists());
    }
}

#[test]
fn current_discovery_failure_overrides_readback_without_replacing_execution_input() {
    for (had_saved_entry, version_failed) in [(false, false), (true, false), (true, true)] {
        let configuration = agents::AgentConfiguration::default();
        let mut entries = RuntimeEntries::default();
        if had_saved_entry {
            entries.entries.insert(
                "opencode:opencode-cli".into(),
                entrypoints::RuntimeEntry {
                    command: "/previous/opencode".into(),
                    version: Some("1.0.0".into()),
                },
            );
        }
        let original = serde_json::to_value(&entries).unwrap();
        let mut current = AgentAvailabilityObservation::unknown();
        let mut candidate = AgentAvailabilityObservation::unknown();
        candidate.options.insert(
            "opencode".into(),
            vec![agents::AgentRuntimeOptionProbe {
                id: "opencode-cli".into(),
                label: "CLI".into(),
                available: version_failed,
                checked: true,
                version: None,
                executable_path: version_failed.then(|| "/previous/opencode".into()),
                detail: Some("selected program was not found".into()),
                diagnostic: Some(
                    sdable_core::error::ErrorScope::named("refresh_agent_availability")
                        .message("selected program was not found")
                        .into(),
                ),
            }],
        );
        let outcome = settle_check(Ok(candidate), |candidate| {
            current.record(candidate);
            entries.record(candidate, &configuration);
            Ok(())
        });
        assert!(outcome.is_err());
        assert_eq!(serde_json::to_value(&entries).unwrap(), original);
        let options = project_options(&entries, &configuration, &current);
        let selected = &options["opencode"][0];
        assert_eq!(selected.available, version_failed);
        assert!(selected.diagnostic.is_some());
        let layers = super::super::agent_connection_projection::project_connection_layers(
            "opencode",
            false,
            crate::agent_connectors::AgentConnectorStatus {
                adapter: "opencode".into(),
                state: "notRequired".into(),
                version: None,
                detail: None,
                diagnostic: None,
                support_source: None,
            },
            None,
            super::super::agent_connection_projection::AgentConnectionState::Disconnected,
            None,
            vec![],
            &AgentNodeAvailability::default(),
            vec![],
            options["opencode"].clone(),
            vec![],
            "provider",
            "opencode-cli",
        );
        let projected = serde_json::to_value(layers).unwrap();
        assert_eq!(
            projected["availability"]["state"],
            if version_failed {
                "available"
            } else {
                "missing"
            }
        );
        assert_eq!(
            projected["nextAction"],
            if version_failed {
                "authenticate"
            } else {
                "download"
            }
        );
        assert!(projected["availability"]["options"][0]["diagnostic"].is_object());

        assert_eq!(
            entries.runtime_identity(&configuration, "opencode").is_ok(),
            had_saved_entry
        );
        let restarted = project_options(
            &entries,
            &configuration,
            &AgentAvailabilityObservation::unknown(),
        );
        assert_eq!(!restarted["opencode"].is_empty(), had_saved_entry);
    }
}

#[cfg(unix)]
#[test]
fn first_version_failure_keeps_located_input_for_real_acp_and_explicit_retry() {
    use crate::commands::agent_preparation::tests::{initialize, peer};
    for empty in [false, true] {
        let (root, program) = peer();
        let original = std::fs::read_to_string(&program).unwrap();
        let source = original.replace(
            "process.stdout.write('v22.20.0\\n');",
            if empty {
                ""
            } else {
                "process.stderr.write('version failure'); process.exit(17);"
            },
        );
        assert_ne!(source, original);
        std::fs::write(&program, &source).unwrap();
        let configuration = agents::AgentConfiguration::default();
        let option = agents::integration_definition("opencode")
            .unwrap()
            .runtime_options
            .remove(0);
        let probe = agents::runtime_option_probe(
            "opencode",
            &option,
            None,
            Ok(Some(program.clone())),
            None,
        );
        assert!(probe.available);
        assert!(probe.diagnostic.is_some());
        assert!(probe.version.is_none());
        let mut observation = AgentAvailabilityObservation::unknown();
        observation.options.insert("opencode".into(), vec![probe]);
        let mut entries = RuntimeEntries::default();
        entries.record(&observation, &configuration);
        let path = root.path().join("entries.sqlite");
        let store = crate::config_store::ConfigurationStore::<RuntimeEntries>::fixture(
            &path,
            RuntimeEntries::storage_identity(),
            RuntimeEntries::default(),
            |_| Ok(()),
        )
        .unwrap();
        store.lock().unwrap().commit(entries).unwrap();
        drop(store);
        let store = crate::config_store::ConfigurationStore::<RuntimeEntries>::open(
            &path,
            RuntimeEntries::storage_identity(),
            |_| Ok(()),
        )
        .unwrap();
        let identity = store
            .verified()
            .unwrap()
            .runtime_identity(&configuration, "opencode")
            .unwrap();
        assert_eq!(identity.executable_path, program);
        assert!(identity.version.is_empty());
        let sessions = crate::agent_runtime::SessionController::default();
        let connection = initialize(&sessions, &identity.executable_path, 0).unwrap();
        assert!(sessions.preparation_is_live("opencode", &connection));
        let mut cache = agents::AgentMetadataCache::default();
        cache
            .record_initialized_runtime("opencode", &configuration, identity)
            .unwrap();
        let unknown = agents::discover_models_with_metadata(
            "opencode",
            &program,
            None,
            cache.entries.get("opencode"),
            Some(root.path()),
            agents::ModelDiscoveryBudget::default(),
        )
        .unwrap_err();
        assert!(unknown.as_error().to_string().contains("无法识别"));
        assert_eq!(
            std::fs::read_to_string(root.path().join("node-probes"))
                .unwrap()
                .lines()
                .count(),
            1
        );
        std::fs::write(&program, original.replace("v22.20.0", "1.0.0")).unwrap();
        let recovered = agents::runtime_option_probe(
            "opencode",
            &option,
            None,
            Ok(Some(program.clone())),
            None,
        );
        assert!(recovered.diagnostic.is_none());
        observation
            .options
            .insert("opencode".into(), vec![recovered]);
        let mut entries = store.verified().unwrap().clone();
        entries.record(&observation, &configuration);
        store.lock().unwrap().commit(entries).unwrap();
        assert_eq!(
            store
                .verified()
                .unwrap()
                .runtime_identity(&configuration, "opencode")
                .unwrap()
                .version_major,
            Some(1)
        );
    }
}
