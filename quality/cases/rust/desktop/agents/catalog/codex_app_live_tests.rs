#![cfg(test)]
use super::*;
use crate::agents::resolve_from_login_shell_blocking;

#[test]
#[ignore = "requires installed Codex App, Node and official Codex ACP connector"]
fn installed_codex_app_connects_through_shared_runtime_resolution() {
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR must point to the installed official connector"),
    );
    let node = resolve_from_login_shell_blocking("node")
        .unwrap()
        .expect("installed Node");
    let mut configuration = AgentConfiguration::default();
    set_runtime_selection(&mut configuration, "codex", CODEX_APP_RUNTIME).unwrap();
    let before = serde_json::to_value(&configuration).unwrap();
    let cli_error = sdable_core::error::ErrorInput::from("no CLI");
    let observed =
        runtime_option_executable_from("codex", CODEX_APP_RUNTIME, Path::new("."), Err(&cli_error))
            .unwrap()
            .unwrap();
    let definition = integration_definition("codex").unwrap();
    let option = definition
        .runtime_options
        .iter()
        .find(|option| option.id == CODEX_APP_RUNTIME)
        .unwrap();
    let probe = runtime_option_probe("codex", option, None, Ok(Some(observed)), Some(&node));
    assert!(probe.available, "{:?}", probe.detail);
    let version = probe.version.clone().unwrap_or_default();
    let identity = AgentRuntimeIdentity {
        executable_path: probe.executable_path.clone().unwrap(),
        version_major: version_major(&version),
        version,
    };

    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let sessions = crate::agent_runtime::SessionController::new();
    sessions
        .prepare(
            "codex",
            &identity.executable_path,
            None,
            Some(&node),
            Some(&connector),
            Some(&bridge),
            None,
        )
        .unwrap();
    let connected = sessions.is_connected("codex");
    sessions.invalidate("codex");
    assert!(
        connected,
        "real ACP initialization did not establish a connection"
    );
    assert!(!sessions.is_connected("codex"));
    assert_eq!(serde_json::to_value(&configuration).unwrap(), before);
    eprintln!(
        "Codex App declared entrypoint connected through ACP: {} ({})",
        identity.executable_path.display(),
        identity.version
    );
}
