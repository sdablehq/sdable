#![cfg(test)]
use super::agent_input::{
    AgentInputBinding, AgentInputDisplay, PredefinedHumanInput, PreparedAgentInput,
};
use super::*;
use sdable_core::{
    ProjectId,
    session::{
        AgentTurnStatus, SessionAnchorKind, SessionEvent, SessionEventKind, SessionMessagePart,
        SessionMessagePartKind, SessionMessagePartStatus, SessionMessageSource, SessionSpace,
        TurnId,
    },
    session_context::AgentInput,
};
use std::{collections::BTreeMap, fs};

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn real_codex_restart_loads_history_and_continues_bound_session() {
    real_agent_roundtrip("codex", false, agents::AgentPermissionMode::ApproveForMe);
}

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn real_codex_reads_history_after_workspace_cleanup() {
    real_agent_roundtrip("codex", true, agents::AgentPermissionMode::RequestApproval);
}

#[test]
#[ignore = "requires installed Claude ACP connector, credentials, and network access"]
fn real_claude_restart_loads_history_and_continues_bound_session() {
    real_agent_roundtrip(
        "claude",
        false,
        agents::AgentPermissionMode::RequestApproval,
    );
}

#[test]
#[ignore = "requires installed OpenCode, credentials, and network access"]
fn real_opencode_restart_loads_history_and_continues_bound_session() {
    real_agent_roundtrip(
        "opencode",
        false,
        agents::AgentPermissionMode::RequestApproval,
    );
}

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn real_codex_failed_native_tool_then_success_replays_history() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE")
            .expect("SDABLE_CODEX_EXECUTABLE must point to the connected Codex CLI"),
    );
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR must point to the installed connector"),
    );
    assert!(executable.is_file(), "installed Codex executable");
    assert!(connector.is_file(), "installed Codex ACP connector");

    let root = tempfile::tempdir().expect("isolated Agent workspace");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut config =
        codex_acp_launch_config(Path::new("node"), &connector, &executable, &bridge, None);
    config.mcp_launcher = None;
    let model =
        std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| config.default_model.clone());
    let old_name = "old-note.txt";
    let actual_name = "recovered-note.txt";
    let marker = format!(
        "SDABLE_REAL_ACP_HISTORY_{}",
        root.path()
            .file_name()
            .and_then(|name| name.to_str())
            .expect("temporary directory name")
    );
    fs::write(root.path().join(actual_name), format!("{marker}\n"))
        .expect("synthetic recovery note");
    assert!(
        !root.path().join(old_name).exists(),
        "old path stays absent"
    );

    let visible_input = format!(
        "Use native local file tools only; do not use MCP or write any files. First attempt to read `{old_name}` exactly and continue after its expected missing-file error. Then search this workspace for the renamed note, read `{actual_name}`, and reply with only its unique marker. The expected marker is not included in this instruction."
    );
    let project = ProjectId::from("acp-history-tool-recovery-smoke".to_owned());
    let mut core = SessionStore::default();
    let session_id = core
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-tool-recovery-smoke".into(),
        )
        .expect("Core Session")
        .id;
    let turn_id = TurnId::from("history-tool-recovery-first".to_owned());
    let input_fingerprint = "sha256:codex-tool-recovery-smoke".to_owned();
    let assistant_event_id = "assistant:codex-tool-recovery-smoke";
    let user_event_id = "user:codex-tool-recovery-smoke";
    core.begin_turn(
        turn_id.clone(),
        &session_id,
        model.clone(),
        None,
        None,
        None,
        input_fingerprint.clone(),
        assistant_event_id.into(),
        1,
    )
    .expect("accepted Core Turn");
    core.admit_human_anchor(
        &session_id,
        &turn_id,
        user_event_id,
        SessionAnchorKind::UserMessage,
        SessionMessageSource::Composer,
        &visible_input,
    )
    .expect("Core user anchor");
    let prompt = PreparedAgentInput::new(
        AgentInput {
            instructions: "Perform the exact filesystem task in the Human request. Use native local tools only, make no changes, and continue after the expected missing-file error.".into(),
            context: json!({"smoke":"isolated-native-tool-recovery"}),
            user_message: visible_input.clone(),
        },
        AgentInputBinding {
            session_id: session_id.as_str().to_owned(),
            turn_id: turn_id.as_str().to_owned(),
            user_event_id: user_event_id.into(),
        },
        AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
    )
    .expect("production input codec");

    let mut observed_statuses = BTreeMap::<String, SessionMessagePartStatus>::new();
    let mut terminal_observations = Vec::<(String, SessionMessagePartStatus)>::new();
    let first_host = AcpHost::start(config.clone()).expect("Codex ACP host");
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        if finished_receiver
            .recv_timeout(Duration::from_secs(120))
            .is_err()
        {
            let _ = cancel_sender.send(());
        }
    });
    let first_result = first_host.run_turn(
        session_id.as_str(),
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt: &prompt,
            provider_title: Some("Isolated ACP failure then recovery smoke"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(|_, respond| {
                respond(agents::AgentPermissionResponse::Cancelled)?;
                Ok(Box::new(|| {}))
            })),

            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |snapshot| {
            for part in snapshot.parts.iter().filter(|part| {
                part.kind == SessionMessagePartKind::ToolCall
                    && part.status != SessionMessagePartStatus::Running
            }) {
                if observed_statuses.insert(part.id.clone(), part.status) != Some(part.status) {
                    terminal_observations.push((part.id.clone(), part.status));
                }
            }
        },
    );
    let _ = finished_sender.send(());
    watchdog.join().expect("Codex ACP smoke watchdog");
    let first =
        first_result.expect("Codex Turn must complete normally after recovering the missing path");
    assert!(
        !first.interrupted,
        "ACP end_turn, not cancellation, must settle the Turn"
    );
    assert!(
        first.assistant_message.contains(&marker),
        "Agent must return the recovered marker"
    );

    let live_failure = failed_tool(&first.parts, old_name)
        .expect("live ACP updates must retain the failed old-path tool Part");
    let failure_facts = part_facts(live_failure);
    assert!(
        has_missing_path_diagnostic(&failure_facts, old_name),
        "live failed Part must retain its diagnostic: {failure_facts}"
    );
    let live_success = completed_tool(&first.parts, actual_name, &marker)
        .expect("live ACP updates must retain a completed read of the renamed note and its output");
    let failure_observation = terminal_observations
        .iter()
        .position(|(id, status)| {
            id == &live_failure.id && *status == SessionMessagePartStatus::Incomplete
        })
        .expect("failed Part must be observed terminal in live ACP updates");
    let success_observation = terminal_observations
        .iter()
        .position(|(id, status)| {
            id == &live_success.id && *status == SessionMessagePartStatus::Complete
        })
        .expect("successful Part must be observed terminal in live ACP updates");
    assert!(
        failure_observation < success_observation,
        "live failure must precede the later completed tool call"
    );

    core.finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .expect("normal Core Turn settlement");
    let core_path = root.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&core_path, &project, &core)
        .expect("persisted isolated Core identity");
    drop(core);
    let provider_id = first
        .provider_session_id
        .clone()
        .expect("durable Provider Session ID");
    drop(first_host);

    let resumed_host = AcpHost::start(config).expect("restarted Codex ACP host");
    let history = resumed_host
        .read_native_history_page(
            session_id.as_str(),
            root.path(),
            &model,
            agents::AgentPermissionMode::RequestApproval,
            crate::agent_runtime::AgentNativeHistoryRequest::latest(&provider_id, 50),
        )
        .expect("Codex ACP session/load");
    let AgentHistoryReadResult::Page(provider_messages) = history else {
        panic!("Codex must advertise session/load for this replay smoke");
    };
    let provider_messages = provider_messages.messages;
    let restored_core =
        SessionStore::load_project(&core_path, &project).expect("restored isolated Core facts");
    let replayed = super::input_replay::project_replayed_inputs(
        &session_id,
        provider_messages,
        &restored_core,
    )
    .expect("verified Agent history");
    let replayed_assistant = replayed
        .messages
        .iter()
        .find(|message| {
            message.kind == SessionEventKind::AssistantMessage && message.content.contains(&marker)
        })
        .expect("replayed assistant event must retain the recovered marker");
    let replay_failure = failed_tool(&replayed_assistant.parts, old_name)
        .expect("session/load must replay the failed old-path tool Part");
    let replay_failure_facts = part_facts(replay_failure);
    assert!(
        has_missing_path_diagnostic(&replay_failure_facts, old_name),
        "replayed failure must retain its diagnostic: {replay_failure_facts}"
    );
    let replay_success = completed_tool(&replayed_assistant.parts, actual_name, &marker)
        .expect("session/load must replay a completed tool Part with the recovered file content");
    assert_ne!(
        replay_failure.id, replay_success.id,
        "the failed and successful calls retain distinct identities"
    );
    let replay_failure_order = replayed_assistant
        .parts
        .iter()
        .position(|part| part.id == replay_failure.id)
        .unwrap();
    let replay_success_order = replayed_assistant
        .parts
        .iter()
        .position(|part| part.id == replay_success.id)
        .unwrap();
    assert!(
        replay_failure_order < replay_success_order,
        "session/load must retain failure-before-success order"
    );

    if let Some(path) = std::env::var_os("SDABLE_ACP_HISTORY_SMOKE_EVIDENCE") {
        let live_event = SessionEvent {
            image_offsets: Vec::new(),
            provider_duration_ms: None,
            provider_turns: Vec::new(),
            images: Vec::new(),
            source: None,
            event_id: assistant_event_id.into(),
            sequence: 1,
            kind: SessionEventKind::AssistantMessage,
            content: first.assistant_message,
            parts: first.parts,
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
        };
        write_history_smoke_evidence(
            Path::new(&path),
            root.path(),
            &marker,
            &visible_input,
            &terminal_observations,
            &live_event,
            &replayed.messages,
            session_id.as_str(),
            &provider_id,
        );
    }
}

fn failed_tool<'a>(parts: &'a [SessionMessagePart], path: &str) -> Option<&'a SessionMessagePart> {
    parts.iter().find(|part| {
        part.kind == SessionMessagePartKind::ToolCall
            && part.status == SessionMessagePartStatus::Incomplete
            && part_facts(part).contains(path)
    })
}

fn completed_tool<'a>(
    parts: &'a [SessionMessagePart],
    path: &str,
    marker: &str,
) -> Option<&'a SessionMessagePart> {
    parts.iter().find(|part| {
        part.kind == SessionMessagePartKind::ToolCall
            && part.status == SessionMessagePartStatus::Complete
            && part_facts(part).contains(path)
            && part_facts(part).contains(marker)
    })
}

fn part_facts(part: &SessionMessagePart) -> String {
    serde_json::to_string(part).expect("Session Part serializes")
}

fn has_missing_path_diagnostic(facts: &str, path: &str) -> bool {
    let facts = facts.to_ascii_lowercase();
    facts.contains(&path.to_ascii_lowercase())
        && [
            "not found",
            "no such file",
            "does not exist",
            "enoent",
            "missing",
            "error",
        ]
        .iter()
        .any(|diagnostic| facts.contains(diagnostic))
}

#[allow(clippy::too_many_arguments)]
fn write_history_smoke_evidence(
    path: &Path,
    workspace: &Path,
    marker: &str,
    visible_input: &str,
    observations: &[(String, SessionMessagePartStatus)],
    live_event: &SessionEvent,
    replayed_messages: &[SessionEvent],
    core_session_id: &str,
    provider_session_id: &str,
) {
    let mut evidence = json!({
        "schemaVersion": 1,
        "provider": "codex",
        "scenario": "native-tool-failure-followed-by-success-and-session-load",
        "contentScope": "synthetic smoke content only; no user Session is exported",
        "marker": marker,
        "liveInputEvent": {
            "source": SessionMessageSource::Composer,
            "eventId": "user:codex-tool-recovery-smoke",
            "sequence": 0,
            "kind": SessionEventKind::UserMessage,
            "content": visible_input,
            "parts": [],
            "providerTurnId": null,
            "interrupted": false,
        },
        "liveTerminalObservations": observations.iter().enumerate().map(|(order, (part_id, status))| json!({
            "order": order,
            "partId": part_id,
            "status": status,
        })).collect::<Vec<_>>(),
        "liveAssistantEvent": live_event,
        "replayedMessages": replayed_messages,
    });
    redact_evidence_value(&mut evidence, workspace);
    let serialized = serde_json::to_string_pretty(&evidence).expect("smoke evidence serializes");
    assert!(
        !serialized.contains(core_session_id),
        "evidence must omit Core Session identity"
    );
    assert!(
        !serialized.contains(provider_session_id),
        "evidence must omit Provider Session identity"
    );
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create requested smoke evidence directory");
    }
    fs::write(path, serialized).expect("write requested ACP history smoke evidence");
    eprintln!(
        "Wrote synthetic ACP history smoke evidence to {}",
        path.display()
    );
}

fn redact_evidence_value(value: &mut serde_json::Value, workspace: &Path) {
    let prefix = workspace.to_string_lossy();
    match value {
        serde_json::Value::String(text) => {
            *text = text.replace(prefix.as_ref(), "<isolated-workspace>")
        }
        serde_json::Value::Array(items) => {
            for item in items {
                redact_evidence_value(item, workspace);
            }
        }
        serde_json::Value::Object(object) => {
            for item in object.values_mut() {
                redact_evidence_value(item, workspace);
            }
        }
        _ => {}
    }
}

use crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture;
use sdable_core::project_storage::{
    ProjectDataPaths, activate_project_storage, close_project_storage,
};

#[test]
#[ignore = "requires Git, Codex ACP, credentials and network access"]
fn real_codex_registered_project_reopens_and_continues_bound_session() {
    let fixture = IntakeFixture::new();
    let project = fixture
        .register(true)
        .expect("register isolated Git project");
    agent_roundtrip(
        "codex",
        false,
        agents::AgentPermissionMode::RequestApproval,
        Some((&fixture, project)),
    );
    assert_eq!(fixture.user_bytes(), b"keep source");
}

fn real_agent_roundtrip(
    adapter: &str,
    reclaim_workspace: bool,
    permission_mode: agents::AgentPermissionMode,
) {
    agent_roundtrip(adapter, reclaim_workspace, permission_mode, None)
}

fn agent_roundtrip(
    adapter: &str,
    reclaim_workspace: bool,
    permission_mode: agents::AgentPermissionMode,
    registered: Option<(&IntakeFixture, sdable_core::Project)>,
) {
    let variable = format!("SDABLE_{}_EXECUTABLE", adapter.to_ascii_uppercase());
    let executable = PathBuf::from(std::env::var_os(&variable).expect(&variable));
    assert!(executable.is_file(), "installed executable");
    let root = tempfile::tempdir().expect("isolated Agent workspace");
    let (workspace, project, core_path, mut core) = if let Some((_, project)) = &registered {
        assert!(!reclaim_workspace);
        let path = ProjectDataPaths::for_project(project).unwrap().database;
        activate_project_storage(&path).unwrap();
        let store = SessionStore::load_project(&path, &project.id).unwrap();
        (project.source_path.clone(), project.id.clone(), path, store)
    } else {
        let workspace = root.path().join("workspace");
        fs::create_dir(&workspace).expect("isolated execution workspace");
        (
            workspace,
            ProjectId::from("history-smoke".to_owned()),
            root.path().join("sessions.sqlite3"),
            SessionStore::default(),
        )
    };
    let previous = core.clone();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let node = Path::new("node");
    let config = match adapter {
        "codex" | "claude" => {
            let variable = format!("SDABLE_{}_ACP_CONNECTOR", adapter.to_ascii_uppercase());
            let connector = PathBuf::from(std::env::var_os(&variable).expect(&variable));
            assert!(connector.is_file(), "installed ACP connector");
            if adapter == "codex" {
                codex_acp_launch_config(node, &connector, &executable, &bridge, None)
            } else {
                claude_acp_launch_config(node, &connector, &executable, root.path(), &bridge, None)
            }
        }
        "opencode" => direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            Some(node),
            &executable,
            &bridge,
        ),
        _ => panic!("unsupported live smoke profile"),
    };
    let model =
        std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| config.default_model.clone());
    let session_id = core
        .open_global_session(
            &project,
            SessionSpace::Changes,
            adapter.into(),
            "open-smoke".into(),
        )
        .expect("Core Session")
        .id;
    let first_turn = TurnId::from("history-first".to_owned());
    let task = "Reply with exactly the supplied token. Do not use tools.";
    let human = "SDABLE_AGENT_HISTORY_729";
    let structured = adapter == "codex" && !reclaim_workspace;
    let source = if structured {
        SessionMessageSource::Sdable
    } else {
        SessionMessageSource::Composer
    };
    let body = if structured {
        format!("{task}\n\n{human}")
    } else {
        "Reply with exactly SDABLE_AGENT_HISTORY_729. Do not use tools.".into()
    };
    let first_fingerprint = "sha256:history-first".to_owned();
    core.begin_turn(
        first_turn.clone(),
        &session_id,
        model.clone(),
        None,
        None,
        Some(
            serde_json::to_value(permission_mode)
                .unwrap()
                .as_str()
                .unwrap()
                .into(),
        ),
        first_fingerprint.clone(),
        "assistant:history-first".into(),
        1,
    )
    .expect("accepted Core Turn");
    core.admit_human_anchor(
        &session_id,
        &first_turn,
        "user:history-first",
        SessionAnchorKind::UserMessage,
        source,
        if structured {
            "Refine plan | SDABLE_AGENT_HISTORY_729"
        } else {
            &body
        },
    )
    .expect("Core user anchor");
    let first_prompt = PreparedAgentInput::new(
        AgentInput {
            instructions: "Answer the Human request without tools.".into(),
            context: json!({"smoke":"isolated"}),
            user_message: body.clone(),
        },
        AgentInputBinding {
            session_id: session_id.as_str().to_owned(),
            turn_id: first_turn.as_str().to_owned(),
            user_event_id: "user:history-first".into(),
        },
        AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source,
            display_text: structured.then(|| "Refine plan".into()),
            human_input: structured.then(|| PredefinedHumanInput {
                text: human.into(),
                task_bytes: Some(task.len()),
            }),
            image_count: 0,
        },
    )
    .expect("production input codec");
    let turn =
        |host: &AcpHost, workspace: &Path, session: Option<&str>, prompt: &PreparedAgentInput| {
            let (_cancel, receiver) = mpsc::channel();
            host.run_turn(
                session_id.as_str(),
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: &workspace,
                    prompt,
                    provider_title: Some("Isolated Agent history smoke"),
                    provider_session_id: session,
                    fork_before_turn_id: None,
                    permission_mode,
                    permission_handler: Some(Arc::new(|_, respond| {
                        respond(agents::AgentPermissionResponse::Cancelled)?;
                        Ok(Box::new(|| {}))
                    })),

                    writable_roots: &[],
                    model: Some(&model),
                    reasoning_effort: None,
                    service_tier: None,
                    images: &[],
                    cancel: receiver,
                    dynamic_tools: &[],
                },
                &mut || Ok(()),
                &mut |_| {},
            )
            .unwrap_or_else(|error| panic!("{adapter} real Turn failed: {error}"))
        };
    let first_host = AcpHost::start(config.clone()).expect("Agent ACP host");
    let first = turn(&first_host, &workspace, None, &first_prompt);
    assert!(
        first.assistant_message.contains("SDABLE_AGENT_HISTORY_729"),
        "Agent must answer the requested token even when the real Provider adds its own notice"
    );
    let provider_id = first
        .provider_session_id
        .clone()
        .expect("durable Provider Session ID");
    core.record_provider_session(
        &session_id,
        provider_id.clone(),
        workspace.to_string_lossy().into_owned(),
    )
    .expect("persisted Provider binding");
    core.finish_turn(&first_turn, AgentTurnStatus::Completed, None, None, 2)
        .expect("settled Core Turn");
    if registered.is_some() {
        core.persist_project_delta(&core_path, &project, &previous)
            .expect("persist registered Project session");
    } else {
        SessionStore::create_project_database(&core_path, &project, &core)
            .expect("persisted Core identity");
    }
    drop(core);
    first_host
        .stop_session_runtime(session_id.as_str())
        .expect("settle first ACP process tree");
    drop(first_host);
    if let Some((fixture, original)) = &registered {
        close_project_storage(&core_path).unwrap();
        let reopened = fixture.register(true).expect("reopen registered Project");
        assert_eq!(original, &reopened);
        activate_project_storage(&core_path).unwrap();
    }
    if reclaim_workspace {
        fs::remove_dir_all(&workspace).expect("reclaim completed execution workspace");
        assert!(!workspace.exists());
    }

    let restored = SessionStore::load_project(&core_path, &project).unwrap();
    let binding = restored.session(&session_id).expect("persisted Session");
    assert_eq!(binding.provider_session_id.as_ref(), Some(&provider_id));
    assert_eq!(binding.provider_workspace.as_deref(), workspace.to_str());
    let provider_id = binding.provider_session_id.unwrap();
    let workspace = PathBuf::from(binding.provider_workspace.unwrap());
    drop(restored);
    let resumed_host = Arc::new(AcpHost::start(config).expect("restarted Agent ACP host"));
    let controller = SessionController::new();
    controller
        .register(&project, core_path.clone())
        .expect("restored Session Store");
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert(adapter.into(), Arc::clone(&resumed_host));
    let mode = controller
        .agent_history_read_mode(adapter, session_id.as_str(), &model)
        .unwrap();
    if registered.is_some() {
        assert_eq!(mode, AgentHistoryReadMode::FullReplay);
    }
    let history = if mode == AgentHistoryReadMode::FullReplay {
        controller.read_agent_history_replay(adapter, session_id.as_str(), &workspace, &model)
    } else {
        controller.read_agent_history_page(
            adapter,
            session_id.as_str(),
            &workspace,
            &model,
            crate::agent_runtime::AgentNativeHistoryRequest::latest(&provider_id, 50),
        )
    }
    .expect("ACP history read mode");
    let history_connection = resumed_host
        .servers
        .lock()
        .unwrap()
        .get(session_id.as_str())
        .cloned();
    let finish = || {
        resumed_host
            .stop_session_runtime(session_id.as_str())
            .expect("settle restarted ACP process tree");
        sdable_core::project_storage::close_project_storage(&core_path)
            .expect("release session store");
    };
    let replayed_history = match history {
        AgentHistoryReadResult::Page(AgentNativeHistoryPage { messages, .. })
        | AgentHistoryReadResult::Replay(messages) => {
            let restored_core =
                SessionStore::load_project(&core_path, &project).expect("restored Core facts");
            let projected =
                super::input_replay::project_replayed_inputs(&session_id, messages, &restored_core)
                    .expect("verified Agent history");
            assert_eq!(projected.messages[0].content, body);
            assert_eq!(
                projected.messages[0].source, None,
                "a cold Provider read has no exact submission claim and stays ordinary"
            );
            assert!(
                !projected.messages[0].content.contains("Harness"),
                "the hidden supplement never reaches the user bubble"
            );
            eprintln!(
                "{adapter} ACP session/load replayed {} messages for the same Provider Session",
                projected.messages.len()
            );
            if reclaim_workspace || registered.is_some() {
                assert!(
                    projected.messages.iter().any(|message| {
                        message.kind == SessionEventKind::AssistantMessage
                            && message.content.contains("SDABLE_AGENT_HISTORY_729")
                    }),
                    "Agent must replay the original assistant response"
                );
            }
            if reclaim_workspace {
                assert!(
                    !workspace.exists(),
                    "history loading must not recreate the workspace"
                );
                eprintln!(
                    "{adapter} ACP replayed original user and assistant history after workspace cleanup"
                );
                finish();
                return;
            }
            true
        }
        AgentHistoryReadResult::ResumeOnly | AgentHistoryReadResult::Unsupported => {
            assert!(
                registered.is_none(),
                "registered Project requires actual history replay"
            );
            eprintln!(
                "{adapter} ACP does not advertise session/load history replay; exercising resume-only continuation"
            );
            if reclaim_workspace {
                assert!(
                    !workspace.exists(),
                    "resume-only history loading must not recreate the workspace"
                );
                finish();
                return;
            }
            false
        }
    };
    let second_prompt = PreparedAgentInput::new(
        AgentInput {
            instructions: "Answer the Human request without tools.".into(),
            context: json!({"smoke":"isolated"}),
            user_message:
                "What exact token did you just say? Reply with that token only. Do not use tools."
                    .into(),
        },
        AgentInputBinding {
            session_id: session_id.as_str().to_owned(),
            turn_id: "history-second".into(),
            user_event_id: "user:history-second".into(),
        },
        AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
    )
    .expect("continued input codec");
    let second = turn(
        &resumed_host,
        &workspace,
        Some(&provider_id),
        &second_prompt,
    );
    if replayed_history {
        let history_connection = history_connection.expect("replayed history connection");
        assert!(
            Arc::ptr_eq(
                &history_connection,
                resumed_host
                    .servers
                    .lock()
                    .unwrap()
                    .get(session_id.as_str())
                    .unwrap(),
            ),
            "same-permission continuation must retain the history connection",
        );
    }
    assert!(
        second
            .assistant_message
            .contains("SDABLE_AGENT_HISTORY_729")
    );
    assert_eq!(
        second.provider_session_id.as_deref(),
        Some(provider_id.as_str())
    );
    finish();
    eprintln!("{adapter} ACP continued the same Provider Session and recalled the token");
}
