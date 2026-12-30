#![cfg(test)]
use super::*;
use crate::agents::{AgentMetadataEntry, AgentModelOption, AgentProbe, AgentProbeState};
use crate::config_store::{fixture_envelope, fixture_value, replace_fixture_envelope};
use std::fs;

fn selection(agent: &str) -> IntentSelection {
    IntentSelection {
        agent: agent.into(),
        model: "model".into(),
        reasoning_effort: Some("high".into()),
        service_tier: None,
        managed_execution_permission: None,
        runtime_fingerprint: AgentRuntimeFingerprint {
            agent: agent.into(),
            runtime: "acp".into(),
        },
    }
}

fn executable(agent: &str, permission: AgentPermissionMode) -> IntentSelection {
    IntentSelection {
        managed_execution_permission: Some(permission),
        ..selection(agent)
    }
}

fn configuration() -> AgentIntentConfiguration {
    AgentIntentConfiguration {
        default_selections: vec![
            executable("first", AgentPermissionMode::RequestApproval),
            executable("second", AgentPermissionMode::RequestApproval),
        ],
        ..Default::default()
    }
}

fn catalog() -> AgentMetadataCache {
    let mut catalog = AgentMetadataCache::default();
    for agent in ["first", "second"] {
        catalog.entries.insert(
            agent.into(),
            AgentMetadataEntry {
                adapter: agent.into(),
                runtime_fingerprint: selection(agent).runtime_fingerprint,
                probe: AgentProbe {
                    id: agent.into(),
                    name: agent.into(),
                    runtime_contract: "acp".into(),
                    state: AgentProbeState::Ready,
                    executable_path: Some("/fixture/agent".into()),
                    version: None,
                    account: None,
                    account_signed_in: true,
                    account_authentication_checked: true,
                    account_authentication_detail: None,
                    api_key_stored: false,
                    authenticated: true,
                    auth_method: None,
                    chat_capable: true,
                    custom_path: true,
                    detail: None,
                },
                models: vec![],
                executable_path: "/fixture/agent".into(),
                version: "fixture".into(),
                version_major: None,
                validated_at_ms: 0,
            },
        );
        let generation = catalog.begin_model_discovery(agent).unwrap().unwrap();
        assert!(catalog.finish_model_discovery(
            agent,
            generation,
            Ok(vec![AgentModelOption {
                provider_id: None,
                id: "model".into(),
                name: "Model".into(),
                description: None,
                is_default: true,
                input_modalities: vec!["text".into()],
                image_input: Default::default(),
                default_reasoning_effort: Some("low".into()),
                supported_reasoning_efforts: vec!["low".into(), "high".into()],
                default_service_tier: Some("fast".into()),
                supported_service_tiers: vec!["fast".into()],
            }])
        ));
    }
    catalog
}

#[test]
fn default_fallback_and_recovery_use_current_catalog_without_rewriting_settings() {
    let configuration = configuration();
    let before = configuration.clone();
    let mut catalog = catalog();
    catalog.entries.get_mut("first").unwrap().models.clear();
    let resolved = configuration.resolve(AgentIntent::Draft, &catalog, None, |_, _| Ok(()));
    assert_eq!(resolved.selection.unwrap().agent, "second");
    assert_eq!(resolved.failures.len(), 1);
    catalog.entries.get_mut("first").unwrap().models = catalog.entries["second"].models.clone();
    assert_eq!(
        configuration
            .resolve(AgentIntent::Draft, &catalog, None, |_, _| Ok(()))
            .selection
            .unwrap()
            .agent,
        "first"
    );
    assert_eq!(configuration, before);
}

#[test]
fn explicit_invalid_selection_never_falls_back() {
    let mut configuration = configuration();
    let mut explicit = executable("first", AgentPermissionMode::RequestApproval);
    explicit.model = "retired-model".into();
    configuration.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: Some(explicit),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    let resolved = configuration.resolve(AgentIntent::Execute, &catalog(), None, |_, _| Ok(()));
    assert!(resolved.selection.is_none());
    assert_eq!(resolved.failures.len(), 1);
    assert!(resolved.failures[0].contains("retired-model"));
}

#[test]
fn capability_owner_can_reject_a_catalog_ready_candidate() {
    let resolved =
        configuration().resolve(AgentIntent::Review, &catalog(), None, |choice, intent| {
            assert_eq!(intent, AgentIntent::Review);
            if choice.agent == "first" {
                Err("read-only review tools unavailable".into())
            } else {
                Ok(())
            }
        });
    assert_eq!(resolved.selection.unwrap().agent, "second");
    assert!(resolved.failures[0].contains("review tools"));
}

#[test]
fn all_unqualified_or_unconfigured_choices_fail_closed() {
    assert!(
        AgentIntentConfiguration::default()
            .resolve(AgentIntent::Discuss, &catalog(), None, |_, _| Ok(()))
            .selection
            .is_none()
    );
    let resolved = configuration().resolve(AgentIntent::Discuss, &catalog(), None, |_, _| {
        Err("unsupported".into())
    });
    assert!(resolved.selection.is_none());
    assert_eq!(resolved.failures.len(), 2);
}

#[test]
fn saved_dimensions_are_never_synthesized_or_dropped() {
    let mut catalog = catalog();
    let choice = selection("first");
    let valid = validate_selection(&choice, &catalog).unwrap();
    assert_eq!(valid.reasoning_effort.as_deref(), Some("high"));
    assert_eq!(valid.service_tier, None);
    let mut invalid = choice.clone();
    invalid.reasoning_effort = None;
    assert!(validate_selection(&invalid, &catalog).is_err());
    invalid = choice.clone();
    invalid.service_tier = Some("turbo".into());
    assert!(validate_selection(&invalid, &catalog).is_err());
    invalid = choice.clone();
    invalid.runtime_fingerprint.runtime = "changed".into();
    assert!(validate_selection(&invalid, &catalog).is_err());
    catalog.entries.get_mut("first").unwrap().models[0]
        .supported_reasoning_efforts
        .clear();
    assert!(validate_selection(&choice, &catalog).is_err());
}

#[test]
fn detection_projection_does_not_promote_unknown_or_loading_to_qualified() {
    let choice = selection("first");
    let mut catalog = catalog();
    assert_eq!(
        selection_status(&choice, &catalog),
        IntentSelectionStatus::Qualified
    );
    catalog.invalidate_models("first");
    assert_eq!(
        selection_status(&choice, &catalog),
        IntentSelectionStatus::Unknown
    );
    let generation = catalog.begin_model_discovery("first").unwrap().unwrap();
    assert_eq!(
        selection_status(&choice, &catalog),
        IntentSelectionStatus::Checking
    );
    catalog.finish_model_discovery("first", generation, Err("catalog unavailable".into()));
    assert!(matches!(
        selection_status(&choice, &catalog),
        IntentSelectionStatus::Unavailable { .. }
    ));
}

fn managed(
    path: &std::path::Path,
) -> crate::config_store::ConfigurationStore<AgentIntentConfiguration> {
    crate::config_store::ConfigurationStore::fixture(
        path,
        AgentIntentConfiguration::storage_identity(),
        AgentIntentConfiguration::default(),
        AgentIntentConfiguration::validate_storage,
    )
    .unwrap()
}

#[test]
fn save_is_atomic_revision_checked_and_does_not_publish_empty_drafts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("agent-intents.json");
    let owner = managed(&path);
    let stale = owner.view().unwrap().revision.unwrap();
    let mut candidate = configuration();
    candidate.content_revision = 1;
    owner.lock().unwrap().commit(candidate.clone()).unwrap();
    let encoded = fixture_envelope(&path, &AgentIntentConfiguration::storage_identity());
    assert!(owner.lock().unwrap().require_revision(&stale).is_err());
    candidate.default_selections.clear();
    assert!(owner.lock().unwrap().commit(candidate).is_err());
    let mut blank = configuration();
    blank.default_selections.push(selection(""));
    assert!(owner.lock().unwrap().commit(blank).is_err());
    assert_eq!(
        fixture_envelope(&path, &AgentIntentConfiguration::storage_identity()),
        encoded
    );
    assert_eq!(
        fixture_value::<AgentIntentConfiguration>(
            &path,
            &AgentIntentConfiguration::storage_identity()
        ),
        owner.lock().unwrap().clone()
    );
    assert!(encoded.get("schemaVersion").is_none());
    assert!(encoded.get("containerVersion").is_none());
    assert!(encoded["data"].get("schemaVersion").is_none());
    assert!(encoded["data"].get("revision").is_none());
    assert_eq!(encoded["data"]["contentRevision"], 1);
}

#[test]
fn subagent_model_preference_persists_under_managed_revision() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("agent-intents.json");
    let owner = managed(&path);
    let stale = owner.view().unwrap().revision.unwrap();
    let mut selected = configuration();
    selected.content_revision = 1;
    selected.subagent_model_preference = SubagentModelPreference::Cost;
    owner.lock().unwrap().commit(selected).unwrap();
    assert_eq!(
        fixture_value::<AgentIntentConfiguration>(
            &path,
            &AgentIntentConfiguration::storage_identity()
        )
        .subagent_model_preference,
        SubagentModelPreference::Cost
    );

    assert!(owner.lock().unwrap().require_revision(&stale).is_err());
    let persisted: AgentIntentConfiguration =
        fixture_value(&path, &AgentIntentConfiguration::storage_identity());
    assert_eq!(persisted.content_revision, 1);
    assert_eq!(
        persisted.subagent_model_preference,
        SubagentModelPreference::Cost
    );
    drop(owner);
    let mut current = fixture_envelope(&path, &AgentIntentConfiguration::storage_identity());
    current["data"]
        .as_object_mut()
        .unwrap()
        .remove("subagentModelPreference");
    replace_fixture_envelope(
        &path,
        &AgentIntentConfiguration::storage_identity(),
        &current,
    );
    assert!(
        crate::config_store::ConfigurationStore::<AgentIntentConfiguration>::open(
            &path,
            AgentIntentConfiguration::storage_identity(),
            AgentIntentConfiguration::validate_storage
        )
        .is_err()
    );
}

#[test]
fn invalid_subagent_model_preference_is_rejected() {
    let mut json = serde_json::to_value(configuration()).unwrap();
    json["subagentModelPreference"] = serde_json::json!("fastest");
    assert!(serde_json::from_value::<AgentIntentConfiguration>(json).is_err());
    let mut missing = serde_json::to_value(configuration()).unwrap();
    missing
        .as_object_mut()
        .unwrap()
        .remove("subagentModelPreference");
    assert!(serde_json::from_value::<AgentIntentConfiguration>(missing).is_err());
}

#[test]
fn corrupt_files_are_preserved_and_review_guidance_is_configurable() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("agent-intents.json");
    fs::write(&path, b"broken").unwrap();
    assert!(
        crate::config_store::ConfigurationStore::fixture(
            &path,
            AgentIntentConfiguration::storage_identity(),
            AgentIntentConfiguration::default(),
            AgentIntentConfiguration::validate_storage
        )
        .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"broken");
    let mut configuration = configuration();
    assert_eq!(configuration.prompt(AgentIntent::Review), "");
    configuration.intents.insert(
        AgentIntent::Review,
        IntentSettings {
            selection: None,
            prompt: Some(String::new()),
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    configuration.validate().unwrap();
    let mut json = serde_json::to_value(&configuration).unwrap();
    json["intents"]["unknown"] = serde_json::json!({"selection":null,"prompt":null});
    assert!(serde_json::from_value::<AgentIntentConfiguration>(json).is_err());
}

#[test]
fn external_edits_are_not_overwritten_and_admitted_prompts_remain_exact() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("agent-intents.json");
    let owner = managed(&path);
    owner.lock().unwrap().commit(configuration()).unwrap();
    let original = owner.lock().unwrap().clone();
    let admitted = original.prompt(AgentIntent::Draft).to_string();
    let mut external = original.clone();
    external.intents.insert(
        AgentIntent::Draft,
        IntentSettings {
            selection: None,
            prompt: Some("external".into()),
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    let (_, bytes) = sdable_core::configuration_storage::serialize_current(
        &AgentIntentConfiguration::storage_identity(),
        &external,
        AgentIntentConfiguration::validate_storage,
    )
    .unwrap();
    let mut admitted_edit = owner.lock().unwrap();
    let envelope = serde_json::from_slice(&bytes).unwrap();
    replace_fixture_envelope(
        &path,
        &AgentIntentConfiguration::storage_identity(),
        &envelope,
    );
    assert!(admitted_edit.commit(configuration()).is_err());
    assert_eq!(*admitted_edit, original);
    assert_eq!(
        fixture_envelope(&path, &AgentIntentConfiguration::storage_identity()),
        envelope
    );
    assert_eq!(admitted, "");
    drop(admitted_edit);
    drop(owner);
    let reopened = managed(&path);
    assert_eq!(
        reopened.verified().unwrap().prompt(AgentIntent::Draft),
        "external"
    );
}

#[test]
fn initialization_projection_distinguishes_configuration_failure_and_retry() {
    use crate::agents::AgentInitializationState::*;
    let mut metadata = catalog();
    assert_eq!(metadata.initialization_state("missing"), Unconfigured);
    assert_eq!(metadata.initialization_state("first"), Ready);
    metadata.invalidate_models("first");
    assert_eq!(metadata.initialization_state("first"), Initializing);
    let generation = metadata.begin_model_discovery("first").unwrap().unwrap();
    assert!(metadata.begin_model_discovery("first").unwrap().is_none());
    let source = crate::control_plane::process::execution_timed_out(
        "modelCatalog",
        std::time::Duration::from_secs(30),
        std::time::Duration::from_secs(30),
        None,
    );
    let source = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(source);
    let source_id = source.error_id().map(str::to_owned);
    metadata.finish_model_discovery("first", generation, Err(source.into()));
    assert_eq!(metadata.initialization_state("first"), Failed);
    assert_eq!(metadata.initialization_state("second"), Ready);
    let failure = sdable_core::error::ErrorScope::named("get_agent_catalog")
        .capture(metadata.usable_entry("first").unwrap_err());
    assert_eq!(
        failure.code,
        sdable_core::error::ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert_eq!(failure.error_id(), source_id.as_deref());
    let retry = metadata.begin_model_discovery("first").unwrap().unwrap();
    assert_eq!(metadata.initialization_state("first"), Initializing);
    assert!(!metadata.finish_model_discovery("first", generation, Err("late old failure".into())));
    let models = metadata.entries["second"].models.clone();
    assert!(metadata.finish_model_discovery("first", retry, Ok(models)));
    assert_eq!(metadata.initialization_state("first"), Ready);
    metadata.entries.remove("first");
    assert_eq!(metadata.initialization_state("first"), Unconfigured);
}

#[test]
fn unresolved_intent_preserves_human_display_target_without_send_authority() {
    let mut config = configuration();
    let mut metadata = catalog();
    metadata.invalidate_models("first");
    metadata.invalidate_models("second");
    let pending = config.resolve(AgentIntent::Draft, &metadata, None, |_, _| Ok(()));
    assert!(pending.selection.is_none());
    assert_eq!(
        pending.display_target,
        Some(config.default_selections[0].clone())
    );
    config.intents.insert(
        AgentIntent::Draft,
        IntentSettings {
            selection: Some(selection("second")),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    let explicit = config.resolve(AgentIntent::Draft, &metadata, None, |_, _| Ok(()));
    assert!(explicit.selection.is_none());
    assert_eq!(explicit.display_target, Some(selection("second")));
    let generation = metadata.begin_model_discovery("second").unwrap().unwrap();
    let ready_models = catalog().entries["second"].models.clone();
    metadata.finish_model_discovery("second", generation, Ok(ready_models));
    let ready = config.resolve(AgentIntent::Draft, &metadata, None, |_, _| Ok(()));
    assert_eq!(ready.display_target, ready.selection);
    assert!(ready.selection.is_some());
}

#[test]
fn three_independent_preferences_capture_guidance_without_changing_model_or_prompt() {
    use sdable_core::session::{AgentTrigger, SessionSpace, SessionStore};
    let mut config = configuration();
    config.content_revision = 8;
    config.subagent_model_preference = SubagentModelPreference::Cost;
    let mut store = SessionStore::default();
    let mut session = store
        .open_global_session(
            &sdable_core::ProjectId::from("p".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    for trigger in [
        AgentTrigger::ProjectAssistant,
        AgentTrigger::ChangeNewSession,
        AgentTrigger::Run,
    ] {
        session.trigger = Some(trigger);
        config.intents.insert(
            trigger.intent(),
            IntentSettings {
                selection: None,
                prompt: Some("  exact user prompt\n".into()),
                prefer_subagents: true,
                reuse_worker: None,
                observation: None,
            },
        );
        let before = config.clone();
        let captured = config.turn_snapshot(&session).unwrap();
        assert_eq!(captured.configuration_revision, 8);
        assert_eq!(
            captured.subagent_model_preference,
            Some(SubagentModelPreference::Cost)
        );
        assert!(captured.prompt.starts_with("  exact user prompt\n\n\n"));
        assert!(captured.prompt.contains("prefer delegating bounded work"));
        assert_eq!(config, before);
        config
            .intents
            .get_mut(&trigger.intent())
            .unwrap()
            .prefer_subagents = false;
        config.subagent_model_preference = SubagentModelPreference::Capability;
        let next = config.turn_snapshot(&session).unwrap();
        assert_eq!(
            next.prompt,
            crate::agent_runtime::capabilities::for_session(&session)
                .stamp_prompt("  exact user prompt\n")
        );
        assert_eq!(
            next.subagent_model_preference,
            Some(SubagentModelPreference::Capability)
        );
        assert_eq!(
            captured.subagent_model_preference,
            Some(SubagentModelPreference::Cost)
        );
        config.subagent_model_preference = SubagentModelPreference::Cost;
    }
    assert_eq!(
        config.default_selections,
        configuration().default_selections
    );
}
#[test]
fn checked_preference_never_adds_guidance_to_reviewer_child_or_unsupported_provider() {
    use sdable_core::session::{AgentTrigger, SessionId, SessionSpace, SessionStore};
    let mut config = configuration();
    let mut store = SessionStore::default();
    let mut session = store
        .open_global_session(
            &sdable_core::ProjectId::from("p".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    session.trigger = Some(AgentTrigger::ProjectAssistant);
    config.intents.insert(
        AgentIntent::Discuss,
        IntentSettings {
            selection: None,
            prompt: Some("exact".into()),
            prefer_subagents: true,
            reuse_worker: None,
            observation: None,
        },
    );
    session.parent_session_id = Some(SessionId::from("parent".to_string()));
    assert_eq!(
        config.turn_snapshot(&session).unwrap().prompt,
        crate::agent_runtime::capabilities::for_session(&session).stamp_prompt("exact")
    );
    session.parent_session_id = None;
    session.adapter = "unsupported".into();
    assert_eq!(
        config.turn_snapshot(&session).unwrap().prompt,
        crate::agent_runtime::capabilities::for_session(&session).stamp_prompt("exact")
    );
    session.adapter = "codex".into();
    session.trigger = Some(AgentTrigger::EvidenceReview);
    let role = crate::agent_runtime::capabilities::for_session(&session);
    let original = config.turn_snapshot(&session).unwrap();
    assert_eq!(
        original.prompt,
        role.stamp_prompt(sdable_core::evidence::review::POLICY)
    );
    config
        .intents
        .entry(AgentIntent::Review)
        .or_default()
        .prompt = Some("Check recovery".into());
    let next = config.turn_snapshot(&session).unwrap();
    let instructions = sdable_core::session::strip_session_role_revision(&next.prompt);
    assert_eq!(
        instructions,
        format!(
            "{}\n\nHuman intent guidance:\nCheck recovery",
            sdable_core::evidence::review::POLICY
        )
    );
    assert!(sdable_core::session::review_prompt_is_bound(&next.prompt));
    config.intents.insert(
        AgentIntent::Review,
        IntentSettings {
            selection: None,
            prompt: None,
            prefer_subagents: true,
            reuse_worker: None,
            observation: None,
        },
    );
    assert!(config.validate().is_err());
}

#[test]
fn managed_execution_permission_belongs_to_each_executable_choice() {
    let mut config = configuration();
    config.default_selections[1] = executable("second", AgentPermissionMode::ApproveForMe);
    config.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: Some(executable("second", AgentPermissionMode::ApproveForMe)),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    let json = serde_json::to_value(&config).unwrap();
    assert!(json.get("managedExecutionPermission").is_none());
    assert_eq!(
        json["defaultSelections"][1]["managedExecutionPermission"],
        "approveForMe"
    );
    assert_eq!(
        json["intents"]["execute"]["selection"]["managedExecutionPermission"],
        "approveForMe"
    );

    let mut missing = json.clone();
    missing["defaultSelections"][0]
        .as_object_mut()
        .unwrap()
        .remove("managedExecutionPermission");
    let decoded: AgentIntentConfiguration = serde_json::from_value(missing).unwrap();
    assert!(
        decoded.default_selections[0]
            .managed_execution_permission
            .is_none()
    );
    assert!(decoded.validate().is_err());
    assert!(
        AgentIntentConfiguration::default()
            .validate_storage()
            .is_ok()
    );
}

#[test]
fn non_execution_choices_reject_execution_permissions_and_execute_requires_one() {
    let mut config = configuration();
    config.intents.insert(
        AgentIntent::Draft,
        IntentSettings {
            selection: Some(executable("second", AgentPermissionMode::RequestApproval)),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    assert!(config.validate().is_err());

    let mut execute_without = configuration();
    execute_without.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: Some(selection("second")),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    assert!(execute_without.validate().is_err());
    let mut draft_ok = configuration();
    draft_ok.intents.insert(
        AgentIntent::Draft,
        IntentSettings {
            selection: Some(selection("second")),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    assert!(draft_ok.validate().is_ok());
}

#[test]
fn worker_reuse_defaults_to_reuse_and_only_belongs_to_execute() {
    let mut config = configuration();
    assert!(config.execute_reuses_worker());
    config.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: Some(executable("second", AgentPermissionMode::RequestApproval)),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: Some(false),
            observation: None,
        },
    );
    assert!(!config.execute_reuses_worker());
    config
        .intents
        .get_mut(&AgentIntent::Execute)
        .unwrap()
        .reuse_worker = Some(true);
    assert!(config.execute_reuses_worker());
    config.validate().unwrap();

    let settings = IntentSettings {
        selection: None,
        prompt: None,
        prefer_subagents: false,
        reuse_worker: Some(true),
        observation: None,
    };
    config.intents.insert(AgentIntent::Draft, settings);
    assert!(config.validate().is_err());

    let serialized = serde_json::to_value(IntentSettings::default()).unwrap();
    assert!(serialized.get("reuseWorker").is_none());
    let explicit_false = serde_json::from_value::<IntentSettings>(serde_json::json!({
        "selection": null,
        "prompt": null,
        "preferSubagents": false,
        "reuseWorker": false,
    }))
    .unwrap();
    assert_eq!(explicit_false.reuse_worker, Some(false));
    assert_eq!(
        serde_json::to_value(&explicit_false).unwrap()["reuseWorker"],
        false
    );
    let reused = serde_json::from_value::<IntentSettings>(serde_json::json!({
        "selection": null,
        "prompt": null,
        "preferSubagents": false,
        "reuseWorker": true,
    }))
    .unwrap();
    assert_eq!(reused.reuse_worker, Some(true));

    let mut missing = configuration();
    missing.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: None,
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    assert!(missing.execute_reuses_worker());
}

#[test]
fn every_executable_choice_is_validated_against_its_own_agent() {
    let mut config = configuration();
    let modes = |agent: &str| {
        Some(if agent == "first" {
            vec![AgentPermissionMode::RequestApproval]
        } else {
            vec![
                AgentPermissionMode::RequestApproval,
                AgentPermissionMode::ApproveForMe,
            ]
        })
    };
    config.default_selections[1] = executable("second", AgentPermissionMode::ApproveForMe);
    assert!(config.validate_managed_execution_permissions(modes).is_ok());

    config.intents.insert(
        AgentIntent::Execute,
        IntentSettings {
            selection: Some(executable("first", AgentPermissionMode::ApproveForMe)),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        },
    );
    let error = config
        .validate_managed_execution_permissions(modes)
        .unwrap_err();
    let text = error.as_error().to_string();
    assert!(text.contains("ApproveForMe"));
    assert!(text.contains("first"));
    assert!(text.contains("RequestApproval"));

    let mut unsupported = configuration();
    unsupported.default_selections[0] = executable("missing", AgentPermissionMode::RequestApproval);
    assert!(
        unsupported
            .validate_managed_execution_permissions(|_| Some(Vec::new()))
            .is_err()
    );
}

#[test]
fn resolution_adopts_the_permission_of_the_choice_it_actually_selects() {
    let mut config = configuration();
    config.default_selections[0] = executable("first", AgentPermissionMode::FullAccess);
    config.default_selections[1] = executable("second", AgentPermissionMode::ApproveForMe);
    let metadata = catalog();
    let resolved = config.resolve(AgentIntent::Execute, &metadata, None, |selection, _| {
        if selection.agent == "first" {
            Err(sdable_core::error::ErrorInput::message(
                "first tier unavailable",
            ))
        } else {
            Ok(())
        }
    });
    assert_eq!(
        resolved
            .selection
            .and_then(|selection| selection.managed_execution_permission),
        Some(AgentPermissionMode::ApproveForMe)
    );
    assert_ne!(
        resolved
            .display_target
            .and_then(|value| value.managed_execution_permission),
        Some(AgentPermissionMode::FullAccess)
    );
}

fn cursor_catalog(models: Vec<AgentModelOption>) -> AgentMetadataCache {
    let mut catalog = AgentMetadataCache::default();
    let choice = selection("cursor");
    catalog.entries.insert(
        "cursor".into(),
        AgentMetadataEntry {
            adapter: "cursor".into(),
            runtime_fingerprint: choice.runtime_fingerprint,
            probe: AgentProbe {
                id: "cursor".into(),
                name: "Cursor".into(),
                runtime_contract: "acp".into(),
                state: AgentProbeState::Ready,
                executable_path: Some("/fixture/cursor".into()),
                version: None,
                account: None,
                account_signed_in: true,
                account_authentication_checked: true,
                account_authentication_detail: None,
                api_key_stored: false,
                authenticated: true,
                auth_method: None,
                chat_capable: true,
                custom_path: true,
                detail: None,
            },
            models,
            executable_path: "/fixture/cursor".into(),
            version: "fixture".into(),
            version_major: None,
            validated_at_ms: 0,
        },
    );
    catalog
}

fn cursor_model(reasoning: Vec<&str>, tiers: Vec<&str>) -> AgentModelOption {
    AgentModelOption {
        provider_id: None,
        id: "deepseek-v41-flash-1017".into(),
        name: "DeepSeek".into(),
        description: None,
        is_default: false,
        input_modalities: vec!["text".into()],
        image_input: Default::default(),
        default_reasoning_effort: reasoning.first().map(|value| value.to_string()),
        supported_reasoning_efforts: reasoning.into_iter().map(str::to_string).collect(),
        default_service_tier: tiers.first().map(|value| value.to_string()),
        supported_service_tiers: tiers.into_iter().map(str::to_string).collect(),
    }
}

#[test]
fn on_demand_selection_defers_missing_catalog_and_undeclared_dimensions_to_the_formal_session() {
    let mut choice = selection("cursor");
    choice.model = "deepseek-v41-flash-1017".into();
    choice.reasoning_effort = Some("high".into());

    let empty = cursor_catalog(Vec::new());
    assert!(
        validate_selection(&choice, &empty).is_ok(),
        "an unloaded on-demand catalog must defer to the formal session"
    );

    let listed = cursor_catalog(vec![cursor_model(Vec::new(), Vec::new())]);
    assert!(
        validate_selection(&choice, &listed).is_ok(),
        "undeclared on-demand dimensions must defer to the formal session"
    );

    let mut declared = cursor_catalog(vec![cursor_model(vec!["low", "high"], vec!["fast"])]);
    assert!(
        validate_selection(&choice, &declared).is_ok(),
        "a declared and supported tier remains valid"
    );
    let mut unsupported = choice.clone();
    unsupported.reasoning_effort = Some("max".into());
    assert!(
        validate_selection(&unsupported, &declared).is_err(),
        "a declared but unsupported tier is rejected"
    );
    let mut unsupported_tier = choice.clone();
    unsupported_tier.service_tier = Some("turbo".into());
    assert!(
        validate_selection(&unsupported_tier, &declared).is_err(),
        "a declared but unsupported service tier is rejected"
    );
    let mut missing = choice.clone();
    missing.reasoning_effort = None;
    assert!(
        validate_selection(&missing, &declared).is_ok(),
        "a missing tier is confirmed by the formal Cursor session"
    );

    let mut retired = choice.clone();
    retired.model = "retired-model".into();
    assert!(
        validate_selection(&retired, &declared).is_err(),
        "a loaded catalog still rejects a model it no longer lists"
    );
    declared.entries.get_mut("cursor").unwrap().models.clear();
    assert!(
        validate_selection(&retired, &declared).is_ok(),
        "an unloaded catalog defers any saved model to the formal session"
    );
}

#[test]
fn observe_inherits_candidates_and_can_override_the_model_without_changing_other_roles() {
    let mut config = configuration();
    let metadata = catalog();
    let resolve = |config: &AgentIntentConfiguration, intent| {
        config
            .resolve(intent, &metadata, None, |_, _| Ok(()))
            .selection
            .unwrap()
    };
    assert_eq!(resolve(&config, AgentIntent::Observe).agent, "first");
    let node = IntentSettings {
        observation: Some(ObservationPolicy {
            independent: true,
            assist: false,
        }),
        selection: Some(selection("second")),
        ..Default::default()
    };
    config.intents.insert(AgentIntent::Observe, node.clone());
    config.validate().unwrap();
    assert_eq!(resolve(&config, AgentIntent::Observe), selection("second"));
    assert_eq!(resolve(&config, AgentIntent::Discuss).agent, "first");
    let roundtrip: AgentIntentConfiguration =
        serde_json::from_value(serde_json::to_value(&config).unwrap()).unwrap();
    assert_eq!(roundtrip, config);
    config.intents.insert(AgentIntent::Draft, node);
    assert!(config.validate().is_err());
}

mod connection;
