#![cfg(test)]
fn answer_events(store: &SessionStore, session: &SessionId) -> Vec<SessionEvent> {
    store
        .interaction_responses_for_session(session)
        .iter()
        .map(|fact| crate::agent_runtime::capabilities::interaction_event(store, fact).unwrap())
        .collect()
}

use super::*;

static INPUT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub(crate) fn invoke<T>(session: &SessionId, run: impl FnOnce() -> T) -> T {
    agents::with_tool_invocation(
        Some(agents::ToolInvocation {
            invocation_id: format!(
                "test-call:{}",
                INPUT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ),
            session_id: session.as_str().to_owned(),
        }),
        run,
    )
}
pub(crate) fn answer_context_tool(
    controller: Arc<SessionController>,
    source: SessionId,
) -> agents::DynamicTool {
    agents::DynamicTool {
        name: agents::SdableTool::ReadContext.into(),
        description: "Read persisted Human interaction results for this source Session.".into(),
        input_schema: json!({"type":"object","properties":{},"additionalProperties":false}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| controller.interaction_answers(&source)),
    }
}
fn args() -> UserInputArgs {
    serde_json::from_value(json!({"questions":[{"id":"window","header":"窗口","question":"如何打开？","options":[{"label":"铺满桌面","description":"保留当前桌面"},{"label":"原生全屏","description":"独立全屏空间"}]}]})).unwrap()
}
pub(crate) fn fixture() -> (
    tempfile::TempDir,
    Arc<SessionController>,
    SessionTurnGuard,
    SessionId,
) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:input".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_change_session(
            &project,
            sdable_core::authority::ChangeId::from("change:input".to_string()),
            vec![],
            sdable_core::authority::Stage::Draft,
            None,
            "codex".into(),
            format!(
                "input-session:{}",
                INPUT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ),
        )
        .unwrap()
        .id;
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let (cancel, _) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream:input".into(),
            project,
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("turn:input".to_string()),
            "fingerprint".into(),
            "assistant:input".into(),
            cancel,
        )
        .unwrap();
    (directory, controller, guard, session)
}
fn wait_request(
    controller: &SessionController,
    session: &SessionId,
    changes: &mpsc::Receiver<()>,
) -> UserInputRequest {
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    loop {
        if let Some(request) = controller.pending_user_input(session.as_str()).unwrap() {
            return request;
        }
        changes
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("request not published");
    }
}
fn start(
    controller: Arc<SessionController>,
    session: SessionId,
) -> thread::JoinHandle<Result<Value, sdable_core::error::ErrorInput>> {
    thread::spawn(move || {
        invoke(&session, || {
            controller.request_user_input(session.as_str(), "turn:input", args())
        })
    })
}
#[test]
fn multiple_question_answers_keep_exact_body_and_order_after_reload() {
    let (_directory, controller, _guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let mut questions = args();
    questions.questions.push(
        serde_json::from_value(json!({
            "id":"details","header":"Details","question":"Explain the preferred layout",
            "options":[{"label":"Compact"},{"label":"Spacious"}]
        }))
        .unwrap(),
    );
    let owner = controller.clone();
    let target = session.clone();
    let worker = thread::spawn(move || {
        invoke(&target, || {
            owner.request_user_input(target.as_str(), "turn:input", questions)
        })
    });
    let request = wait_request(&controller, &session, &changes);
    let response: UserInputResponse = serde_json::from_value(json!({
        "answers":{
            "window":{"answers":["铺满桌面"]},
            "details":{"answers":["First line\n\nLast line"]}
        },"cancelled":false
    }))
    .unwrap();
    controller
        .respond_user_input(session.as_str(), &request.request_id, response)
        .unwrap();
    assert!(worker.join().unwrap().is_ok());
    let store = controller.lock_session(&session).unwrap();
    let answer = answer_events(&store, &session)
        .into_iter()
        .find(|event| event.event_id.starts_with("user-input:"))
        .unwrap();
    assert_eq!(answer.parts.len(), 1);
    assert_eq!(
        answer.parts[0].text,
        "如何打开？\n铺满桌面\n\nExplain the preferred layout\nFirst line\n\nLast line"
    );
    let metadata: Value =
        serde_json::from_str(answer.parts[0].arguments.as_deref().unwrap()).unwrap();
    assert_eq!(
        metadata["questionAnswers"],
        json!([
            {"question":"如何打开？","answer":"铺满桌面"},
            {"question":"Explain the preferred layout","answer":"First line\n\nLast line"}
        ])
    );
    let restored = SessionStore::read_project_snapshot(
        store.path(),
        &ProjectId::from("project:input".to_string()),
    )
    .unwrap();
    assert_eq!(
        answer_events(&restored, &session)
            .into_iter()
            .find(|event| event.event_id == answer.event_id),
        Some(answer)
    );
}
#[test]
fn invalid_answer_preserves_request_for_retry_and_cancel_returns_no_answers() {
    let (_directory, controller, _guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let worker = start(controller.clone(), session.clone());
    let request = wait_request(&controller, &session, &changes);
    let invalid = UserInputResponse {
        answers: BTreeMap::new(),
        cancelled: false,
    };
    assert!(
        controller
            .respond_user_input(session.as_str(), &request.request_id, invalid)
            .is_err()
    );
    assert!(
        controller
            .pending_user_input(session.as_str())
            .unwrap()
            .is_some()
    );
    controller
        .respond_user_input(
            session.as_str(),
            &request.request_id,
            UserInputResponse {
                answers: BTreeMap::new(),
                cancelled: true,
            },
        )
        .unwrap();
    let result = worker.join().unwrap().unwrap();
    assert_eq!(result["status"], "submitted");
    assert_eq!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction(&request.request_id)
            .unwrap()
            .result,
        Some(sdable_core::session::InteractionResult::Ignored)
    );
}
#[test]
fn ordinary_session_rejects_deferred_questions_without_writing_an_interaction() {
    let (_directory, controller, _guard, source) = fixture();
    let session = {
        let mut store = controller.lock_session(&source).unwrap();
        let project = store.session(&source).unwrap().project_id;
        let mut next = store.clone();
        let session = next
            .open_global_session(
                &project,
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                "ordinary".into(),
            )
            .unwrap()
            .id;
        store.persist(next).unwrap();
        session
    };
    let result = controller.submit_durable_interaction(
        session.as_str(),
        "unused-turn",
        crate::agent_runtime::capabilities::InteractionPayload::Questions(args()),
        true,
        Some("unbound-deferred-question"),
    );
    assert!(
        result
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Change-bound")
    );
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction("unbound-deferred-question")
            .is_none()
    );
}

#[test]
fn stopped_turn_retains_question_and_accepts_late_response() {
    let (_directory, controller, guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let worker = start(controller.clone(), session.clone());
    let request = wait_request(&controller, &session, &changes);
    controller.cancel_turn(session.as_str()).unwrap();
    assert_eq!(worker.join().unwrap().unwrap()["status"], "submitted");
    assert!(
        controller
            .respond_user_input(
                session.as_str(),
                &request.request_id,
                UserInputResponse {
                    answers: BTreeMap::new(),
                    cancelled: true
                }
            )
            .is_ok()
    );
    assert!(
        controller
            .pending_user_input(session.as_str())
            .unwrap()
            .is_none()
    );
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction_response(&request.request_id)
            .is_some()
    );
    drop(guard);
    assert!(
        controller
            .request_user_input(session.as_str(), "turn:input", args())
            .is_err()
    );
}
#[test]
fn request_validation_rejects_duplicate_ids_and_invalid_options_before_waiting() {
    let mut input = args();
    input.questions.push(input.questions[0].clone());
    assert!(input.validate().is_err());
    let mut input = args();
    input.questions[0].options[1].label = input.questions[0].options[0].label.clone();
    assert!(input.validate().is_err());
    assert!(UserInputArgs { questions: vec![] }.validate().is_err());
    assert!(serde_json::from_value::<UserInputArgs>(json!({"questions":[],"plan":true})).is_err());
}

#[test]
fn request_validation_accepts_label_only_options_and_rejects_empty_descriptions() {
    let mut input = args();
    input.questions[0].options[0].description = None;
    assert!(input.validate().is_ok());
    let value = serde_json::to_value(&input).unwrap();
    assert!(
        value["questions"][0]["options"][0]
            .get("description")
            .is_none()
    );
    assert!(
        serde_json::from_value::<UserInputArgs>(value)
            .unwrap()
            .validate()
            .is_ok()
    );

    input.questions[0].options[0].description = Some("   ".into());
    assert!(input.validate().is_err());
}

#[test]
fn request_user_input_tool_requires_only_option_labels() {
    let (_directory, controller, _guard, session) = fixture();
    let tool = crate::commands::agent_user_input::tool(
        controller,
        session.as_str().to_string(),
        "turn:input".into(),
    );
    assert_eq!(
        tool.input_schema["properties"]["questions"]["items"]["properties"]["options"]["items"]["required"],
        json!(["label"])
    );
}

#[test]
fn persistence_failure_does_not_deliver_answer_and_can_retry() {
    let (_directory, controller, _guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let worker = start(controller.clone(), session.clone());
    let request = wait_request(&controller, &session, &changes);
    let path = controller
        .lock_session(&session)
        .unwrap()
        .path()
        .to_path_buf();
    let backup = path.with_extension("backup");
    std::fs::rename(&path, &backup).unwrap();
    std::fs::create_dir(&path).unwrap();
    let response = UserInputResponse {
        answers: BTreeMap::new(),
        cancelled: true,
    };
    assert!(
        controller
            .respond_user_input(session.as_str(), &request.request_id, response.clone())
            .is_err()
    );
    assert!(controller.pending_user_input(session.as_str()).is_err());
    assert_eq!(worker.join().unwrap().unwrap()["status"], "submitted");
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&backup, &path).unwrap();
    assert!(
        controller
            .pending_user_input(session.as_str())
            .unwrap()
            .is_some()
    );
    assert!(
        !answer_events(&controller.lock_session(&session).unwrap(), &session)
            .iter()
            .any(|event| event.event_id.starts_with("user-input:"))
    );
    controller
        .respond_user_input(session.as_str(), &request.request_id, response)
        .unwrap();
    assert_eq!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction(&request.request_id)
            .unwrap()
            .result,
        Some(sdable_core::session::InteractionResult::Ignored)
    );
}

#[test]
#[ignore = "requires authenticated Codex and authorization for a synthetic question prompt"]
fn codex_uses_general_user_input_and_consumes_answer() {
    let (directory, controller, _guard, session) = fixture();
    let connector = PathBuf::from(std::env::var("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = PathBuf::from(std::env::var("SDABLE_CODEX_EXECUTABLE").unwrap());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let host = AcpHost::start(config).unwrap();
    let mut tools = vec![crate::commands::agent_user_input::tool(
        controller.clone(),
        session.as_str().to_string(),
        "turn:input".into(),
    )];
    tools.push(answer_context_tool(controller.clone(), session.clone()));
    mcp_registry::publish(session.as_str(), Arc::new(tools.clone()));
    let answer_owner = controller.clone();
    let answer_session = session.clone();
    let (stop, stopped) = mpsc::channel();
    let changed = stop.clone();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(true);
    });
    let responder = thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(120);
        while let Ok(true) =
            stopped.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
        {
            if let Some(request) = answer_owner
                .pending_user_input(answer_session.as_str())
                .unwrap()
            {
                let answers = request
                    .questions
                    .iter()
                    .map(|question| {
                        (
                            question.id.clone(),
                            UserInputAnswer {
                                answers: vec!["Blue".into()],
                            },
                        )
                    })
                    .collect();
                answer_owner
                    .respond_user_input(
                        answer_session.as_str(),
                        &request.request_id,
                        UserInputResponse {
                            answers,
                            cancelled: false,
                        },
                    )
                    .unwrap();
                return true;
            }
        }
        false
    });
    let (_cancel, receiver) = mpsc::channel();
    let output = host.run_turn(session.as_str(), AgentTurnRequest {
                                                                      image_offsets: &[],
        elicitation_handler: None,
        cwd: directory.path(),
        prompt: "This is a synthetic interaction test. Ask me to choose Red or Blue using sdable_request_user_input, with one question and descriptions. Submission returns immediately. Poll sdable_read_context until the persisted Human response appears, then reply exactly with the chosen color. Do not read files, run commands, access external data or ask any other question.",
        provider_title: Some("Synthetic input test"), provider_session_id: None, fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::default(), permission_handler: None,  writable_roots: &[],
        model: None, reasoning_effort: None, service_tier: None, images: &[], cancel: receiver, dynamic_tools: &tools,
    }, &mut || Ok(()), &mut |_| {});
    mcp_registry::clear(session.as_str());
    let _ = stop.send(false);
    let answered = responder.join().unwrap();
    let output = output.unwrap();
    assert!(
        answered,
        "Provider did not request user input; response: {}",
        output.assistant_message
    );
    assert!(!output.interrupted);
    assert!(
        output.assistant_message.contains("Blue"),
        "Provider did not consume returned answer"
    );
    let restored = SessionStore::read_project_snapshot(
        controller.lock_session(&session).unwrap().path(),
        &ProjectId::from("project:input".to_string()),
    )
    .unwrap();
    let history = answer_events(&restored, &session);
    let answer = history
        .iter()
        .find(|event| event.event_id.starts_with("user-input:"))
        .unwrap();
    assert_eq!(
        answer.source,
        Some(sdable_core::session::SessionMessageSource::Sdable)
    );
    assert_eq!(answer.content, "问题回答");
    assert!(answer.parts.iter().any(|part| part.text.contains("Blue")));
    let metadata: Value =
        serde_json::from_str(answer.parts[0].arguments.as_deref().unwrap()).unwrap();
    assert_eq!(metadata["questionAnswers"].as_array().unwrap().len(), 1);
    let question = metadata["questionAnswers"][0]["question"].as_str().unwrap();
    assert!(!question.trim().is_empty());
    assert_eq!(metadata["questionAnswers"][0]["answer"], "Blue");
    assert_eq!(answer.parts[0].text, format!("{question}\nBlue"));
}

#[test]
fn turn_guard_loss_retains_multiple_pending_questions() {
    let (_directory, controller, guard, session) = fixture();
    let first = start(controller.clone(), session.clone())
        .join()
        .unwrap()
        .unwrap();
    let second = start(controller.clone(), session.clone())
        .join()
        .unwrap()
        .unwrap();
    assert_ne!(first["interactionId"], second["interactionId"]);
    drop(guard);
    assert_eq!(
        controller
            .lock_session(&session)
            .unwrap()
            .interactions_for_session(&session)
            .len(),
        2
    );
    assert!(
        controller
            .pending_user_input(session.as_str())
            .unwrap()
            .is_some()
    );
}
