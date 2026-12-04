#![cfg(test)]
use super::*;

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor credentials and network access"]
fn cursor_official_acp_completes_a_real_turn() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-acp-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();
    let catalog = SessionController::default()
        .discover_cursor_models_with_budget(
            None,
            &executable,
            &root,
            agents::ModelDiscoveryBudget::default(),
        )
        .expect("real Cursor parameterized catalog");
    let requested_model = std::env::var("SDABLE_CURSOR_MODEL").ok();
    let target = requested_model
        .as_deref()
        .and_then(|id| catalog.iter().find(|model| model.id == id))
        .or_else(|| {
            catalog
                .iter()
                .find(|model| !model.supported_reasoning_efforts.is_empty())
        })
        .or_else(|| catalog.first())
        .expect("real Cursor catalog");
    let effort = std::env::var("SDABLE_CURSOR_EFFORT")
        .ok()
        .or_else(|| target.default_reasoning_effort.clone())
        .or_else(|| target.supported_reasoning_efforts.first().cloned());
    let requested_speed = std::env::var("SDABLE_CURSOR_SPEED").ok();
    let service_tier = match requested_speed.as_deref() {
        Some("standard") | Some("") => None,
        Some("fast") => Some("fast"),
        _ => target.supported_service_tiers.first().map(String::as_str),
    };

    let config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
    );
    let host = AcpHost::start(config).expect("Cursor ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "cursor-live",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "Reply with exactly SDABLE_CURSOR_ACP_OK and nothing else.",
                provider_title: Some("Sdable ACP live test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some(&target.id),
                reasoning_effort: effort.as_deref(),
                service_tier,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("real Cursor ACP turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CURSOR_ACP_OK");
    drop(host);
    temporary_root.close().expect("Cursor live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor Agent and an authenticated account"]
fn cursor_parameterized_catalog_and_native_configuration_use_the_live_runtime() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let node = std::env::var_os("SDABLE_CURSOR_NODE_RUNTIME").map(PathBuf::from);
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-catalog-live-")
        .tempdir()
        .unwrap();
    let controller = SessionController::default();
    let started = Instant::now();
    let models = controller
        .discover_cursor_models_with_budget(
            node.as_deref(),
            &executable,
            temporary_root.path(),
            agents::ModelDiscoveryBudget::default(),
        )
        .expect("real Cursor parameterized catalog");
    let discovery_elapsed_ms = started.elapsed().as_millis() as u64;
    assert!(!models.is_empty());
    assert!(
        models.iter().all(|model| !model.id.contains('[')),
        "the parameterized picker must publish base model ids: {models:?}"
    );
    let target = models
        .iter()
        .find(|model| {
            !model.supported_reasoning_efforts.is_empty()
                && !model.supported_service_tiers.is_empty()
        })
        .or_else(|| {
            models
                .iter()
                .find(|model| !model.supported_reasoning_efforts.is_empty())
        })
        .or_else(|| models.first())
        .expect("live Cursor catalog is non-empty");
    let effort = target
        .default_reasoning_effort
        .clone()
        .or_else(|| target.supported_reasoning_efforts.first().cloned());
    let tier = target.supported_service_tiers.first().map(String::as_str);
    let config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        node.as_deref(),
        &executable,
        &temporary_root.path().join("unused-sdable-mcp-host.mjs"),
    );
    let server = AcpServer::start(
        &config,
        "default",
        agents::AgentPermissionMode::RequestApproval,
    )
    .expect("real Cursor ACP server");
    let opened = server
        .request(
            "session/new",
            json!({
                "cwd": temporary_root.path(),
                "additionalDirectories": [],
                "mcpServers": [],
            }),
        )
        .expect("real Cursor catalog session");
    let session_id = opened["sessionId"].as_str().expect("sessionId");
    server
        .configure_session(session_id, &target.id, effort.as_deref(), tier)
        .expect("apply the catalog model and its native parameters");
    if let Some(other) = models
        .iter()
        .find(|model| model.id != target.id && !model.supported_reasoning_efforts.is_empty())
    {
        let other_effort = other
            .default_reasoning_effort
            .clone()
            .or_else(|| other.supported_reasoning_efforts.first().cloned());
        let other_tier = other.supported_service_tiers.first().map(String::as_str);
        server
            .configure_session(session_id, &other.id, other_effort.as_deref(), other_tier)
            .expect("switch the same session to another catalog model");
    }
    server
        .configure_session(session_id, &target.id, effort.as_deref(), tier)
        .expect("reuse the confirmed configuration");
    eprintln!(
        "{}",
        json!({"observation":"liveCursorParameterizedCatalog",
        "discoveryElapsedMs":discovery_elapsed_ms,
        "discoveryBudgetMs":agents::ModelDiscoveryBudget::default().timeout().as_millis() as u64,
        "models":models.iter().map(|model| json!({"id":model.id,"reasoning":model.supported_reasoning_efforts,"fast":model.supported_service_tiers})).collect::<Vec<_>>(),
        "configured":{"model":target.id,"effort":effort,"tier":tier}})
    );
    drop(server);
    temporary_root.close().expect("Cursor catalog live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor Agent and an authenticated account"]
fn cursor_rejects_an_unavailable_selection_before_prompt_and_sends_after_reselect() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-reselect-live-")
        .tempdir()
        .unwrap();
    let config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
    );
    let host = AcpHost::start(config).expect("Cursor ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let error = host
        .run_turn(
            "cursor-reselect",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: temporary_root.path(),
                prompt: "This Turn must not be sent.",
                provider_title: Some("Sdable ACP reselect test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: Some("sdable-unavailable-model"),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect_err("unavailable selection must fail before Prompt");
    let failure = sdable_core::error::ErrorScope::named("agentSessionConfigFailed")
        .capture(error.into_error());
    assert!(
        failure
            .technical_detail
            .contains("sdable-unavailable-model"),
        "{failure:?}"
    );
    std::thread::sleep(Duration::from_secs(3));
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "cursor-reselect",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: temporary_root.path(),
                prompt: "Reply with exactly SDABLE_CURSOR_RESELECT_OK and nothing else.",
                provider_title: Some("Sdable ACP reselect test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: Some("default"),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("reselecting Auto must send the real Turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CURSOR_RESELECT_OK");
    drop(host);
    temporary_root.close().expect("Cursor reselect cleanup");
}
