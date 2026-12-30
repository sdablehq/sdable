#![cfg(test)]
use super::*;
use sdable_core::{
    session::{AgentTurnStatus, SessionAnchorKind, SessionMessageSource, SessionSpace, TurnId},
    session_context::AgentInput,
};

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn real_codex_image_input_preserves_live_pixels_and_observed_history() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("SDABLE_CODEX_EXECUTABLE"),
    );
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("SDABLE_CODEX_ACP_CONNECTOR"),
    );
    let root = tempfile::tempdir().expect("isolated image workspace");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut config =
        codex_acp_launch_config(Path::new("node"), &connector, &executable, &bridge, None);
    config.mcp_launcher = None;
    let model =
        std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| config.default_model.clone());
    let images = vec!["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAb0lEQVR4nO3PAQkAAAyEwO9feoshgnABdLep8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3IPanc8OLDQitxAAAAAElFTkSuQmCC".to_owned()];
    let body = "What is the dominant color of the attached image? Reply with only the lowercase English color name. Do not use tools.";
    let project = ProjectId::from("input-image-smoke".to_owned());
    let mut core = SessionStore::default();
    let session = core
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-image-smoke".into(),
        )
        .unwrap()
        .id;
    let turn = TurnId::from("image-smoke-turn".to_owned());
    let event_id = "user:image-smoke";
    core.begin_turn(
        turn.clone(),
        &session,
        model.clone(),
        None,
        None,
        None,
        "sha256:synthetic-image-smoke".into(),
        "assistant:image-smoke".into(),
        1,
    )
    .unwrap();
    core.admit_human_anchor(
        &session,
        &turn,
        event_id,
        SessionAnchorKind::UserMessage,
        SessionMessageSource::Composer,
        body,
    )
    .unwrap();
    let display = AgentInputDisplay {
        image_offsets: Vec::new(),
        kind: SessionEventKind::UserMessage,
        source: SessionMessageSource::Composer,
        display_text: None,
        human_input: None,
        image_count: images.len(),
    };
    let live = display.to_session_event(event_id.into(), 1, body, &images);
    let prompt = PreparedAgentInput::new(
        AgentInput {
            instructions: "Answer the Human's image question without tools.".into(),
            context: json!({"smoke":"synthetic-image"}),
            user_message: body.into(),
        },
        AgentInputBinding {
            session_id: session.as_str().into(),
            turn_id: turn.as_str().into(),
            user_event_id: event_id.into(),
        },
        display,
    )
    .unwrap();
    let host = AcpHost::start(config.clone()).expect("Codex ACP host");
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if finished_receiver
            .recv_timeout(Duration::from_secs(120))
            .is_err()
        {
            let _ = cancel_sender.send(());
        }
    });
    let result = host.run_turn(
        session.as_str(),
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt: &prompt,
            provider_title: Some("Synthetic image presentation smoke"),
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
            images: &images,
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = finished_sender.send(());
    watchdog.join().unwrap();
    let result = result.expect("real image Turn");
    assert!(!result.interrupted);
    assert_eq!(
        result
            .assistant_message
            .trim()
            .trim_end_matches('.')
            .to_lowercase(),
        "red"
    );
    assert_eq!(live.content, body);
    assert_eq!(live.images, images);
    core.finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let provider_id = result
        .provider_session_id
        .expect("durable Provider Session ID");
    drop(host);
    let host = AcpHost::start(config).expect("restarted Codex ACP host");
    let permission = agents::AgentPermissionMode::RequestApproval;
    let mode = host
        .history_read_mode(session.as_str(), &model, permission)
        .expect("Codex history handshake");
    let history = match mode {
        AgentHistoryReadMode::Paginated => host.read_native_history_page(
            session.as_str(),
            root.path(),
            &model,
            permission,
            AgentNativeHistoryRequest::latest(&provider_id, 50),
        ),
        AgentHistoryReadMode::FullReplay => host.read_full_history(
            session.as_str(),
            &provider_id,
            root.path(),
            &model,
            permission,
        ),
        other => panic!("Codex image replay requires readable history, got {other:?}"),
    }
    .expect("Codex history read");
    let messages = match (mode, history) {
        (AgentHistoryReadMode::Paginated, AgentHistoryReadResult::Page(page)) => page.messages,
        (AgentHistoryReadMode::FullReplay, AgentHistoryReadResult::Replay(messages)) => messages,
        _ => panic!("Codex history must match negotiated mode {mode:?}"),
    };
    let observed_images: Vec<String> = messages
        .iter()
        .filter(|message| message.event.kind == SessionEventKind::UserMessage)
        .flat_map(|message| message.event.images.clone())
        .collect();
    let projected = input_replay::project_replayed_inputs(&session, messages, &core)
        .expect("verified history projection");
    if mode == AgentHistoryReadMode::Paginated {
        assert!(projected.verified_event_ids.contains(event_id));
        assert!(
            projected
                .messages
                .iter()
                .any(|message| { message.event_id == event_id && message.content.contains(body) })
        );
    } else {
        // A cold upstream session/load has no durable Sdable claim. Matching
        // text and pixels must not grant it the local composer's identity.
        assert!(!projected.verified_event_ids.contains(event_id));
        assert!(
            projected
                .messages
                .iter()
                .all(|message| message.event_id != event_id)
        );
        let users = projected
            .messages
            .iter()
            .filter(|message| {
                message.kind == SessionEventKind::UserMessage && message.content.contains(body)
            })
            .collect::<Vec<_>>();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].images, images);
    }
    let replayed_images: Vec<String> = projected
        .messages
        .iter()
        .flat_map(|message| message.images.clone())
        .collect();
    assert_eq!(
        replayed_images, images,
        "Codex replay must restore the submitted pixels from its inline image carrier"
    );
    assert!(
        !projected
            .messages
            .iter()
            .any(|message| message.content.contains("[@image]")),
        "mapped image markers must not remain visible text"
    );
    eprintln!(
        "Image smoke: Agent recognized red; live images {}; raw typed images {}; projected images {}",
        live.images.len(),
        observed_images.len(),
        replayed_images.len()
    );
    if let Some(path) = std::env::var_os("SDABLE_IMAGE_SMOKE_EVIDENCE") {
        let mut evidence = json!({"providerSessionId": provider_id, "reply": result.assistant_message, "liveInput": live, "replayedMessages": projected.messages, "observedTypedImages": observed_images.len()});
        redact_paths(&mut evidence, &root.path().to_string_lossy());
        std::fs::write(path, serde_json::to_vec_pretty(&evidence).unwrap())
            .expect("synthetic smoke evidence");
    }
}

fn redact_paths(value: &mut Value, workspace: &str) {
    match value {
        Value::String(text) => *text = text.replace(workspace, "<isolated-workspace>"),
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| redact_paths(item, workspace)),
        Value::Object(object) => object
            .values_mut()
            .for_each(|item| redact_paths(item, workspace)),
        _ => {}
    }
}
