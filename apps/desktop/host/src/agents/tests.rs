#![cfg(test)]
use super::*;
use crate::config_store::{fixture_envelope, fixture_value, replace_fixture_envelope};
use serde_json::json;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[test]
fn json_rpc_dispatches_direction_before_correlating_ids() {
    let peer_request = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "item/tool/call",
        "params": { "callId": "call-1" }
    });
    assert!(matches!(
        json_rpc_envelope(&peer_request),
        JsonRpcEnvelope::Request {
            method: "item/tool/call",
            ..
        }
    ));
    assert!(rpc_response(&peer_request, 3).is_none());
    assert!(rpc_response(&json!({"id":3,"method":false,"result":42}), 3).is_none());

    let notification = json!({
        "jsonrpc": "2.0",
        "method": "turn/completed",
        "params": { "turn": { "id": "turn-1" } }
    });
    assert!(matches!(
        json_rpc_envelope(&notification),
        JsonRpcEnvelope::Notification {
            method: "turn/completed",
            ..
        }
    ));

    let response = json!({ "jsonrpc": "2.0", "id": 3, "result": null });
    assert!(matches!(
        json_rpc_envelope(&response),
        JsonRpcEnvelope::Response { .. }
    ));
    assert_eq!(rpc_response(&response, 3).unwrap().unwrap(), &Value::Null);
}

#[test]
fn claude_auth_status_uses_structured_login_state_without_exposing_json_as_account() {
    let probe = parse_claude_authentication_probe(
        r#"{
  "loggedIn": true,
  "authMethod": "oauth_token",
  "apiProvider": "firstParty"
}"#,
        true,
    );
    assert!(probe.checked);
    assert!(probe.authenticated);
    assert_eq!(probe.account, None);
    assert_eq!(
        probe.detail.as_deref(),
        Some("Claude Code · oauth_token · firstParty")
    );
}

#[test]
fn claude_auth_status_preserves_a_confirmed_signed_out_state() {
    let probe = parse_claude_authentication_probe(
        r#"{"loggedIn":false,"authMethod":"none","apiProvider":"firstParty"}"#,
        false,
    );
    assert!(probe.checked);
    assert!(!probe.authenticated);
    assert_eq!(probe.account, None);
    assert_eq!(
        probe.detail.as_deref(),
        Some("Claude Code reports no signed-in account")
    );
}

#[test]
fn claude_auth_status_fails_closed_for_invalid_or_inconsistent_results() {
    let invalid = parse_claude_authentication_probe("{", true);
    assert!(!invalid.checked);
    assert!(!invalid.authenticated);
    assert_eq!(invalid.account, None);

    let inconsistent = parse_claude_authentication_probe(r#"{"loggedIn":true}"#, false);
    assert!(!inconsistent.checked);
    assert!(!inconsistent.authenticated);
    assert_eq!(inconsistent.account, None);
}

#[test]
fn cursor_auth_status_uses_the_official_json_contract() {
    let probe = parse_cursor_authentication_probe(
        r#"{"status":"authenticated","isAuthenticated":true,"hasAccessToken":true,"hasRefreshToken":true,"userInfo":{"email":"cursor@example.com","userId":7}}"#,
        true,
    );
    assert!(probe.checked);
    assert!(probe.authenticated);
    assert_eq!(probe.account.as_deref(), Some("cursor@example.com"));

    let malformed = parse_cursor_authentication_probe("Logged in", true);
    assert!(!malformed.checked);
    assert!(!malformed.authenticated);
}

#[test]
fn authentication_inventory_without_observation_does_not_infer_missing_credentials() {
    for adapter in ["codex", "cursor", "deepseek"] {
        let inventory = authentication_inventory(adapter, None).unwrap();
        assert!(!inventory.is_empty());
        assert!(
            inventory
                .iter()
                .all(|option| option.state == AgentAuthenticationPreparationState::Unchecked)
        );
    }
}

#[test]
fn authentication_inventory_reuses_cached_account_fact_without_a_new_probe() {
    let cached = AgentProbe {
        id: "cursor".to_string(),
        name: "Cursor".to_string(),
        runtime_contract: "cursor-sdk".to_string(),
        state: AgentProbeState::Ready,
        executable_path: Some(PathBuf::from("/agents/cursor-sdk.mjs")),
        version: Some("1.0.0".to_string()),
        account: Some("cursor@example.com".to_string()),
        account_signed_in: true,
        account_authentication_checked: true,
        account_authentication_detail: None,
        api_key_stored: false,
        authenticated: true,
        auth_method: Some("cli".to_string()),
        chat_capable: true,
        custom_path: false,
        detail: None,
    };

    let inventory = authentication_inventory("cursor", Some(&cached)).unwrap();
    assert_eq!(inventory.len(), 1);
    assert_eq!(inventory[0].authentication_id, "account");
    assert_eq!(
        inventory[0].state,
        AgentAuthenticationPreparationState::Ready
    );
    assert_eq!(inventory[0].account.as_deref(), Some("cursor@example.com"));
}

#[test]
fn completed_login_projects_only_the_native_authentication_option() {
    let status = account_authentication_status_from_probe(
        "codex",
        AuthenticationProbe {
            diagnostic: None,
            authenticated: true,
            account: Some("Logged in using ChatGPT".to_string()),
            detail: None,
            checked: true,
        },
    )
    .unwrap();

    assert_eq!(status.authentication_id, "account");
    assert_eq!(status.state, AgentAuthenticationPreparationState::Ready);
    assert_eq!(status.account.as_deref(), Some("Logged in using ChatGPT"));
}

#[test]
fn connection_defaults_have_no_intent_selection() {
    let configuration = AgentConfiguration::default();
    assert!(configuration.runtime_selections.is_empty());
    assert!(configuration.authentication_selections.is_empty());
    assert_eq!(
        configuration.runtime_selection("claude").as_deref(),
        Some("claude-cli")
    );
    assert_eq!(
        configuration.authentication_selection("claude").as_deref(),
        Some("account")
    );
    assert!(
        serde_json::to_value(&configuration)
            .unwrap()
            .get("routes")
            .is_none()
    );
    assert!(configuration.uses_api_key("deepseek"));
}

#[test]
fn sparse_saved_agent_selections_stay_sparse_through_connection() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("agents.json");
    let saved = r#"{"runtimeSelections":{"codex":"codex-app"},"authenticationSelections":{"codex":"account"}}"#;
    let initial: AgentConfiguration = serde_json::from_str(saved).unwrap();
    let owner = crate::config_store::ConfigurationStore::fixture(
        &path,
        AgentConfiguration::storage_identity(),
        initial,
        AgentConfiguration::validate_storage,
    )
    .unwrap();
    let saved = fixture_envelope(&path, &AgentConfiguration::storage_identity());
    let configuration: AgentConfiguration =
        fixture_value(&path, &AgentConfiguration::storage_identity());
    assert_eq!(
        configuration.runtime_selection("codex").as_deref(),
        Some("codex-app")
    );
    assert_eq!(
        configuration.runtime_selection("claude").as_deref(),
        Some("claude-cli")
    );
    assert_eq!(
        configuration.authentication_selection("claude").as_deref(),
        Some("account")
    );
    assert!(!configuration.runtime_selections.contains_key("claude"));
    assert!(
        !configuration
            .authentication_selections
            .contains_key("claude")
    );
    assert_eq!(
        fixture_envelope(&path, &AgentConfiguration::storage_identity()),
        saved
    );

    let mut metadata = AgentMetadataCache::default();
    metadata
        .record_initialized_runtime(
            "claude",
            &configuration,
            AgentRuntimeIdentity {
                executable_path: "/fixture/claude".into(),
                version: "2.0.0".into(),
                version_major: Some(2),
            },
        )
        .unwrap();
    assert_eq!(
        metadata.entries["claude"].runtime_fingerprint.runtime,
        "claude-code-acp"
    );
    owner.lock().unwrap().commit(configuration.clone()).unwrap();
    let envelope = fixture_envelope(&path, &AgentConfiguration::storage_identity());
    let persisted = &envelope["data"];
    assert!(persisted["runtimeSelections"].get("claude").is_none());
    assert!(
        persisted["authenticationSelections"]
            .get("claude")
            .is_none()
    );
}

#[test]
fn retired_preferred_agents_load_without_rewrite_and_leave_on_next_save() {
    for retired in [json!(["codex", "claude"]), json!([])] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("agents.json");
        let identity = AgentConfiguration::storage_identity();
        let initial: AgentConfiguration = serde_json::from_value(json!({
            "runtimeSelections":{"codex":"codex-app"},"authenticationSelections":{},"customAgents":[]
        }))
        .unwrap();
        let store = crate::config_store::ConfigurationStore::fixture(
            &path,
            identity.clone(),
            initial,
            AgentConfiguration::validate_storage,
        )
        .unwrap();
        let mut envelope = fixture_envelope(&path, &identity);
        envelope["data"]["preferredAgents"] = retired.clone();
        replace_fixture_envelope(&path, &identity, &envelope);
        drop(store);

        let store = crate::config_store::ConfigurationStore::open_with_retired(
            &path,
            identity.clone(),
            AgentConfiguration::validate_storage,
            AgentConfiguration::RETIRED_STORAGE_FIELDS,
        )
        .unwrap();
        let mut configuration = store.lock().unwrap();
        assert_eq!(
            configuration.runtime_selection("codex").as_deref(),
            Some("codex-app")
        );
        assert_eq!(
            fixture_envelope(&path, &identity)["data"]["preferredAgents"],
            retired
        );

        let candidate = (*configuration).clone();
        configuration.commit(candidate).unwrap();
        drop(configuration);
        assert!(
            fixture_envelope(&path, &identity)["data"]
                .get("preferredAgents")
                .is_none()
        );
    }
}

#[test]
fn retiring_preferred_agents_still_rejects_other_unknown_fields() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("agents.json");
    let identity = AgentConfiguration::storage_identity();
    let store = crate::config_store::ConfigurationStore::fixture(
        &path,
        identity.clone(),
        AgentConfiguration::default(),
        AgentConfiguration::validate_storage,
    )
    .unwrap();
    let mut envelope = fixture_envelope(&path, &identity);
    envelope["data"]["preferredAgents"] = json!(["codex"]);
    envelope["data"]["unknownSetting"] = json!(true);
    replace_fixture_envelope(&path, &identity, &envelope);
    drop(store);
    assert!(
        crate::config_store::ConfigurationStore::open_with_retired(
            &path,
            identity,
            AgentConfiguration::validate_storage,
            AgentConfiguration::RETIRED_STORAGE_FIELDS,
        )
        .is_err()
    );
}

#[test]
fn preferred_agent_settings_tool_is_not_discoverable() {
    assert!(
        !SdableTool::ALL
            .iter()
            .any(|tool| tool.as_str() == "sdable_update_preferred_agents")
    );
}

#[test]
fn custom_agent_does_not_materialize_its_derived_connection_choices() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("agents.json");
    let initial: AgentConfiguration = serde_json::from_value(json!({
        "runtimeSelections":{},"authenticationSelections":{},
        "customAgents":[{"id":"my-agent","name":"My Agent","program":"/fixture/my-agent"}]
    }))
    .unwrap();
    let owner = crate::config_store::ConfigurationStore::fixture(
        &path,
        AgentConfiguration::storage_identity(),
        initial,
        AgentConfiguration::validate_storage,
    )
    .unwrap();

    let configuration: AgentConfiguration =
        fixture_value(&path, &AgentConfiguration::storage_identity());
    assert!(configuration.runtime_selections.is_empty());
    assert!(configuration.authentication_selections.is_empty());
    assert_eq!(
        configuration.runtime_selection("my-agent").as_deref(),
        Some("custom-acp")
    );
    assert_eq!(
        configuration
            .authentication_selection("my-agent")
            .as_deref(),
        Some("provider")
    );
    owner.lock().unwrap().commit(configuration.clone()).unwrap();
    let envelope = fixture_envelope(&path, &AgentConfiguration::storage_identity());
    let persisted = &envelope["data"];
    assert_eq!(persisted["runtimeSelections"], json!({}));
    assert_eq!(persisted["authenticationSelections"], json!({}));
}

#[test]
fn startup_reports_invalid_configuration_without_overwriting_the_file() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("agents.json");
    let invalid = "{invalid configuration";
    fs::write(&path, invalid).unwrap();
    let mut diagnostics = Vec::new();

    let configuration = crate::startup::load_or_default(&mut diagnostics, "agents", || {
        AgentConfiguration::load(&path)
    });

    let owner = crate::config_store::ConfigurationStore::unavailable(
        configuration,
        "invalid configuration requires maintenance".into(),
    );
    assert!(
        owner
            .lock()
            .unwrap()
            .commit(AgentConfiguration::default())
            .is_err()
    );
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].component, "agents");
    assert_eq!(fs::read_to_string(path).unwrap(), invalid);
}

#[test]
fn runtime_fingerprint_serializes_only_agent_and_runtime() {
    let fingerprint = AgentRuntimeFingerprint {
        agent: "cursor".to_string(),
        runtime: "cursor-sdk".to_string(),
    };
    assert_eq!(
        serde_json::to_value(fingerprint).expect("fingerprint JSON"),
        serde_json::json!({
            "agent": "cursor",
            "runtime": "cursor-sdk",
        })
    );
}

#[test]
fn json_rpc_probe_waits_for_initialize_before_followup_requests() {
    let script = r#"
IFS= read -r initialize
printf '%s\n' '{"id":1,"result":{}}'
IFS= read -r initialized
IFS= read -r request
printf '%s\n' '{"id":2,"result":{"data":[]}}'
"#;
    let output = run_initialized_json_rpc_probe_blocking(
        Path::new("/bin/sh"),
        &["-c", script],
        "{\"id\":1,\"method\":\"initialize\"}\n",
        "{\"method\":\"initialized\"}\n{\"id\":2,\"method\":\"model/list\"}\n",
        2,
        None,
        ModelDiscoveryBudget::default(),
    )
    .expect("staged JSON-RPC probe");
    assert!(output.contains("\"id\":2"));
}

#[test]
fn pi_provider_probe_uses_structured_available_model_metadata() {
    let providers = parse_pi_available_providers(
            r#"{"type":"response","command":"get_available_models","success":true,"data":{"models":[{"provider":"anthropic","id":"claude"},{"provider":"openai-codex","id":"gpt"},{"provider":"anthropic","id":"claude-2"}]}}"#,
        )
        .expect("Pi provider metadata");
    assert_eq!(
        providers.into_iter().collect::<Vec<_>>(),
        vec!["anthropic".to_string(), "openai-codex".to_string()]
    );
}

#[cfg(unix)]
#[test]
fn pi_authentication_probe_asks_the_official_rpc_instead_of_reading_credentials() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-pi-probe-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let executable = root.join("fake-pi");
    fs::write(
            &executable,
            r#"#!/bin/sh
IFS= read -r request
printf '%s\n' '{"type":"response","id":"sdable-auth-probe","command":"get_available_models","success":true,"data":{"models":[{"provider":"openai-codex","id":"gpt"}]}}'
"#,
        )
        .expect("fake Pi executable");
    let mut permissions = fs::metadata(&executable).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&executable, permissions).expect("executable permissions");

    let probe = pi_authentication_probe_blocking(&executable, Some(&executable));
    assert!(probe.checked);
    assert!(probe.authenticated);
    assert_eq!(probe.account.as_deref(), Some("openai-codex"));
    temporary_root.close().expect("temporary Pi probe cleanup");
}

#[test]
fn native_acp_adapters_have_chat_implementations() {
    for adapter in ["cursor", "opencode"] {
        assert!(chat_adapter(adapter).is_some());
    }
    assert!(chat_adapter("pi").is_none());
}

#[test]
fn claude_is_a_chat_adapter() {
    assert!(chat_adapter("claude").is_some());
}

#[test]
fn claude_catalog_does_not_issue_a_legacy_model_prompt() {
    let models = list_claude_models();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "default");
    assert!(models[0].is_default);
}

#[test]
fn opencode_catalog_uses_real_provider_model_ids_without_a_placeholder() {
    let models = parse_opencode_models(
        r#"opencode/big-pickle
{
  "name": "Big Pickle",
  "capabilities": { "attachment": false },
  "variants": {}
}
openai/gpt-5.6-sol
{
  "name": "GPT-5.6 Sol",
  "capabilities": { "attachment": true },
  "variants": {
    "high": { "reasoningEffort": "high" },
    "disabled-max": { "reasoningEffort": "max", "disabled": true },
    "fast": { "textVerbosity": "low" }
  }
}
"#,
    )
    .expect("OpenCode models");
    assert_eq!(
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>(),
        vec!["opencode/big-pickle", "openai/gpt-5.6-sol"]
    );
    assert!(models.iter().all(|model| model.id != "provider-default"));
    assert_eq!(models[1].supported_reasoning_efforts, ["high"]);
    assert!(models[1].supported_service_tiers.is_empty());
    assert_eq!(models[1].input_modalities, ["text", "image"]);
}

#[test]
fn opencode_catalog_preserves_models_that_omit_optional_verbose_metadata() {
    let models = parse_opencode_models(
        r#"openai/gpt-5.4
{
  "name": "GPT-5.4",
  "variants": { "high": { "reasoningEffort": "high" } }
}
openai/gpt-5.4-fast
"#,
    )
    .expect("OpenCode models with an opaque flattened option");
    assert_eq!(models.len(), 2);
    assert_eq!(models[1].id, "openai/gpt-5.4-fast");
    assert_eq!(models[1].name, "openai/gpt-5.4-fast");
    assert!(models[1].supported_reasoning_efforts.is_empty());
    assert!(models[1].supported_service_tiers.is_empty());
}

#[test]
fn opencode_invalid_metadata_preserves_json_cause() {
    let failure = parse_opencode_models("openai/model\n{invalid}").unwrap_err();
    assert!(failure.find_source::<serde_json::Error>().is_some());
    let scoped = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(failure);
    assert!(
        scoped
            .technical_detail
            .contains("invalid metadata for openai/model")
    );
    assert!(
        scoped.diagnostic_data()["sources"]
            .as_array()
            .unwrap()
            .len()
            >= 2
    );
    assert!(parse_opencode_models("openai/model\n{}").is_ok());
}

#[test]
fn opencode_auth_list_reports_credentials_without_exposing_its_file_path() {
    let output = "┌  Credentials /Users/example/.local/share/opencode/auth.json\n│\n●  Anthropic oauth\n│\n└  1 credential\n";
    assert_eq!(parse_opencode_credential_count(output), Some(1));
}

#[test]
fn opencode_auth_list_reports_an_empty_credential_store() {
    let output =
        "┌  Credentials /Users/example/.local/share/opencode/auth.json\n│\n└  0 credentials\n";
    assert_eq!(parse_opencode_credential_count(output), Some(0));
}

#[test]
fn deepseek_uses_the_new_dsh_identity_without_claiming_an_acp_route() {
    assert!(chat_adapter("deepseek").is_none());
    assert_eq!(api_key_env_name("deepseek").unwrap(), "DEEPSEEK_API_KEY");
}

#[test]
fn deepseek_runtime_reports_its_version_through_the_declared_command() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-deepseek-package-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let executable = root.join("dsh");
    fs::write(&executable, "#!/bin/sh\nprintf '0.1.1-rc.2\\n'\n").expect("temporary bin");
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(&executable).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&executable, permissions).expect("executable permissions");
    }

    assert_eq!(
        version_output_for_blocking(
            AGENTS
                .iter()
                .find(|definition| definition.id == "deepseek")
                .unwrap(),
            &executable,
            &executable,
        )
        .unwrap(),
        "0.1.1-rc.2"
    );
    temporary_root.close().expect("temporary package cleanup");
}

#[cfg(unix)]
#[test]
fn agent_probe_uses_the_selected_node_for_env_shebangs() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-agent-node-basis-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let node = root.join("node");
    fs::write(
        &node,
        "#!/bin/sh\nscript=\"$1\"\nshift\nexec /bin/sh \"$script\" \"$@\"\n",
    )
    .expect("fake node");
    let executable = root.join("agent");
    fs::write(&executable, "#!/usr/bin/env node\necho selected-agent\n").expect("fake agent");
    for path in [&node, &executable] {
        let mut permissions = fs::metadata(path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("permissions");
    }

    let output = run_probe_blocking(&executable, &["--version"], Some(&node)).expect("agent probe");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "selected-agent"
    );
    temporary_root.close().expect("temporary cleanup");
}

#[test]
fn cursor_model_discovery_is_on_demand_while_other_agents_keep_startup_discovery() {
    assert!(uses_on_demand_model_discovery("cursor"));
    assert!(!uses_on_demand_model_discovery("claude"));
    assert!(!uses_on_demand_model_discovery("opencode"));
    assert!(!uses_on_demand_model_discovery("custom-agent"));
}
