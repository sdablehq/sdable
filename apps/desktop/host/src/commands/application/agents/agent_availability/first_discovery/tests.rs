#![cfg(test)]
use super::*;

#[test]
fn eligible_sources_include_only_builtin_connected_sources() {
    let mut configuration = agents::AgentConfiguration::default();
    configuration
        .custom_agents
        .push(agents::CustomAgentDefinition {
            id: "custom-acp".into(),
            name: "Custom".into(),
            program: "/fixture/custom".into(),
            args: vec![],
            env: BTreeMap::new(),
        });
    let sources = eligible_sources(&configuration);
    let keys = sources
        .iter()
        .map(|(adapter, option)| source_key(adapter, option))
        .collect::<BTreeSet<_>>();
    assert!(keys.contains("claude:claude-cli"));
    assert!(keys.contains("codex:codex-cli"));
    assert!(keys.contains("codex:codex-app"));
    assert!(keys.contains("opencode:opencode-cli"));
    assert!(keys.contains("cursor:cursor-sdk"));
    assert!(!keys.iter().any(|key| key.starts_with("custom-acp:")));
    assert!(!keys.iter().any(|key| key.starts_with("deepseek:")));
    assert!(!keys.iter().any(|key| key.starts_with("pi:")));
}

#[test]
fn pending_sources_skip_saved_entries_and_settled_sources() {
    let eligible = eligible_sources(&agents::AgentConfiguration::default());
    let mut record = FirstDiscoveryRecord::default();
    record.settled.insert("claude:claude-cli".into());
    let resolved = BTreeSet::from(["codex:codex-cli".to_string()]);
    let pending = pending_sources(&record, &eligible, &resolved);
    assert!(
        !pending
            .iter()
            .any(|(adapter, option)| { source_key(adapter, option) == "claude:claude-cli" })
    );
    assert!(
        !pending
            .iter()
            .any(|(adapter, option)| source_key(adapter, option) == "codex:codex-cli")
    );
    assert!(
        pending
            .iter()
            .any(|(adapter, option)| source_key(adapter, option) == "codex:codex-app")
    );
    assert!(
        pending
            .iter()
            .any(|(adapter, option)| source_key(adapter, option) == "cursor:cursor-sdk")
    );
}

#[test]
fn schedule_round_trips_and_keeps_only_scheduling_facts() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("agent-connection-first-discovery.json");
    let mut record = FirstDiscoveryRecord::default();
    record.settled.insert("codex:codex-app".into());
    record.settled.insert("cursor:cursor-sdk".into());
    record.persist(&path).unwrap();
    let reopened = FirstDiscoveryRecord::load(&path).unwrap();
    assert_eq!(reopened.settled, record.settled);
    assert!(!reopened.completed);
    let mut completed = reopened.clone();
    completed.completed = true;
    completed.persist(&path).unwrap();
    assert!(FirstDiscoveryRecord::load(&path).unwrap().completed);
}

#[test]
fn definitions_for_targets_keep_only_requested_options() {
    let configuration = agents::AgentConfiguration::default();
    let targets = vec![("codex".to_string(), "codex-app".to_string())];
    let definitions = definitions_for_targets(&configuration, &targets);
    assert_eq!(definitions.len(), 1);
    let definition = &definitions[0];
    assert_eq!(definition.adapter, "codex");
    assert_eq!(definition.runtime_options.len(), 1);
    assert_eq!(definition.runtime_options[0].id, "codex-app");
}

#[test]
fn cursor_cli_upgrade_does_not_borrow_the_sdk() {
    let mut config = agents::AgentConfiguration::default();
    let mut metadata = agents::AgentMetadataCache::default();
    metadata
        .record_initialized_runtime(
            "cursor",
            &config,
            agents::AgentRuntimeIdentity {
                executable_path: "/old/cursor-agent".into(),
                version: "1".into(),
                version_major: Some(1),
            },
        )
        .unwrap();
    let entry = metadata.entries.get_mut("cursor").unwrap();
    entry.runtime_fingerprint.runtime = "cursor-agent-acp".into();
    entry.probe.runtime_contract = "cursor-agent-acp".into();
    let entries = RuntimeEntries::default();
    assert_eq!(
        config.runtime_selection("cursor").as_deref(),
        Some("cursor-sdk")
    );
    assert!(entries.runtime_identity(&config, "cursor").is_err());
    assert!(super::super::upgrade::reconcile_validation(&config, &entries, &mut metadata).unwrap());
    assert!(metadata.configured_entry("cursor").is_err());
    assert_eq!(
        metadata.connection_warnings["cursor"].context["runtime"],
        "cursor-sdk"
    );
    config
        .runtime_selections
        .insert("cursor".into(), "cursor-cli".into());
    assert_eq!(
        config.runtime_selection("cursor").as_deref(),
        Some("cursor-cli")
    );
    let sdk: RuntimeEntries = serde_json::from_value(serde_json::json!({"entries":{
        "cursor:cursor-sdk":{"command":"/current/sdk","version":"1"}
    }}))
    .unwrap();
    assert!(sdk.runtime_identity(&config, "cursor").is_err());
    let mut unverified = agents::AgentMetadataCache::default();
    assert!(!super::super::upgrade::reconcile_validation(&config, &sdk, &mut unverified).unwrap());
    assert_eq!(unverified.connection_warnings.len(), 1);
    assert_eq!(
        unverified.connection_warnings["cursor"].context["runtime"],
        "cursor-cli"
    );
    let mut fresh = agents::AgentMetadataCache::default();
    assert!(
        !super::super::upgrade::reconcile_validation(&Default::default(), &sdk, &mut fresh)
            .unwrap()
    );
    assert!(fresh.connection_warnings.is_empty());
}

#[test]
fn completed_legacy_schedule_only_probes_new_and_changed_contracts_once() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("schedule.json");
    std::fs::write(&path, r#"{"completed":true,"settled":["cursor:cursor-cli","codex:codex-cli","codex:codex-app","claude:claude-cli","opencode:opencode-cli"]}"#).unwrap();
    let configuration = agents::AgentConfiguration::default();
    let eligible = eligible_sources(&configuration);
    let mut definitions = agents::integration_definitions();
    let codex = definitions
        .iter_mut()
        .find(|d| d.adapter == "codex")
        .unwrap();
    codex
        .runtime_options
        .iter_mut()
        .find(|o| o.id == "codex-cli")
        .unwrap()
        .runtime_contract = "new-contract".into();
    let mut entries: RuntimeEntries = serde_json::from_value(serde_json::json!({"entries":{
        "codex:codex-cli":{"command":"/old/cli","version":"1"},
        "codex:codex-app":{"command":"/valid/app","version":"2"}
    }}))
    .unwrap();
    let mut record = FirstDiscoveryRecord::load(&path).unwrap();
    record.reconcile(&mut entries, &definitions);
    let pending = |r: &FirstDiscoveryRecord| {
        pending_sources(r, &eligible, &entries.entries.keys().cloned().collect())
            .into_iter()
            .map(|(a, o)| source_key(&a, &o))
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(
        pending(&record),
        BTreeSet::from(["codex:codex-cli".into(), "cursor:cursor-sdk".into()])
    );
    assert!(!entries.entries.contains_key("codex:codex-cli"));
    assert_eq!(
        entries.entries["codex:codex-app"].command,
        PathBuf::from("/valid/app")
    );
    record
        .settle(&path, &configuration, "codex:codex-cli".into())
        .unwrap();
    let mut resumed = FirstDiscoveryRecord::load(&path).unwrap();
    assert_eq!(
        pending(&resumed),
        BTreeSet::from(["cursor:cursor-sdk".into()])
    );
    resumed
        .settle(&path, &configuration, "cursor:cursor-sdk".into())
        .unwrap();
    let mut reopened = FirstDiscoveryRecord::load(&path).unwrap();
    reopened.reconcile(&mut entries, &definitions);
    assert!(pending_sources(&reopened, &eligible, &BTreeSet::new()).is_empty());
}

#[test]
fn first_visit_missing_and_failed_probes_settle_without_failure_history() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("schedule.json");
    let config = agents::AgentConfiguration::default();
    let eligible = eligible_sources(&config);
    let mut record = FirstDiscoveryRecord::load(&path).unwrap();
    assert!(!record.active);
    let mut entries = RuntimeEntries::default();
    record.reconcile(&mut entries, &agents::integration_definitions());
    assert!(!record.active);
    record.active = true;
    for (adapter, option) in &eligible {
        let definition = selected_runtime_definition(&config, adapter, option).unwrap();
        let source = if adapter == "claude" {
            Err("controlled resolution failure".into())
        } else {
            Ok(None)
        };
        let probe = agents::runtime_option_probe(
            adapter,
            &definition.runtime_options[0],
            None,
            source,
            None,
        );
        assert_eq!(probe.diagnostic.is_some(), adapter == "claude");
        assert!(!probe.available);
        record
            .settle(&path, &config, source_key(adapter, option))
            .unwrap();
    }
    let reopened = FirstDiscoveryRecord::load(&path).unwrap();
    assert!(reopened.completed);
    assert!(pending_sources(&reopened, &eligible, &BTreeSet::new()).is_empty());
    assert!(
        !std::fs::read_to_string(path)
            .unwrap()
            .contains("controlled resolution failure")
    );
}

#[test]
fn unsupported_schedule_is_rejected_without_rewriting_it() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("schedule.json");
    let raw = r#"{"version":2,"completed":true,"settled":[]}"#;
    std::fs::write(&path, raw).unwrap();
    assert!(FirstDiscoveryRecord::load(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), raw);
}
