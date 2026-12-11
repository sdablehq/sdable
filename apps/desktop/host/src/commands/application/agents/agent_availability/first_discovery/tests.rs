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
