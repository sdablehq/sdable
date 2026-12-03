#![cfg(test)]
use super::*;

#[test]
fn version_syntax_does_not_borrow_unrelated_digits() {
    for (version, major) in [
        ("2.2.5", Some(2)),
        ("opencode v1.3.0", Some(1)),
        ("3.0.0-beta.2", Some(3)),
        ("build 2026 version 2", None),
        ("unknown", None),
    ] {
        assert_eq!(agent_version_major("opencode", version), major);
    }
    assert_eq!(agent_version_major("claude", "2.1.0"), None);
}

#[test]
fn v2_preserves_identity_declared_inputs_and_executable_reasoning_variants() {
    let models = parse_v2_models(r#"{"location":{},"data":[{"providerID":"openai","id":"gpt-test","modelID":"underlying-model","name":"Test","capabilities":{"input":["text","image"]},"variants":[{"id":"high","settings":{"reasoningEffort":"high"}},{"id":"budget","settings":{"thinkingBudget":2048}},{"id":"cosmetic","settings":{"textVerbosity":"high"}},{"id":"disabled","disabled":true,"settings":{"reasoningEffort":"max"}}]}]}"#).unwrap();
    assert_eq!(models[0].id, "openai/gpt-test");
    assert_eq!(models[0].provider_id.as_deref(), Some("openai"));
    assert_eq!(models[0].input_modalities, ["text", "image"]);
    assert_eq!(models[0].supported_reasoning_efforts, ["high", "budget"]);
    for bad in ["not json", "{}", r#"{"data":[]}"#, r#"{"data":[{}]}"#] {
        assert!(parse_v2_models(bad).is_err());
    }
}

#[cfg(unix)]
#[test]
fn saved_version_routes_exact_command_and_cwd_without_version_probe_or_fallback() {
    use std::os::unix::fs::PermissionsExt;
    let temporary_root = tempfile::Builder::new().prefix("sdable-opencode-adapter-").tempdir().unwrap();
    let root = temporary_root.path().to_path_buf();

    let executable = root.join("opencode");
    std::fs::write(&executable, r#"#!/bin/sh
printf '%s\n' "$*" >> calls
case "$*" in
'models --verbose') printf 'openai/v1\n{}\n';;
'--standalone api GET /api/model')
if [ -f fail ]; then printf 'DESCRIPTION\n'; printf 'unknown argument: actual-failure\n' >&2; exit 7; fi
printf '{"data":[{"providerID":"openai","id":"v2","modelID":"underlying-model","capabilities":{"input":["text"]}}]}\n';;
*) exit 99;;
esac
"#).unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut entry = AgentMetadataEntry {
        adapter: "opencode".into(),
        runtime_fingerprint: AgentRuntimeFingerprint::default(),
        probe: AgentProbe {
            id: "opencode".into(),
            name: "OpenCode".into(),
            runtime_contract: "acp".into(),
            state: AgentProbeState::Detected,
            executable_path: Some(executable.clone()),
            version: Some("2.2.5".into()),
            account: None,
            account_signed_in: false,
            account_authentication_checked: false,
            account_authentication_detail: None,
            api_key_stored: false,
            authenticated: false,
            auth_method: None,
            chat_capable: true,
            custom_path: false,
            detail: None,
        },
        models: Vec::new(),
        executable_path: executable.clone(),
        version: "2.2.5".into(),
        version_major: Some(2),
        validated_at_ms: 0,
    };
    let run = |entry: &AgentMetadataEntry| {
        discover_models_with_metadata(
            "opencode",
            &executable,
            None,
            Some(entry),
            Some(&root),
            ModelDiscoveryBudget::default(),
        )
    };
    assert_eq!(run(&entry).unwrap()[0].id, "openai/v2");
    std::fs::write(root.join("fail"), "").unwrap();
    let error = sdable_core::error::ErrorScope::named("refresh_agent_models")
        .capture(run(&entry).unwrap_err());
    assert_eq!(
        error.code,
        sdable_core::error::ErrorScope::named("internalCommandFailed")
            .descriptor()
            .code
    );
    assert_eq!(error.context["exitCode"], 7);
    assert_eq!(error.context["stage"], "modelCatalog");
    assert_eq!(error.context["timeoutMs"], 30_000);
    let detail = error.technical_detail;
    assert!(detail.contains("DESCRIPTION"), "{detail}");
    assert!(detail.contains("actual-failure"), "{detail}");
    assert!(detail.contains('7'), "{detail}");
    assert_eq!(
        std::fs::read_to_string(root.join("calls"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    entry.version = "1.0.1".into();
    entry.version_major = Some(1);
    assert_eq!(run(&entry).unwrap()[0].id, "openai/v1");
    entry.version = "3.0.0".into();
    entry.version_major = Some(3);
    assert!(run(&entry).is_err());
    assert_eq!(
        std::fs::read_to_string(root.join("calls"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "--standalone api GET /api/model",
            "--standalone api GET /api/model",
            "models --verbose"
        ]
    );
    temporary_root.close().unwrap();
}

#[test]
#[ignore = "Reads the selected real OpenCode catalog; requires an explicit executable, observed version and cwd; sends no prompt"]
fn live_saved_opencode_runtime_catalog() {
    let executable =
        PathBuf::from(std::env::var("SDABLE_LIVE_EXECUTABLE").expect("explicit executable"));
    let version = std::env::var("SDABLE_LIVE_VERSION").expect("existing version observation");
    let cwd = PathBuf::from(std::env::var("SDABLE_LIVE_CWD").expect("explicit runtime cwd"));
    let node = std::env::var_os("SDABLE_LIVE_NODE").map(PathBuf::from);
    let mut cache = AgentMetadataCache::default();
    cache
        .record_initialized_runtime(
            "opencode",
            &AgentConfiguration::default(),
            AgentRuntimeIdentity {
                executable_path: executable.clone(),
                version_major: agent_version_major("opencode", &version),
                version,
            },
        )
        .unwrap();
    let models = discover_models_with_metadata(
        "opencode",
        &executable,
        node.as_deref(),
        cache.entries.get("opencode"),
        Some(&cwd),
        ModelDiscoveryBudget::default(),
    )
    .unwrap();
    assert!(!models.is_empty());
    println!(
        "OpenCode catalog: models={}, withReasoning={}, withImages={}",
        models.len(),
        models
            .iter()
            .filter(|model| !model.supported_reasoning_efforts.is_empty())
            .count(),
        models
            .iter()
            .filter(|model| model.input_modalities.iter().any(|input| input == "image"))
            .count()
    );
}
