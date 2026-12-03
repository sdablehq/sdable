#![cfg(test)]
use super::agent_input::{AgentInputBinding, AgentInputDisplay, PreparedAgentInput};
use super::*;
use sdable_core::{
    ProjectId,
    session::{
        AgentTurnStatus, SessionAnchorKind, SessionEventKind, SessionMessageSource, SessionSpace,
        TurnId,
    },
    session_context::AgentInput,
};
use std::{fs, sync::Arc};

#[test]
#[ignore = "requires installed Claude ACP connector, authenticated Claude Code, and network access"]
fn real_claude_full_replay_matches_completed_composer_inputs() {
    let executable = std::path::PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_EXECUTABLE")
            .expect("SDABLE_CLAUDE_EXECUTABLE must point to the connected Claude Code CLI"),
    );
    let connector = std::path::PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_ACP_CONNECTOR")
            .expect("SDABLE_CLAUDE_ACP_CONNECTOR must point to the installed Claude ACP connector"),
    );
    assert!(executable.is_file(), "installed Claude executable");
    assert!(connector.is_file(), "installed Claude ACP connector");

    let root = tempfile::tempdir().expect("isolated Agent workspace");
    let workspace = root.path().join("workspace");
    fs::create_dir(&workspace).expect("isolated execution workspace");
    let bridge =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let config = claude_acp_launch_config(
        std::path::Path::new("node"),
        &connector,
        &executable,
        root.path(),
        &bridge,
        None,
    );
    let model = std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| "sonnet".to_owned());
    let project = ProjectId::from("claude-input-match".to_owned());
    let mut core = SessionStore::default();
    let session_id = core
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "claude".into(),
            "claude-input-match".into(),
        )
        .expect("Core Session")
        .id;
    let texts = [
        "Reply with exactly SDABLE_MATCH_SAME. Do not use tools.",
        "Reply with exactly SDABLE_MATCH_SAME. Do not use tools.",
        "Reply with exactly SDABLE_MATCH_OTHER. Do not use tools.",
        "Reply with exactly SDABLE_MATCH_LAST. Do not use tools.",
    ];
    let tokens = [
        "SDABLE_MATCH_SAME",
        "SDABLE_MATCH_SAME",
        "SDABLE_MATCH_OTHER",
        "SDABLE_MATCH_LAST",
    ];
    let turn_ids: Vec<TurnId> = (1..=4)
        .map(|index| TurnId::from(format!("turn:match:{index}")))
        .collect();
    let event_ids: Vec<String> = (1..=4)
        .map(|index| format!("user:turn:match:{index}"))
        .collect();
    let host = AcpHost::start(config.clone()).expect("Agent ACP host");
    let mut provider_id: Option<String> = None;
    for index in 0..4 {
        core.begin_turn(
            turn_ids[index].clone(),
            &session_id,
            model.clone(),
            None,
            None,
            None,
            format!("sha256:input-match-{index}"),
            format!("assistant:turn:match:{}", index + 1),
            1,
        )
        .expect("accepted Core Turn");
        core.admit_human_anchor(
            &session_id,
            &turn_ids[index],
            &event_ids[index],
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            texts[index],
        )
        .expect("Core user anchor");
        let prompt = PreparedAgentInput::new(
            AgentInput {
                instructions: "Answer the Human request without tools.".into(),
                context: json!({
                    "toolContext": {
                        "target": {
                            "sessionId": session_id.as_str(),
                            "turnId": turn_ids[index].as_str(),
                        },
                        "sources": {
                            "currentInput": {
                                "sessionId": session_id.as_str(),
                                "turnId": turn_ids[index].as_str(),
                                "eventId": event_ids[index],
                            },
                        },
                    },
                }),
                user_message: texts[index].into(),
            },
            AgentInputBinding {
                session_id: session_id.as_str().to_owned(),
                turn_id: turn_ids[index].as_str().to_owned(),
                user_event_id: event_ids[index].clone(),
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
        let (_cancel, receiver) = mpsc::channel();
        let output = host
            .run_turn(
                session_id.as_str(),
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: &workspace,
                    prompt: &prompt,
                    provider_title: Some("Claude input match verification"),
                    provider_session_id: provider_id.as_deref(),
                    fork_before_turn_id: None,
                    permission_mode: agents::AgentPermissionMode::FullAccess,
                    permission_handler: None,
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
            .expect("real Claude Turn");
        assert!(
            output.assistant_message.contains(tokens[index]),
            "Agent must answer the requested token"
        );
        let observed = output
            .provider_session_id
            .clone()
            .expect("durable Provider Session ID");
        match provider_id.as_deref() {
            Some(expected) => assert_eq!(expected, observed.as_str()),
            None => {
                provider_id = Some(observed.clone());
                core.record_provider_session(
                    &session_id,
                    observed,
                    workspace.to_string_lossy().into_owned(),
                )
                .expect("persisted Provider binding");
            }
        }
        core.finish_turn(&turn_ids[index], AgentTurnStatus::Completed, None, None, 2)
            .expect("settled Core Turn");
    }
    let provider_id = provider_id.expect("durable Provider Session ID");
    let core_path = root.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&core_path, &project, &core)
        .expect("persisted Core identity");
    drop(core);
    drop(host);

    let resumed = Arc::new(AcpHost::start(config).expect("restarted Agent ACP host"));
    let AgentHistoryReadResult::Replay(messages) = resumed
        .read_full_history(
            session_id.as_str(),
            &provider_id,
            root.path(),
            &model,
            agents::AgentPermissionMode::FullAccess,
        )
        .expect("full history replay")
    else {
        panic!("Official full history replay required");
    };
    let controller = SessionController::new();
    controller
        .register(&project, core_path)
        .expect("restored Session Store");
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("claude".into(), Arc::clone(&resumed));
    let projected = controller
        .project_history_inputs(&session_id, messages)
        .expect("projected history");
    for turn_id in &turn_ids {
        assert!(
            projected.matched_input_turn_ids.contains(turn_id.as_str()),
            "real UserPromptSubmit attachment must match completed turn {turn_id:?}"
        );
    }
    assert!(projected.unverified_input_position_ids.is_empty());
    let users: Vec<&SessionEvent> = projected
        .messages
        .iter()
        .filter(|event| event.kind == SessionEventKind::UserMessage)
        .collect();
    assert_eq!(
        users
            .iter()
            .map(|event| event.content.as_str())
            .collect::<Vec<_>>(),
        texts
    );
    for event in &users {
        assert!(
            !event_ids.iter().any(|event_id| event_id == &event.event_id),
            "display keeps the native message identity"
        );
    }
    controller
        .finish_projected_history_load(session_id.as_str(), projected)
        .expect("published history snapshot");
    let page = controller
        .history_page(session_id.as_str(), None, 50)
        .expect("latest history page");
    for turn_id in &turn_ids {
        assert!(
            page.matched_input_turn_ids
                .contains(&turn_id.as_str().to_owned())
        );
    }
    let earlier = controller
        .history_page(
            session_id.as_str(),
            Some(&format!("{}:1", page.history_snapshot_generation)),
            1,
        )
        .expect("earlier history page");
    for turn_id in &turn_ids {
        assert!(
            earlier
                .matched_input_turn_ids
                .contains(&turn_id.as_str().to_owned())
        );
    }
}
