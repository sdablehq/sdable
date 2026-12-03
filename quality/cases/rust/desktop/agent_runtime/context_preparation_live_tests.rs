#![cfg(test)]
use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Proof {
    path: Option<PathBuf>,
    body: Value,
    started: Instant,
}

impl Proof {
    fn new() -> Self {
        Self {
            path: std::env::var_os("SDABLE_CONTEXT_PROOF_PATH").map(PathBuf::from),
            body: json!({
                "scenario": "codex_auto_context_compaction",
                "startedAtUnixMs": unix_ms(),
                "launcherMode": "config-only loader imports the maintained connector unchanged",
                "extension": "sdable.dev/codex-context-observation@1",
                "configured": {
                    "modelAutoCompactTokenLimit": 2500,
                    "modelAutoCompactTokenLimitScope": "body_after_prefix",
                    "features": {
                        "token_budget": {
                            "enabled": true,
                            "use_history_notes_extension": true
                        },
                        "context_management": {
                            "experimental_mode": true
                        }
                    }
                },
                "events": [],
                "failures": []
            }),
            started: Instant::now(),
        }
    }

    fn event(&mut self, event: Value) {
        if let Some(events) = self.body.get_mut("events").and_then(Value::as_array_mut) {
            events.push(event);
        }
    }

    fn failure(&mut self, stage: &str, failure: &agents::AgentTurnFailure) {
        let io_kind = failure
            .error
            .find_source::<std::io::Error>()
            .map(|error| format!("{:?}", error.kind()));
        let item = json!({
            "atMs": self.started.elapsed().as_millis(),
            "stage": stage,
            "outcomeUnknown": failure.outcome_unknown,
            "handlingErrorCount": failure.handling_errors.len(),
            "ioKind": io_kind
        });
        if let Some(failures) = self.body.get_mut("failures").and_then(Value::as_array_mut) {
            failures.push(item);
        }
    }

    fn record_turn(&mut self, turn: usize, result: &agents::AgentTurnOutput) {
        self.event(json!({
            "atMs": self.started.elapsed().as_millis(),
            "event": "turn_completed",
            "turn": turn,
            "interrupted": result.interrupted,
            "providerSessionId": result.provider_session_id,
            "parts": result.parts.iter().map(part_metadata).collect::<Vec<_>>()
        }));
    }
}

impl Drop for Proof {
    fn drop(&mut self) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        if let Some(object) = self.body.as_object_mut() {
            object.insert("finishedAtUnixMs".into(), json!(unix_ms()));
            object.insert(
                "elapsedMs".into(),
                json!(self.started.elapsed().as_millis()),
            );
        }
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.body) {
            let _ = fs::write(path, bytes);
        }
    }
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn part_metadata(part: &sdable_core::session::SessionMessagePart) -> Value {
    json!({
        "id": part.id,
        "kind": format!("{:?}", part.kind),
        "activityKind": part.activity_kind.map(|kind| format!("{:?}", kind)),
        "status": format!("{:?}", part.status)
    })
}

fn snapshot_metadata(snapshot: &agents::AgentTurnSnapshot) -> Value {
    json!({
        "contextPreparation": snapshot.context_preparation.map(|hint| format!("{:?}", hint)),
        "parts": snapshot.parts.iter().map(part_metadata).collect::<Vec<_>>()
    })
}

fn fail(proof: &mut Proof, message: &'static str) -> ! {
    proof.event(json!({
        "atMs": proof.started.elapsed().as_millis(),
        "event": "assertion_failed",
        "diagnostic": message
    }));
    panic!("{message}; see SDABLE_CONTEXT_PROOF_PATH for metadata-only evidence")
}

#[cfg(unix)]
#[test]
#[ignore = "requires authenticated Codex CLI, Node, the maintained Sdable Codex ACP connector, and network access"]
fn codex_automatic_context_compaction_emits_early_hint_clears_and_continues() {
    let mut proof = Proof::new();
    let connector = match std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR") {
        Some(path) => PathBuf::from(path),
        None => fail(&mut proof, "SDABLE_CODEX_ACP_CONNECTOR is required"),
    };
    let executable = match std::env::var_os("CODEX_PATH") {
        Some(path) => PathBuf::from(path),
        None => fail(
            &mut proof,
            "CODEX_PATH must identify the installed Codex CLI",
        ),
    };
    let node = match std::env::var_os("SDABLE_NODE_EXECUTABLE") {
        Some(path) => PathBuf::from(path),
        None => fail(&mut proof, "SDABLE_NODE_EXECUTABLE is required"),
    };
    if !connector.is_file() || !executable.is_file() || !node.is_file() {
        fail(
            &mut proof,
            "Codex connector, CODEX_PATH, and Node must be files",
        );
    }
    let package_manifest = connector
        .parent()
        .and_then(Path::parent)
        .map(|package| package.join("package.json"))
        .unwrap_or_else(|| {
            fail(
                &mut proof,
                "maintained connector package manifest is unavailable",
            )
        });
    let manifest: Value = fs::read(&package_manifest)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| {
            fail(
                &mut proof,
                "maintained connector package manifest is invalid",
            )
        });
    let package_name = manifest.get("name").and_then(Value::as_str);
    let package_version = manifest.get("version").and_then(Value::as_str);
    if package_name != Some("@sdable/codex-acp") || package_version != Some("1.12.0-sdable.1") {
        fail(
            &mut proof,
            "connector path does not identify the maintained Sdable build",
        );
    }

    let root = tempfile::tempdir().unwrap_or_else(|_| {
        fail(
            &mut proof,
            "isolated session directory could not be created",
        )
    });
    let loader = root.path().join("context-preparation-loader.mjs");
    let connector_url = match connector.to_str() {
        Some(path) => serde_json::to_string(path).expect("JSON string path"),
        None => fail(&mut proof, "maintained connector path is not UTF-8"),
    };
    let loader_source = format!(
        r#"import {{pathToFileURL}} from 'node:url';
const config=JSON.parse(process.env.CODEX_CONFIG??'{{}}');
config.model_auto_compact_token_limit=2500;
config.model_auto_compact_token_limit_scope='body_after_prefix';
config.features={{...(config.features??{{}}),
  token_budget:{{...(config.features?.token_budget??{{}}),enabled:true,use_history_notes_extension:true}},
  context_management:{{...(config.features?.context_management??{{}}),experimental_mode:true}}
}};
process.env.CODEX_CONFIG=JSON.stringify(config);
await import(pathToFileURL({connector_url}).href);
"#
    );
    fs::write(&loader, loader_source).unwrap_or_else(|_| {
        fail(
            &mut proof,
            "process-local connector loader could not be written",
        )
    });
    let mcp_host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut launch = codex_acp_launch_config(&node, &loader, &executable, &mcp_host, None);
    launch.current_dir = root.path().to_path_buf();

    let permission_mode = agents::AgentPermissionMode::ApproveForMe;
    let inherited = provider_definition(AcpProviderId::Codex)
        .shared
        .permission_mapping
        .expect("Codex permission mapping")
        .launch_environment(permission_mode);
    let base_config = inherited
        .get("CODEX_CONFIG")
        .and_then(|value| serde_json::from_str::<Value>(&value.to_string_lossy()).ok())
        .unwrap_or_else(|| json!({}));
    proof.event(json!({
        "atMs": proof.started.elapsed().as_millis(),
        "event": "initialize_target",
        "agent": "@sdable/codex-acp",
        "connectorPackage": package_name,
        "connectorVersion": package_version,
        "capability": "sdable.dev/codex-context-observation@1",
        "inheritedLaunchConfigMerged": base_config.is_object()
    }));

    let host = AcpHost::start(launch)
        .unwrap_or_else(|_| fail(&mut proof, "Codex ACP host startup failed"));
    let session_id = "codex-context-preparation-live";
    let server = host
        .ensure_session_server(session_id, "", permission_mode)
        .unwrap_or_else(|_| fail(&mut proof, "Codex ACP initialize failed"));
    let extension_version = server
        .initialized_capabilities
        .support
        .actual_declaration
        .pointer("/_meta/sdable.dev~1codex-context-observation/version")
        .and_then(Value::as_u64);
    if extension_version != Some(1) {
        fail(
            &mut proof,
            "Agent did not negotiate the context observation extension",
        );
    }
    proof.event(json!({
        "atMs": proof.started.elapsed().as_millis(),
        "event": "initialize_negotiated",
        "extensionVersion": extension_version
    }));
    drop(server);
    let mut provider_session_id: Option<String> = None;
    let prompts = [
        "Use your shell tool to run `seq 1 1500` and read its complete output. Then make a second shell call that prints exactly SEQ_CONSUMED. Do not include the sequence in your final answer; reply only with SEQ_CONSUMED after both calls finish.",
        "Continue in this same session. Use your shell tool to run `seq 1 1500` again and read its complete output. Then make a second shell call that prints exactly WARM_SEQ_CONSUMED. Do not include the sequence in your final answer; reply only with WARM_SEQ_CONSUMED after both calls finish.",
        "Continue the prior work. Calculate the exact sum of the integers from 1 through 1500 and reply with only the numeral.",
    ];
    let markers = ["SEQ_CONSUMED", "WARM_SEQ_CONSUMED"];
    let mut native_compaction_part_ids = Vec::new();

    for (turn, prompt) in prompts.into_iter().enumerate() {
        if turn == 1 {
            let id = provider_session_id
                .as_deref()
                .expect("first Turn established Session");
            let history = host
                .read_native_history_page(
                    session_id,
                    root.path(),
                    "",
                    agents::AgentPermissionMode::RequestApproval,
                    crate::agent_runtime::AgentNativeHistoryRequest::latest(id, 50),
                )
                .unwrap_or_else(|_| fail(&mut proof, "same-process history restore failed"));
            let AgentHistoryReadResult::Page(messages) = history else {
                fail(
                    &mut proof,
                    "warm verification requires actual ACP native read-page",
                );
            };
            let messages = messages.messages;
            proof.event(json!({
                "atMs": proof.started.elapsed().as_millis(),
                "event": "warm_history_read_verified",
                "sameProviderSession": true,
                "sameAcpProcess": true,
                "readMethod": "_sdable/read-history",
                "replayedMessageCount": messages.len()
            }));
        }
        if turn == 2 {
            host.stop_session_runtime(session_id)
                .unwrap_or_else(|_| fail(&mut proof, "pre-resume ACP cleanup failed"));
            proof.event(json!({
                "atMs": proof.started.elapsed().as_millis(),
                "event": "cold_resume_requested",
                "providerSessionId": provider_session_id
            }));
        }
        let remaining = Duration::from_secs(180);
        let (cancel_sender, cancel) = mpsc::channel();
        let (finished_sender, finished_receiver) = mpsc::channel();
        let watchdog = thread::spawn(move || {
            if finished_receiver.recv_timeout(remaining).is_err() {
                let _ = cancel_sender.send(());
            }
        });
        let mut snapshots = Vec::new();
        let result = host.run_turn(
            session_id,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root.path(),
                prompt,
                provider_title: Some("Sdable automatic context compaction validation"),
                provider_session_id: provider_session_id.as_deref(),
                fork_before_turn_id: None,
                permission_mode,
                permission_handler: None,

                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |snapshot| {
                let metadata = snapshot_metadata(snapshot);
                let same_as_last = snapshots
                    .last()
                    .is_some_and(|previous: &Value| previous == &metadata);
                if !same_as_last {
                    proof.event(json!({
                        "atMs": proof.started.elapsed().as_millis(),
                        "event": "snapshot",
                        "turn": turn,
                        "snapshot": metadata
                    }));
                    snapshots.push(metadata);
                }
            },
        );
        let _ = finished_sender.send(());
        watchdog.join().expect("180 second cancellation watchdog");

        let output = match result {
            Ok(output) => output,
            Err(failure) => {
                proof.failure("run_turn", &failure);
                fail(
                    &mut proof,
                    "Codex ACP turn failed; inspect metadata-only proof diagnostics",
                );
            }
        };
        proof.record_turn(turn, &output);
        if output.interrupted {
            fail(
                &mut proof,
                "Codex ACP turn was interrupted by the bounded watchdog",
            );
        }
        let observed_session_id = output
            .provider_session_id
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| {
                fail(
                    &mut proof,
                    "Codex ACP omitted the Provider Session identity",
                )
            });
        if let Some(previous) = provider_session_id.as_deref() {
            if previous != observed_session_id {
                fail(
                    &mut proof,
                    "Provider Session identity changed across continuation",
                );
            }
        }
        provider_session_id = Some(observed_session_id.to_owned());

        if turn < 2 {
            if !output.assistant_message.contains(markers[turn]) {
                fail(
                    &mut proof,
                    "long sequence turn did not finish with its required marker",
                );
            }
            let shell_tool_count = output
                .parts
                .iter()
                .filter(|part| {
                    part.kind == sdable_core::session::SessionMessagePartKind::ToolCall
                        && part.activity_kind
                            != Some(sdable_core::session::SessionActivityKind::ContextCompaction)
                })
                .count();
            if shell_tool_count < 2 {
                fail(
                    &mut proof,
                    "each long sequence turn must complete both real shell calls",
                );
            }
            let hint_before_formal = snapshots.iter().any(|snapshot| {
                snapshot
                    .pointer("/contextPreparation")
                    .is_some_and(|value| !value.is_null())
                    && snapshot
                        .pointer("/parts")
                        .and_then(Value::as_array)
                        .is_some_and(|parts| {
                            !parts.iter().any(|part| {
                                part.get("activityKind").and_then(Value::as_str)
                                    == Some("ContextCompaction")
                            })
                        })
            });
            if !hint_before_formal {
                fail(
                    &mut proof,
                    "negotiated early hint was not observed before formal compaction",
                );
            }
            let formal = output
                .parts
                .iter()
                .find(|part| {
                    part.activity_kind
                        == Some(sdable_core::session::SessionActivityKind::ContextCompaction)
                })
                .unwrap_or_else(|| fail(&mut proof, "automatic compaction emitted no native Part"));
            if formal.status != sdable_core::session::SessionMessagePartStatus::Complete {
                fail(
                    &mut proof,
                    "native compaction Part did not complete normally",
                );
            }
            let native_part = part_metadata(formal);
            let identity = formal.id.clone();
            if native_compaction_part_ids
                .iter()
                .any(|previous| previous == &identity)
            {
                fail(
                    &mut proof,
                    "warm native Turns reused the same compaction Part identity",
                );
            }
            native_compaction_part_ids.push(identity.clone());
            let completed_snapshot = snapshots.iter().position(|snapshot| {
                snapshot
                    .pointer("/parts")
                    .and_then(Value::as_array)
                    .is_some_and(|parts| {
                        parts.iter().any(|part| {
                            part.get("id").and_then(Value::as_str) == Some(identity.as_str())
                                && part.get("status").and_then(Value::as_str) == Some("Complete")
                                && part.get("activityKind").and_then(Value::as_str)
                                    == Some("ContextCompaction")
                        })
                    })
            });
            let completed_projection_stable = completed_snapshot.is_some_and(|index| {
                snapshots[index..].iter().all(|snapshot| {
                    snapshot
                        .pointer("/parts")
                        .and_then(Value::as_array)
                        .and_then(|parts| {
                            parts.iter().find(|part| {
                                part.get("id").and_then(Value::as_str) == Some(identity.as_str())
                            })
                        })
                        .is_some_and(|part| {
                            part.get("kind") == native_part.get("kind")
                                && part.get("activityKind") == native_part.get("activityKind")
                                && part.get("status") == native_part.get("status")
                        })
                })
            });
            if !completed_projection_stable {
                fail(
                    &mut proof,
                    "native Part identity/status was not preserved in Host snapshots",
                );
            }
            if snapshots.last().is_some_and(|snapshot| {
                snapshot
                    .get("contextPreparation")
                    .is_some_and(|value| !value.is_null())
            }) {
                fail(
                    &mut proof,
                    "context preparation remained set after the native Turn ended",
                );
            }
            proof.event(json!({
                "atMs": proof.started.elapsed().as_millis(),
                "event": "automatic_compaction_verified",
                "turn": turn,
                "nonCompactionToolCallCount": shell_tool_count,
                "hintPrecededFormalPart": true,
                "nativePart": native_part,
                "hintClearedAtTurnEnd": true
            }));
        } else {
            if !output.assistant_message.contains("1125750") {
                fail(
                    &mut proof,
                    "cold continuation did not complete the requested calculation",
                );
            }
            if snapshots.iter().any(|snapshot| {
                snapshot
                    .get("contextPreparation")
                    .is_some_and(|hint| !hint.is_null())
            }) {
                fail(
                    &mut proof,
                    "cold continuation unexpectedly emitted a preparation hint; review actual raw subscription support",
                );
            }
            proof.event(json!({
                "atMs": proof.started.elapsed().as_millis(),
                "event": "cold_resume_verified",
                "sameProviderSession": true,
                "hintObserved": false,
                "completed": true
            }));
        }
    }

    host.stop_session_runtime(session_id)
        .unwrap_or_else(|_| fail(&mut proof, "temporary ACP session cleanup failed"));
    proof.event(json!({
        "atMs": proof.started.elapsed().as_millis(),
        "event": "continuation_verified",
        "sameProviderSession": true,
        "turnCount": 3,
        "distinctWarmTurnCompactionPartIds": native_compaction_part_ids.len() == 2
    }));
}
