#![cfg(test)]
use super::*;

#[test]
fn codex_catalog_exposes_only_the_executable_fast_capability() {
    let model = serde_json::json!({
        "model": "gpt-example",
        "isDefault": true,
        "defaultReasoningEffort": "medium",
        "supportedReasoningEfforts": [{ "reasoningEffort": "low" }, { "reasoningEffort": "medium" }],
        "serviceTiers": [{ "id": "fast" }, { "id": "flex" }],
        "additionalSpeedTiers": ["fast"]
    });
    let option = codex_model_option(&model).expect("visible Codex model");
    assert_eq!(option.supported_reasoning_efforts, ["low", "medium"]);
    assert_eq!(option.supported_service_tiers, ["fast"]);
}

#[cfg(unix)]
fn script(contents: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("provider");
    std::fs::write(&path, format!("#!/bin/sh\n{contents}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (directory, path)
}

#[test]
#[cfg(unix)]
fn model_discovery_accepts_after_six_seconds_while_version_probe_remains_short() {
    let (_directory, path) = script(
        r#"
sleep 6.2
if [ "$1" = --version ]; then echo fixture; exit 0; fi
read initialize
printf '%s\n' '{"id":1,"result":{}}'
read initialized
read request
printf '%s\n' '{"id":2,"result":{"data":[{"model":"model-a"}]}}'
"#,
    );
    let started = Instant::now();
    let models = discover_models_blocking("codex", &path, Path::new("/bin/sh")).unwrap();
    assert!(!models.is_empty());
    assert!(started.elapsed() > Duration::from_secs(6));
    let short = super::super::super::runtime_identity_for_executable_blocking(
        "codex",
        &path,
        Path::new("/bin/sh"),
    )
    .unwrap_err();
    let short = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(short);
    assert_eq!(
        short.code,
        sdable_core::error::ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert_eq!(short.context["timeoutMs"], 6000);
}

#[test]
#[cfg(unix)]
fn model_discovery_protocol_steps_share_one_absolute_deadline() {
    let (_directory, path) = script(
        r#"
read initialize
sleep 1.5
printf '%s\n' '{"id":1,"result":{}}'
read initialized
read request
sleep 1.5
printf '%s\n' '{"id":2,"result":{"data":[{"model":"model-a"}]}}'
"#,
    );
    let budget = ModelDiscoveryBudget::new(Duration::from_millis(2500));
    let error = discover_models_with_budget("codex", &path, Some(Path::new("/bin/sh")), budget)
        .unwrap_err();
    let error = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(error);
    assert_eq!(
        error.code,
        sdable_core::error::ErrorScope::named("processExecutionTimedOut")
            .descriptor()
            .code
    );
    assert_eq!(error.context["stage"], "model/list");
    assert_eq!(error.context["timeoutMs"], 2500);
    assert!(error.context["elapsedMs"].as_u64().unwrap() >= 2500);
}

#[test]
#[ignore = "Reads the installed Agent account model catalog; requires explicit executable and Node paths; sends no prompt"]
fn live_provider_model_catalog_observes_current_budget() {
    let adapter = std::env::var("SDABLE_LIVE_AGENT").expect("explicit Agent adapter");
    let executable = std::env::var("SDABLE_LIVE_EXECUTABLE").expect("explicit Agent executable");
    let node = std::env::var("SDABLE_LIVE_NODE").expect("explicit Node executable");
    let started = Instant::now();
    let models = discover_models_blocking(&adapter, Path::new(&executable), Path::new(&node))
        .expect("live read-only model catalog");
    assert!(!models.is_empty());
    println!(
        "live model discovery: adapter={adapter}, elapsedMs={}, modelCount={}",
        started.elapsed().as_millis(),
        models.len()
    );
}

#[test]
#[cfg(unix)]
fn codex_model_discovery_keeps_rpc_failures_and_recovers_on_retry() {
    for failed_id in [1, 2] {
        let error = serde_json::json!({
            "code": -32000,
            "message": "fixture catalog failure",
            "data": { "token": "private-fixture-token", "retryable": true }
        });
        let initialize = if failed_id == 1 {
            serde_json::json!({"id": 1, "error": error})
        } else {
            serde_json::json!({"id": 1, "result": {}})
        };
        let response = serde_json::json!({"id": 2, "error": error});
        let (_directory, path) = script(&format!(
            "read initialize\nprintf '%s\\n' '{initialize}'\nread initialized\nread request\nprintf '%s\\n' '{response}'"
        ));
        let failure = discover_models_blocking("codex", &path, Path::new("/bin/sh")).unwrap_err();
        assert!(crate::agents::authentication_requirement(&failure).is_none());
        let rpc = failure.find_source::<RpcResponseError>().unwrap();
        assert_eq!(rpc.error["code"], -32000);
        assert_eq!(rpc.error["data"]["retryable"], true);
        assert_eq!(rpc.error["data"]["token"], "[redacted by Sdable]");
        assert!(
            !failure
                .as_error()
                .to_string()
                .contains("private-fixture-token")
        );
        let scoped = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(failure);
        assert!(
            scoped.diagnostic_data()["sources"]
                .as_array()
                .unwrap()
                .len()
                >= 2
        );
    }
    let (_directory, path) = script(
        "read initialize\nprintf '%s\\n' '{\"id\":1,\"result\":{}}'\nread initialized\nread request\nprintf '%s\\n' '{\"id\":2,\"result\":{\"data\":[{\"model\":\"recovered\"}]}}'",
    );
    let models = discover_models_blocking("codex", &path, Path::new("/bin/sh")).unwrap();
    assert_eq!(models[0].id, "recovered");
}

#[test]
fn opencode_v1_adapter_projects_provider_without_rewriting_model_identity() {
    let models = crate::agents::parse_opencode_models("team/router/model\n{}\n").unwrap();
    assert_eq!(models[0].id, "team/router/model");
    assert_eq!(models[0].provider_id.as_deref(), Some("team"));
}
