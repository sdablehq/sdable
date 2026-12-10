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
    assert!(
        models.iter().all(|model| {
            model.supported_reasoning_efforts.is_empty() && model.supported_service_tiers.is_empty()
        }),
        "the on-demand model list must not read tiers: {models:?}"
    );
    let requested_model = std::env::var("SDABLE_CURSOR_MODEL").ok();
    let target = requested_model
        .as_deref()
        .and_then(|id| models.iter().find(|model| model.id == id))
        .or_else(|| models.first())
        .expect("live Cursor catalog is non-empty");
    let target = controller
        .read_cursor_model_parameters_with_budget(
            node.as_deref(),
            &executable,
            temporary_root.path(),
            &target.id,
            target.name.clone(),
            target.description.clone(),
            target.is_default,
            agents::ModelDiscoveryBudget::default(),
        )
        .expect("real Cursor selected model parameters");
    let (target, _) = target;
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
    if let Some(other) = models.iter().find(|model| model.id != target.id) {
        server
            .configure_session(session_id, &other.id, None, None)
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
        "selected":{"id":target.id,"reasoning":target.supported_reasoning_efforts,"default":target.default_reasoning_effort,"fast":target.supported_service_tiers},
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

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor Agent and an authenticated account"]
fn cursor_prepared_draft_session_is_reused_for_the_first_real_turn() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-draft-live-")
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
    let project = sdable_core::ProjectId::from("cursor-draft-live".to_string());
    let session = "turn:cursor-draft-live:open";
    host.prepare_draft_model(
        &project,
        "cursor-draft-live",
        session,
        agents::AgentPermissionMode::RequestApproval,
        temporary_root.path(),
        &[],
        "default",
        "Auto".into(),
        None,
        true,
    )
    .expect("prepare the real Cursor draft session");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            session,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: temporary_root.path(),
                prompt: "Reply with exactly SDABLE_CURSOR_DRAFT_OK and nothing else.",
                provider_title: Some("Sdable Cursor draft handover"),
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
        .expect("real Cursor first Turn reuses the prepared draft session");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CURSOR_DRAFT_OK");
    drop(host);
    temporary_root.close().expect("Cursor draft live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor Agent and an authenticated account"]
fn cursor_intent_model_parameters_are_read_and_released_with_the_connection() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-intent-live-")
        .tempdir()
        .unwrap();
    let controller = SessionController::default();
    let model =
        std::env::var("SDABLE_CURSOR_MODEL").unwrap_or_else(|_| "deepseek-v41-flash-1017".into());
    let parameters = controller
        .read_cursor_model_parameters_with_budget(
            Some(Path::new("node")),
            &executable,
            temporary_root.path(),
            &model,
            model.clone(),
            None,
            false,
            agents::ModelDiscoveryBudget::default(),
        )
        .expect("real Cursor intent model parameters");
    let (parameters, read_only) = parameters;
    assert!(!read_only, "the temporary parameter session is writable");
    assert!(
        !parameters.supported_reasoning_efforts.is_empty()
            || !parameters.supported_service_tiers.is_empty(),
        "the selected model must declare its native parameters: {parameters:?}"
    );
    assert_eq!(
        controller.runtime.owners.unsettled_count().unwrap(),
        0,
        "the temporary parameter connection must be released after reading"
    );
    eprintln!(
        "{}",
        json!({"observation":"liveCursorIntentParameters","model":parameters.id,
        "reasoning":parameters.supported_reasoning_efforts,"default":parameters.default_reasoning_effort,
        "fast":parameters.supported_service_tiers})
    );
    temporary_root.close().expect("Cursor intent live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor Agent and an authenticated account"]
fn cursor_saved_selection_runs_through_the_formal_session_without_a_process_catalog() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let model = std::env::var("SDABLE_CURSOR_MODEL").unwrap_or_else(|_| "default".into());
    let reasoning = std::env::var("SDABLE_CURSOR_EFFORT")
        .ok()
        .filter(|value| !value.is_empty());
    let fingerprint = agents::AgentRuntimeFingerprint {
        agent: "cursor".into(),
        runtime: "cursor-agent-acp".into(),
    };
    let selection = agents::intents::IntentSelection {
        agent: "cursor".into(),
        model: model.clone(),
        reasoning_effort: reasoning.clone(),
        service_tier: None,
        managed_execution_permission: None,
        runtime_fingerprint: fingerprint.clone(),
    };
    let mut catalog = agents::AgentMetadataCache::default();
    catalog.entries.insert(
        "cursor".into(),
        agents::AgentMetadataEntry {
            adapter: "cursor".into(),
            runtime_fingerprint: fingerprint,
            probe: agents::AgentProbe {
                id: "cursor".into(),
                name: "Cursor".into(),
                runtime_contract: "cursor-agent-acp".into(),
                state: agents::AgentProbeState::Ready,
                executable_path: Some(executable.clone()),
                version: None,
                account: None,
                account_signed_in: true,
                account_authentication_checked: true,
                account_authentication_detail: None,
                api_key_stored: false,
                authenticated: true,
                auth_method: None,
                chat_capable: true,
                custom_path: false,
                detail: None,
            },
            models: Vec::new(),
            executable_path: executable.clone(),
            version: String::new(),
            version_major: None,
            validated_at_ms: 0,
        },
    );
    let validated = agents::intents::validate_selection(&selection, &catalog)
        .expect("an empty on-demand catalog must defer the saved selection to the formal session");
    assert_eq!(validated.model, model);
    assert_eq!(validated.reasoning_effort, reasoning);

    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-saved-intent-live-")
        .tempdir()
        .unwrap();
    let config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &executable,
        &temporary_root.path().join("unused-sable-mcp-host.mjs"),
    );
    let host = AcpHost::start(config).expect("Cursor ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "cursor-saved-intent",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: temporary_root.path(),
                prompt: "Reply with exactly SDABLE_CURSOR_SAVED_INTENT_OK and nothing else.",
                provider_title: Some("Sdable Cursor saved intent"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: Some(validated.model.as_str()),
                reasoning_effort: validated.reasoning_effort.as_deref(),
                service_tier: validated.service_tier.as_deref(),
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("the formal Cursor session confirms the saved selection before Prompt");
    assert_eq!(
        output.assistant_message.trim(),
        "SDABLE_CURSOR_SAVED_INTENT_OK"
    );
    drop(host);
    temporary_root.close().expect("Cursor saved intent cleanup");
}
