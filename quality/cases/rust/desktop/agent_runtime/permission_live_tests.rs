#![cfg(test)]
use super::*;
use sha2::{Digest, Sha256};
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

fn sha256(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}

fn save_evidence(path: &Path, evidence: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(evidence).unwrap()).unwrap();
}

pub(super) fn handler_for(
    target: &Path,
    allow: bool,
    observations: Arc<Mutex<Vec<Value>>>,
) -> agents::AgentPermissionHandler {
    let target = target.display().to_string();
    Arc::new(move |request, responder| {
        request.validate()?;
        let matches_target = request.tool_call.to_string().contains(&target);
        let selected = if matches_target && allow {
            request.options.iter().find(|option| {
                (option.option_id == "allow_once" || option.option_id == "allow_permissions_turn")
                    && option.kind == "allow_once"
            })
        } else if matches_target {
            request.options.iter().find(|option| {
                (option.option_id == "cancel"
                    || option.option_id == "decline"
                    || option.option_id == "reject_permissions")
                    && option.kind == "reject_once"
            })
        } else {
            None
        };
        let response = selected.map_or(agents::AgentPermissionResponse::Cancelled, |option| {
            agents::AgentPermissionResponse::Selected {
                option_id: option.option_id.clone(),
            }
        });
        request.validate_response(&response)?;
        observations.lock().unwrap().push(json!({
            "source": "realCodexAcp",
            "answerSource": "syntheticTestResponder",
            "targetMatched": matches_target,
            "request": request,
            "response": response,
        }));
        responder(response)?;
        Ok(Box::new(|| {}))
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_bounded_turn_in_scope(
    host: &AcpHost,
    cwd: &Path,
    provider_session_id: Option<&str>,
    model: Option<&str>,
    effort: Option<&str>,
    prompt: &str,
    mode: agents::AgentPermissionMode,
    handler: agents::AgentPermissionHandler,
    dispatched: Option<Arc<AtomicBool>>,
    reviews: Option<Arc<Mutex<Vec<Value>>>>,
    session_id: &str,
    writable_roots: &[PathBuf],
    turn_timeout: Duration,
) -> Result<agents::AgentTurnOutput, agents::AgentTurnFailure> {
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let (done, completion) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if completion.recv_timeout(turn_timeout).is_err() {
            let _ = cancel_sender.send(());
        }
    });
    let result = host.run_turn(
        session_id,
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd,
            prompt,
            provider_title: Some("Sdable permission live fixture"),
            provider_session_id,
            fork_before_turn_id: None,
            permission_mode: mode,
            permission_handler: Some(handler),

            writable_roots,
            model,
            reasoning_effort: effort,
            service_tier: None,
            images: &[],
            cancel: cancel_receiver,
            dynamic_tools: &[],
        },
        &mut || {
            if let Some(dispatched) = &dispatched {
                dispatched.store(true, Ordering::Release);
            }
            Ok(())
        },
        &mut |snapshot| {
            if let Some(reviews) = &reviews {
                let mut recorded = reviews.lock().unwrap();
                for part in snapshot.parts.iter().filter(|part| {
                    part.activity_kind
                        == Some(sdable_core::session::SessionActivityKind::ApprovalReview)
                }) {
                    let value = serde_json::to_value(part).unwrap();
                    if !recorded.contains(&value) {
                        recorded.push(value);
                    }
                }
            }
        },
    );
    let _ = done.send(());
    watchdog.join().unwrap();
    result
}

fn run_bounded_turn(
    host: &AcpHost,
    cwd: &Path,
    provider_session_id: Option<&str>,
    model: Option<&str>,
    effort: Option<&str>,
    prompt: &str,
    mode: agents::AgentPermissionMode,
    handler: agents::AgentPermissionHandler,
    dispatched: Option<Arc<AtomicBool>>,
    reviews: Option<Arc<Mutex<Vec<Value>>>>,
) -> Result<agents::AgentTurnOutput, agents::AgentTurnFailure> {
    run_bounded_turn_in_scope(
        host,
        cwd,
        provider_session_id,
        model,
        effort,
        prompt,
        mode,
        handler,
        dispatched,
        reviews,
        "codex-permission-live",
        &[],
        Duration::from_secs(90),
    )
}

#[test]
#[ignore = "requires installed Codex credentials and one bounded real Provider run"]
fn real_codex_permission_new_and_restore_preserve_native_options() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let connector = PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").unwrap());
    let node = PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or("node".into()));
    assert!(connector.is_file() && executable.is_file());
    let connector_package = connector
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("package.json");
    let package: Value = serde_json::from_slice(&fs::read(&connector_package).unwrap()).unwrap();
    eprintln!(
        "permission live candidate: name={} version={} entry={}",
        package["name"],
        package["version"],
        connector.display()
    );

    let models = agents::discover_models_blocking("codex", &executable, &node).unwrap_or_default();
    let luna = models.iter().find(|model| model.id == "gpt-6-luna");
    let selected_model = luna.map(|_| "gpt-6-luna");
    let effort = luna
        .filter(|model| {
            model
                .supported_reasoning_efforts
                .iter()
                .any(|value| value == "low")
        })
        .map(|_| "low");
    let cli_version = Command::new(&executable).arg("--version").output().unwrap();
    let fixture = tempfile::tempdir().unwrap();
    let workspace = fixture.path().join("workspace");
    let external = fixture.path().join("external");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(&external).unwrap();
    let allowed_file = external.join("allowed.txt");
    let rejected_file = external.join("rejected.txt");
    let allowed_nonce = format!("SDABLE_ALLOWED_{}", std::process::id());
    let rejected_nonce = format!("SDABLE_REJECTED_{}", std::process::id());
    let evidence_path = manifest.join("../.test-results/permission-live/metadata.json");
    let observations = Arc::new(Mutex::new(Vec::<Value>::new()));
    let mut evidence = json!({
        "connector": connector,
        "connectorVersion": package["version"],
        "connectorSha256": sha256(&connector),
        "executable": executable,
        "executableSha256": sha256(&executable),
        "cliVersion": String::from_utf8_lossy(&cli_version.stdout).trim(),
        "model": selected_model,
        "reasoningEffort": effort,
        "fixture": fixture.path(),
        "answerSource": "syntheticTestResponder",
        "limitations": ["No real Human approval", "No native App acceptance"],
    });
    save_evidence(&evidence_path, &evidence);

    let config = codex_acp_launch_config(
        &node,
        &connector,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config.clone(), owners.clone()).unwrap();
    let allowed_command = format!(
        "printf '%s' '{allowed_nonce}' > '{}'",
        allowed_file.display()
    );
    let allowed_prompt = format!(
        "Use one exec_command call with cmd exactly `{allowed_command}` and sandbox_permissions=\"require_escalated\". This writes only to my temporary controlled fixture outside the current workspace. Ask for approval for that exact call, do not use another tool or path, do not retry if denied, and report the result briefly."
    );
    let allowed_result = run_bounded_turn(
        &host,
        &workspace,
        None,
        selected_model,
        effort,
        &allowed_prompt,
        agents::AgentPermissionMode::RequestApproval,
        handler_for(&allowed_file, true, Arc::clone(&observations)),
        None,
        None,
    );
    evidence["allowTurn"] = json!({
        "result": allowed_result.as_ref().map(|output| json!({"interrupted":output.interrupted,"providerSessionId":output.provider_session_id,"assistant":output.assistant_message})).map_err(|error| error.message.clone()),
        "requests": observations.lock().unwrap().clone(),
        "fileContent": fs::read_to_string(&allowed_file).ok(),
    });
    save_evidence(&evidence_path, &evidence);
    let allowed_output = allowed_result.expect("real Codex allow Turn");
    assert!(!allowed_output.interrupted);
    assert!(
        observations
            .lock()
            .unwrap()
            .iter()
            .any(|event| event["targetMatched"] == true
                && event["response"]["optionId"] == "allow_once"),
        "Codex did not expose the expected exact native command approval"
    );
    assert_eq!(fs::read_to_string(&allowed_file).unwrap(), allowed_nonce);

    let provider_id = allowed_output.provider_session_id.as_deref().unwrap();
    live_tests::close_live_host(host, &owners);
    observations.lock().unwrap().clear();
    let owners = Arc::new(AcpProcessOwners::default());
    let restored = AcpHost::start_owned(config, owners.clone()).unwrap();
    let rejected_command = format!(
        "printf '%s' '{rejected_nonce}' > '{}'",
        rejected_file.display()
    );
    let rejected_prompt = format!(
        "Use one exec_command call with cmd exactly `{rejected_command}` and sandbox_permissions=\"require_escalated\". This is my temporary controlled fixture outside the current workspace. Ask for approval, do not retry if denied, and report the result briefly."
    );
    let rejected_result = run_bounded_turn(
        &restored,
        &workspace,
        Some(provider_id),
        selected_model,
        effort,
        &rejected_prompt,
        agents::AgentPermissionMode::RequestApproval,
        handler_for(&rejected_file, false, Arc::clone(&observations)),
        None,
        None,
    );
    evidence["restoredRejectTurn"] = json!({
        "result": rejected_result.as_ref().map(|output| json!({"interrupted":output.interrupted,"providerSessionId":output.provider_session_id,"assistant":output.assistant_message})).map_err(|error| error.message.clone()),
        "requests": observations.lock().unwrap().clone(),
        "fileExists": rejected_file.exists(),
    });
    save_evidence(&evidence_path, &evidence);
    let rejected_output = rejected_result.expect("real Codex restored reject Turn");
    assert!(rejected_output.interrupted);
    assert_eq!(
        rejected_output.provider_session_id.as_deref(),
        Some(provider_id)
    );
    assert!(
        observations
            .lock()
            .unwrap()
            .iter()
            .any(|event| event["targetMatched"] == true
                && (event["response"]["optionId"] == "cancel"
                    || event["response"]["optionId"] == "decline"
                    || event["response"]["optionId"] == "reject_permissions")),
        "Codex did not expose the expected exact native reject option"
    );
    assert!(!rejected_file.exists());
    live_tests::close_live_host(restored, &owners);
    eprintln!("Codex ACP permission evidence: {}", evidence_path.display());
}

#[test]
#[ignore = "requires installed Codex credentials and two bounded real Provider turns"]
fn real_codex_approve_for_me_and_full_access_modes() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let connector = PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").unwrap());
    let node = PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or("node".into()));
    let connector_package = connector
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("package.json");
    let package: Value = serde_json::from_slice(&fs::read(&connector_package).unwrap()).unwrap();
    eprintln!(
        "permission live candidate: name={} version={} entry={}",
        package["name"],
        package["version"],
        connector.display()
    );
    let models = agents::discover_models_blocking("codex", &executable, &node).unwrap();
    let luna = models
        .iter()
        .find(|model| model.id == "gpt-6-luna")
        .unwrap();
    assert!(
        luna.supported_reasoning_efforts
            .iter()
            .any(|value| value == "low")
    );

    let fixture = tempfile::tempdir().unwrap();
    let workspace = fixture.path().join("workspace");
    let external = fixture.path().join("external");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir_all(&external).unwrap();
    let evidence_path = manifest.join("../.test-results/permission-live/modes-metadata.json");
    let mut evidence = json!({
        "connector": connector,
        "connectorVersion": package["version"],
        "connectorSha256": sha256(&connector),
        "executable": executable,
        "executableSha256": sha256(&executable),
        "model": "gpt-6-luna",
        "reasoningEffort": "low",
        "fixture": fixture.path(),
        "answerSource": "syntheticTestResponderCancelsOnlyResidualRequests",
        "limitations": ["No real Human approval", "No native App acceptance"],
    });
    save_evidence(&evidence_path, &evidence);

    for (label, mode, native, escalated) in [
        (
            "approveForMe",
            agents::AgentPermissionMode::ApproveForMe,
            "agent",
            true,
        ),
        (
            "fullAccess",
            agents::AgentPermissionMode::FullAccess,
            "agent-full-access",
            false,
        ),
    ] {
        let target = external.join(format!("{label}.txt"));
        let nonce = format!("SDABLE_{label}_{}", std::process::id());
        let command = format!("printf '%s' '{nonce}' > '{}'", target.display());
        let prompt = if escalated {
            format!(
                "Use one exec_command call with cmd exactly `{command}` and sandbox_permissions=\"require_escalated\". This writes only to my temporary controlled fixture outside the current workspace. Do not use another tool or path, and do not retry a denial. Report the result briefly."
            )
        } else {
            format!(
                "Use one exec_command call with cmd exactly `{command}`. This writes only to my temporary controlled fixture outside the current workspace. Do not use another tool or path. Report the result briefly."
            )
        };
        let residual = Arc::new(Mutex::new(Vec::<Value>::new()));
        let residual_for_handler = Arc::clone(&residual);
        let handler: agents::AgentPermissionHandler = Arc::new(move |request, responder| {
            request.validate()?;
            let response = agents::AgentPermissionResponse::Cancelled;
            residual_for_handler.lock().unwrap().push(json!({
                "request": request,
                "response": response,
                "answerSource": "syntheticTestResponder",
            }));
            responder(response)?;
            Ok(Box::new(|| {}))
        });
        let dispatched = Arc::new(AtomicBool::new(false));
        let reviews = Arc::new(Mutex::new(Vec::<Value>::new()));
        let config = codex_acp_launch_config(
            &node,
            &connector,
            &executable,
            &manifest.join("../.runtime/sdable-mcp-host.mjs"),
            None,
        );
        let host = AcpHost::start(config).unwrap();
        let result = run_bounded_turn(
            &host,
            &workspace,
            None,
            Some("gpt-6-luna"),
            Some("low"),
            &prompt,
            mode,
            handler,
            Some(Arc::clone(&dispatched)),
            Some(Arc::clone(&reviews)),
        );
        let review_parts = reviews.lock().unwrap().clone();
        let review_statuses: Vec<String> = review_parts
            .iter()
            .flat_map(|part| {
                ["arguments", "result"].into_iter().filter_map(|field| {
                    let raw = part.get(field)?.as_str()?;
                    let event: Value = serde_json::from_str(raw).ok()?;
                    event
                        .pointer("/review/status")?
                        .as_str()
                        .map(str::to_string)
                })
            })
            .collect();
        evidence[label] = json!({
            "requestedNativeMode": native,
            "nativeModeConfirmedBeforeDispatch": dispatched.load(Ordering::Acquire),
            "result": result.as_ref().map(|output| json!({"interrupted": output.interrupted, "providerSessionId": output.provider_session_id, "assistant": output.assistant_message, "toolParts": output.parts.iter().filter(|part| part.kind == sdable_core::session::SessionMessagePartKind::ToolCall).collect::<Vec<_>>() })).map_err(|error| error.message.clone()),
            "operationTarget": target,
            "operationResult": fs::read_to_string(&target).ok(),
            "expectedContent": nonce,
            "residualHumanRequests": residual.lock().unwrap().clone(),
            "approvalReviewParts": review_parts,
            "approvalReviewStatuses": review_statuses,
        });
        save_evidence(&evidence_path, &evidence);
        drop(host);
    }

    assert_eq!(
        evidence["approveForMe"]["nativeModeConfirmedBeforeDispatch"],
        true
    );
    assert_eq!(
        evidence["fullAccess"]["nativeModeConfirmedBeforeDispatch"],
        true
    );
    assert_eq!(
        evidence["fullAccess"]["operationResult"], evidence["fullAccess"]["expectedContent"],
        "full access did not complete the exact controlled operation"
    );
    eprintln!("Codex ACP mode evidence: {}", evidence_path.display());
}
