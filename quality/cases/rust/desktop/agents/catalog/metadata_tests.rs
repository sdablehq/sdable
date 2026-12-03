#![cfg(test)]
use super::*;

fn configured() -> AgentMetadataCache {
    let probe = AgentProbe {
        id: "codex".into(),
        name: "Codex".into(),
        runtime_contract: "codex-app-server-acp".into(),
        state: AgentProbeState::Ready,
        executable_path: Some("/fixture/codex".into()),
        version: Some("codex-cli 0.153.4".into()),
        account: None,
        account_signed_in: true,
        account_authentication_checked: true,
        account_authentication_detail: None,
        api_key_stored: false,
        authenticated: true,
        auth_method: Some("cli".into()),
        chat_capable: true,
        custom_path: false,
        detail: None,
    };
    let mut cache = AgentMetadataCache::default();
    cache.entries.insert(
        "codex".into(),
        AgentMetadataEntry {
            adapter: "codex".into(),
            runtime_fingerprint: AgentRuntimeFingerprint {
                agent: "codex".into(),
                runtime: "codex-app-server-acp".into(),
            },
            probe,
            models: Vec::new(),
            executable_path: "/fixture/codex".into(),
            version_major: version_major("codex-cli 0.153.4"),
            version: "codex-cli 0.153.4".into(),
            validated_at_ms: 0,
        },
    );
    cache
}

fn models(id: &str) -> Vec<AgentModelOption> {
    vec![AgentModelOption {
        provider_id: None,
        id: id.into(),
        name: id.into(),
        description: None,
        is_default: true,
        input_modalities: vec!["text".into()],
        image_input: Default::default(),
        default_reasoning_effort: Some("medium".into()),
        supported_reasoning_efforts: vec!["medium".into()],
        default_service_tier: None,
        supported_service_tiers: vec![],
    }]
}

#[test]
fn a_configuration_change_invalidates_models_but_never_the_ability_to_connect() {
    let mut cache = configured();
    let old = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.invalidate_configuration("codex").unwrap();
    assert!(cache.configured_entry("codex").is_err());
    assert!(cache.begin_model_discovery("codex").is_err());
    assert!(cache.ensure_model_discovery("codex").is_err());
    assert!(!cache.finish_model_discovery("codex", old, Ok(models("stale"))));
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/new-codex", "0.155.0"),
        )
        .unwrap();
    let fresh = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert!(cache.finish_model_discovery("codex", fresh, Ok(models("fresh"))));
    assert_eq!(cache.usable_entry("codex").unwrap().models[0].id, "fresh");
}

#[test]
fn a_recorded_agent_needs_no_verification_record() {
    let mut cache = configured();
    assert!(cache.configured_entry("codex").is_ok());
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert!(cache.finish_model_discovery("codex", ticket, Ok(models("gpt-6-astra"))));
    assert!(cache.usable_entry("codex").is_ok());
}

#[test]
fn restart_ignores_disk_models_and_does_not_persist_runtime_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("metadata.json");
    let mut cache = configured();
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", ticket, Ok(models("old-model")));
    fs::write(&path, serde_json::to_vec(&cache).unwrap()).unwrap();
    let mut restarted = AgentMetadataCache::load(&path).unwrap();
    assert!(restarted.entries["codex"].models.is_empty());
    assert!(restarted.model_discovery.is_empty());
    assert!(restarted.configured_entry("codex").is_ok());
    assert!(restarted.usable_entry("codex").is_err());
    let ticket = restarted.begin_model_discovery("codex").unwrap().unwrap();
    restarted.finish_model_discovery("codex", ticket, Ok(models("gpt-6-astra")));
    assert_eq!(
        restarted.usable_entry("codex").unwrap().models[0].id,
        "gpt-6-astra"
    );
    restarted.persist(&path).unwrap();
    let durable: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert!(durable["entries"]["codex"].get("models").is_none());
    assert!(durable.get("modelDiscovery").is_none());
    assert!(durable.get("definitions").is_none());
    assert!(
        durable["configurationTests"]["codex"]
            .get("catalog")
            .is_none()
    );
    assert!(
        durable["configurationTests"]["codex"]
            .get("modelCount")
            .is_none()
    );
}

#[test]
fn discovery_deduplicates_fails_closed_and_retries_without_retesting_configuration() {
    let mut cache = configured();
    assert!(cache.usable_entry("codex").unwrap_err().is_rejection());
    assert!(
        cache
            .configured_entry("missing")
            .unwrap_err()
            .is_rejection()
    );
    let first = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert_eq!(cache.begin_model_discovery("codex").unwrap(), None);
    cache.finish_model_discovery("codex", first, Err("Provider offline".into()));
    assert!(!cache.usable_entry("codex").unwrap_err().is_rejection());
    assert!(
        cache
            .usable_entry("codex")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Provider offline")
    );
    assert!(cache.configured_entry("codex").is_ok());
    let second = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", second, Ok(vec![]));
    assert_eq!(
        cache.model_discovery["codex"].state,
        ModelDiscoveryState::Failed
    );
    let third = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", third, Ok(models("gpt-6-astra")));
    assert!(cache.usable_entry("codex").is_ok());
}

#[test]
fn changed_configuration_discards_late_success_and_failure() {
    let mut cache = configured();
    let old = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.invalidate_models("codex");
    assert!(!cache.finish_model_discovery("codex", old, Ok(models("old"))));
    let current = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", current, Ok(models("current")));
    assert!(!cache.finish_model_discovery("codex", old, Err("late failure".into())));
    assert_eq!(cache.usable_entry("codex").unwrap().models[0].id, "current");
    cache.invalidate_configuration("codex").unwrap();
    assert!(cache.begin_model_discovery("codex").is_err());
}

#[test]
fn new_catalog_preserves_intent_selection_and_rejects_removed_model() {
    let mut cache = configured();
    let selection = crate::agents::intents::IntentSelection {
        agent: "codex".into(),
        model: "removed-model".into(),
        reasoning_effort: Some("medium".into()),
        service_tier: None,
        managed_execution_permission: None,
        runtime_fingerprint: cache.entries["codex"].runtime_fingerprint.clone(),
    };
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", ticket, Ok(models("gpt-6-astra")));
    assert!(crate::agents::intents::validate_selection(&selection, &cache).is_err());
    assert_eq!(selection.model, "removed-model");
    let entry = cache.usable_entry("codex").unwrap();
    assert!(entry.models.iter().any(|model| model.id == "gpt-6-astra"));
}

#[test]
#[cfg(unix)]
fn codex_provider_rpc_discovers_new_model_then_selection_admits_it() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("codex");
    fs::write(&executable, r##"#!/bin/sh
read initialize
printf '%s\n' '{"id":1,"result":{}}'
read initialized
read request
printf '%s\n' '{"id":2,"result":{"data":[{"model":"gpt-6-astra","displayName":"GPT-6-Astra","hidden":false,"isDefault":true,"supportedReasoningEfforts":[{"reasoningEffort":"medium"}],"defaultReasoningEffort":"medium"},{"model":"hidden-model","hidden":true}],"nextCursor":null}}'
"##).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let mut cache = configured();
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    let result = discover_models_blocking("codex", &executable, Path::new("/bin/sh"));
    assert!(cache.finish_model_discovery("codex", ticket, result));
    let entry = cache.usable_entry("codex").unwrap();
    assert_eq!(entry.models.len(), 1);
    assert_eq!(
        crate::agents::intents::validate_selection(
            &crate::agents::intents::IntentSelection {
                agent: "codex".into(),
                model: "gpt-6-astra".into(),
                reasoning_effort: Some("medium".into()),
                service_tier: None,
                managed_execution_permission: None,
                runtime_fingerprint: entry.runtime_fingerprint.clone()
            },
            &cache
        )
        .unwrap()
        .model,
        "gpt-6-astra"
    );
}

#[test]
#[cfg(unix)]
fn runtime_selection_cannot_query_the_previous_program_after_configuration_invalidation() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let previous = directory.path().join("codex-cli");
    let selected = directory.path().join("codex-app");
    for (path, model) in [(&previous, "model-a"), (&selected, "model-b")] {
        let script = r##"#!/bin/sh
printf 'queried\n' >> "$0.observed"
read initialize
printf '%s\n' '{"id":1,"result":{}}'
read initialized
read request
printf '%s\n' '{"id":2,"result":{"data":[{"model":"@MODEL@","displayName":"@MODEL@","hidden":false,"isDefault":true,"supportedReasoningEfforts":[],"defaultReasoningEffort":"medium"}],"nextCursor":null}}'
"##.replace("@MODEL@", model);
        fs::write(path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut configuration = AgentConfiguration::default();
    let mut cache = AgentMetadataCache::default();
    cache
        .record_initialized_runtime(
            "codex",
            &configuration,
            resolved(previous.to_str().unwrap(), "0.155.0"),
        )
        .unwrap();
    let old = cache.begin_model_discovery("codex").unwrap().unwrap();
    let old_result = discover_models_blocking("codex", &previous, Path::new("/bin/sh"));
    assert_eq!(old_result.as_ref().unwrap()[0].id, "model-a");

    set_runtime_selection(&mut configuration, "codex", "codex-app").unwrap();
    cache.invalidate_configuration("codex").unwrap();
    assert!(cache.begin_model_discovery("codex").is_err());
    assert!(cache.ensure_model_discovery("codex").is_err());
    assert!(cache.usable_entry("codex").is_err());

    cache
        .record_initialized_runtime(
            "codex",
            &configuration,
            resolved(selected.to_str().unwrap(), "0.155.0"),
        )
        .unwrap();
    let current = cache.begin_model_discovery("codex").unwrap().unwrap();
    let entry = cache.configured_entry("codex").unwrap();
    assert_eq!(entry.executable_path, selected);
    let result = discover_models_blocking("codex", &entry.executable_path, Path::new("/bin/sh"));
    assert!(cache.finish_model_discovery("codex", current, result));
    assert!(!cache.finish_model_discovery("codex", old, old_result));
    assert!(!cache.finish_model_discovery("codex", old, Err("old program failed".into())));
    assert_eq!(cache.usable_entry("codex").unwrap().models[0].id, "model-b");
    assert_eq!(
        fs::read_to_string(previous.with_extension("observed")).unwrap(),
        "queried\n"
    );
    assert_eq!(
        fs::read_to_string(selected.with_extension("observed")).unwrap(),
        "queried\n"
    );
}

#[test]
#[ignore = "uses the installed Codex account for read-only model discovery; sends no prompt"]
fn live_codex_catalog_admits_gpt6_without_persisting_models() {
    let executable = std::env::var("SDABLE_LIVE_CODEX").expect("explicit Codex executable");
    let node = std::env::var("SDABLE_LIVE_NODE").expect("explicit Node executable");
    let mut cache = configured();
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    let models = discover_models_blocking("codex", Path::new(&executable), Path::new(&node))
        .expect("live Codex model/list");
    println!(
        "Live Codex model IDs: {:?}",
        models.iter().map(|model| &model.id).collect::<Vec<_>>()
    );
    cache.finish_model_discovery("codex", ticket, Ok(models));
    let entry = cache.usable_entry("codex").unwrap();
    assert!(entry.models.iter().any(|model| model.id == "gpt-6-astra"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("metadata.json");
    cache.persist(&path).unwrap();
    assert!(
        AgentMetadataCache::load(&path)
            .unwrap()
            .usable_entry("codex")
            .is_err()
    );
}

fn resolved(path: &str, version: &str) -> AgentRuntimeIdentity {
    AgentRuntimeIdentity {
        executable_path: PathBuf::from(path),
        version: version.to_string(),
        version_major: version_major(version),
    }
}

#[test]
fn first_initialized_connection_creates_metadata_without_claiming_account_authentication() {
    let mut cache = AgentMetadataCache::default();
    assert!(cache.configured_entry("codex").is_err());
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/codex", "0.155.0"),
        )
        .unwrap();
    let entry = cache.configured_entry("codex").unwrap();
    assert_eq!(entry.runtime_fingerprint.runtime, "codex-app-server-acp");
    assert!(!entry.probe.authenticated);
    assert!(!entry.probe.account_authentication_checked);
    assert!(cache.usable_entry("codex").is_err());
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert!(cache.finish_model_discovery("codex", ticket, Ok(models("fresh"))));
    assert!(cache.usable_entry("codex").is_ok());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("metadata.json");
    cache.persist(&path).unwrap();
    let restarted = AgentMetadataCache::load(&path).unwrap();
    assert!(restarted.configured_entry("codex").is_ok());
    assert!(restarted.usable_entry("codex").is_err());
}

#[test]
fn initialized_connection_replaces_a_failed_historical_probe() {
    let mut cache = configured();
    cache.entries.get_mut("codex").unwrap().probe.state = AgentProbeState::Error;
    cache.entries.get_mut("codex").unwrap().probe.chat_capable = false;
    assert!(cache.configured_entry("codex").is_err());
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/codex", "codex-cli 0.153.4"),
        )
        .unwrap();
    assert!(cache.configured_entry("codex").is_ok());
}

#[test]
fn external_agent_self_update_invalidates_models_and_in_flight_discovery() {
    let mut cache = configured();
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache.finish_model_discovery("codex", ticket, Ok(models("old")));
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/codex", "codex-cli 0.153.4"),
        )
        .unwrap();
    assert_eq!(cache.usable_entry("codex").unwrap().models[0].id, "old");
    let stale_ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/updated-codex", "0.155.0"),
        )
        .unwrap();
    let entry = cache.configured_entry("codex").unwrap();
    assert_eq!(
        entry.executable_path,
        PathBuf::from("/fixture/updated-codex")
    );
    assert_eq!(
        entry.probe.executable_path.as_ref(),
        Some(&entry.executable_path)
    );
    assert_eq!(entry.probe.version.as_ref(), Some(&entry.version));
    assert!(cache.usable_entry("codex").is_err());
    assert!(!cache.finish_model_discovery("codex", stale_ticket, Ok(models("stale"))));
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert!(cache.finish_model_discovery("codex", ticket, Ok(models("fresh"))));
    assert_eq!(cache.usable_entry("codex").unwrap().models[0].id, "fresh");
}

#[test]
fn a_configuration_change_requires_initialization_even_after_restart() {
    let mut cache = configured();
    cache.invalidate_configuration("codex").unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("metadata.json");
    cache.persist(&path).unwrap();
    let mut cache = AgentMetadataCache::load(&path).unwrap();
    assert!(cache.configured_entry("codex").is_err());
    assert!(cache.usable_entry("codex").is_err());
    assert!(cache.begin_model_discovery("codex").is_err());
    assert!(cache.ensure_model_discovery("codex").is_err());
    cache
        .record_initialized_runtime(
            "codex",
            &AgentConfiguration::default(),
            resolved("/fixture/codex", "codex-cli 0.153.4"),
        )
        .unwrap();
    let ticket = cache.begin_model_discovery("codex").unwrap().unwrap();
    assert!(cache.finish_model_discovery("codex", ticket, Ok(models("fresh"))));
    assert!(cache.usable_entry("codex").is_ok());
}

#[cfg(unix)]
#[test]
fn runtime_identity_follows_a_moved_executable_and_reports_a_missing_one() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("codex");
    fs::write(&executable, "#!/bin/sh\necho 'codex-cli 0.155.0'\n").unwrap();
    let mut permissions = fs::metadata(&executable).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&executable, permissions).unwrap();

    let identity =
        runtime_identity_for_executable_blocking("codex", &executable, Path::new("/bin/sh"))
            .unwrap();
    assert_eq!(identity.executable_path, executable);
    assert_eq!(identity.version, "codex-cli 0.155.0");
    assert_eq!(identity.version_major, None);

    let missing = dir.path().join("moved-away");
    let error = runtime_identity_for_executable_blocking("codex", &missing, Path::new("/bin/sh"))
        .unwrap_err();
    assert!(
        error.as_error().to_string().contains("unavailable"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
}

#[test]
fn authentication_observations_survive_restart_and_replace_failed_checks_per_method() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("metadata.json");
    let mut cache = configured();
    for state in [
        AgentAuthenticationPreparationState::Error,
        AgentAuthenticationPreparationState::Ready,
    ] {
        cache.record_authentication(
            "codex",
            AgentAuthenticationOptionStatus {
                diagnostic: None,
                authentication_id: "account".into(),
                state,
                account: None,
                detail: None,
            },
        );
        cache.persist(&path).unwrap();
        cache = AgentMetadataCache::load(&path).unwrap();
        let inventory = cache.authentication_inventory("codex").unwrap();
        assert_eq!(
            inventory
                .iter()
                .find(|s| s.authentication_id == "account")
                .unwrap()
                .state,
            state
        );
        assert_eq!(
            inventory
                .iter()
                .find(|s| s.authentication_id == "api-key")
                .unwrap()
                .state,
            AgentAuthenticationPreparationState::Missing
        );
    }
}
