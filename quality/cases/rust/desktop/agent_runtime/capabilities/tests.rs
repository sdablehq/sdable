#![cfg(test)]
use super::*;
use crate::agent_runtime::capabilities::{FormArgs, UrlArgs};
use crate::agent_runtime::session_controller::user_input::tests::{
    answer_context_tool, fixture, invoke,
};
fn form() -> InteractionPayload {
    InteractionPayload::Form(
        serde_json::from_value::<FormArgs>(json!({
            "message":"Choose build settings",
            "requestedSchema":{"type":"object","required":["count","enabled","name"],"properties":{
                "count":{"type":"integer","title":"Workers","minimum":1,"maximum":8},
                "enabled":{"type":"boolean","title":"Enabled"},
                "name":{"type":"string","title":"Name","enum":["debug","release"]}
            }}
        }))
        .unwrap(),
    )
}
fn wait(
    controller: &SessionController,
    session: &SessionId,
    changes: &mpsc::Receiver<()>,
) -> InteractionRequest {
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    loop {
        if let Some(request) = controller.pending_interaction(session.as_str()).unwrap() {
            return request;
        }
        changes
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("request not published");
    }
}
#[test]
fn structured_form_validates_and_preserves_pending_request_on_failure() {
    let (_dir, controller, guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session.as_str())
        .unwrap();
    controller
        .update_snapshot(
            session.as_str(),
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![
                    serde_json::from_value(
                        json!({"id":"tool:form","kind":"toolCall","status":"running"}),
                    )
                    .unwrap(),
                ],
            },
        )
        .unwrap();
    let worker_controller = controller.clone();
    let worker_session = session.clone();
    let worker = thread::spawn(move || {
        invoke(&worker_session, || {
            worker_controller.request_interaction(worker_session.as_str(), "turn:input", form())
        })
    });
    let request = wait(&controller, &session, &changes);
    for content in [
        json!({}),
        json!({"count":9,"enabled":false,"name":"debug"}),
        json!({"count":2.5,"enabled":false,"name":"debug"}),
        json!({"count":2,"enabled":"false","name":"debug"}),
        json!({"count":2,"enabled":false,"name":"other"}),
        json!({"count":2,"enabled":false,"name":"debug","extra":true}),
    ] {
        assert!(
            controller
                .respond_interaction(
                    session.as_str(),
                    &request.request_id,
                    json!({"action":"accept","content":content})
                )
                .is_err()
        );
        assert_eq!(
            wait(&controller, &session, &changes).request_id,
            request.request_id
        );
    }
    let response =
        json!({"action":"accept","content":{"count":2,"enabled":false,"name":"release"}});
    assert!(
        controller
            .respond_interaction("other", &request.request_id, response.clone())
            .is_err()
    );
    let recorded = controller
        .respond_interaction(session.as_str(), &request.request_id, response.clone())
        .unwrap();
    assert_eq!(
        recorded.event_id,
        format!("user-input:{}", request.request_id)
    );
    assert_eq!(recorded.content, "表单响应");
    assert!(recorded.parts[0].arguments.is_none());
    assert_eq!(
        recorded.source,
        Some(sdable_core::session::SessionMessageSource::Sdable)
    );
    let fact = controller
        .lock_session(&session)
        .unwrap()
        .interaction_response(&request.request_id)
        .unwrap();
    assert_eq!(
        crate::agent_runtime::capabilities::interaction_event(
            &controller.read_session(&session).unwrap(),
            &fact
        )
        .unwrap(),
        recorded
    );
    assert_eq!(
        fact.value,
        sdable_core::session::InteractionResponseValue::Validated {
            request: serde_json::to_value(form()).unwrap(),
            response: response.clone(),
        }
    );
    assert_eq!(worker.join().unwrap().unwrap()["status"], "submitted");
    assert!(
        controller
            .respond_interaction(session.as_str(), &request.request_id, response)
            .is_ok()
    );
}
#[test]
fn url_cancel_and_decline_are_distinct_from_form_answers() {
    for action in ["accept", "decline", "cancel"] {
        let (_dir, controller, _guard, session) = fixture();
        let (changed, changes) = mpsc::channel();
        controller.observe_state_changes(move |_| {
            let _ = changed.send(());
        });
        let payload = InteractionPayload::Url(UrlArgs {
            message: "Review the page".into(),
            url: "https://example.com/review".into(),
        });
        let c = controller.clone();
        let id = session.clone();
        let worker = thread::spawn(move || {
            invoke(&id, || {
                c.request_interaction(id.as_str(), "turn:input", payload)
            })
        });
        let request = wait(&controller, &session, &changes);
        assert!(
            controller
                .respond_interaction(
                    session.as_str(),
                    &request.request_id,
                    json!({"action":action,"content":{"authorized":true}})
                )
                .is_err()
        );
        let response = json!({"action":action,"content":null});
        controller
            .respond_interaction(session.as_str(), &request.request_id, response.clone())
            .unwrap();
        assert_eq!(worker.join().unwrap().unwrap()["status"], "submitted");
    }
}

#[test]
fn unsupported_schemas_and_unsafe_urls_never_enter_pending_state() {
    for url in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "http://example.com",
        "https://user:password@example.com",
    ] {
        assert!(
            InteractionPayload::Url(UrlArgs {
                message: "Open".into(),
                url: url.into()
            })
            .validate()
            .is_err()
        );
    }
    for field in [
        json!({"type":"object","title":"Nested"}),
        json!({"type":"string","title":"Regex","pattern":".*"}),
        json!({"type":"string","title":"Long","maxLength":5000}),
    ] {
        let parsed = serde_json::from_value::<FormArgs>(
            json!({"message":"Input","requestedSchema":{"type":"object","properties":{"field":field}}}),
        );
        assert!(
            parsed
                .map(|value| InteractionPayload::Form(value).validate().is_err())
                .unwrap_or(true)
        );
    }
}
#[test]
fn stopped_form_is_the_same_durable_blocker_and_can_be_ignored() {
    let (_dir, controller, guard, session) = fixture();
    let (changed, changes) = mpsc::channel();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(());
    });
    let c = controller.clone();
    let id = session.clone();
    let worker = thread::spawn(move || {
        invoke(&id, || {
            c.request_interaction(id.as_str(), "turn:input", form())
        })
    });
    let request = wait(&controller, &session, &changes);
    drop(guard);
    assert_eq!(worker.join().unwrap().unwrap()["status"], "submitted");
    assert!(
        controller
            .pending_interaction(session.as_str())
            .unwrap()
            .is_some()
    );
    assert!(
        controller
            .respond_interaction(
                session.as_str(),
                &request.request_id,
                json!({"action":"cancel","content":null})
            )
            .is_ok()
    );
}
#[test]
#[ignore = "requires authenticated Codex ACP; synthetic form and URL responses only"]
fn codex_consumes_capability_catalog_form_and_url_results() {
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
    let mut tools: Vec<_> = [true, false]
        .into_iter()
        .map(|form| {
            crate::commands::agent_interaction::tool(
                controller.clone(),
                session.as_str().into(),
                "turn:input".into(),
                form,
            )
        })
        .collect();
    tools.push(answer_context_tool(controller.clone(), session.clone()));
    crate::agent_runtime::capabilities::attach_catalog(&mut tools).unwrap();
    let catalog_called = Arc::new(AtomicBool::new(false));
    let observed = catalog_called.clone();
    let catalog = tools.last_mut().unwrap();
    let original = catalog.handler.clone();
    catalog.handler = Arc::new(move |arguments| {
        observed.store(true, Ordering::SeqCst);
        original(arguments)
    });
    let (stop, stopped) = mpsc::channel();
    let changed = stop.clone();
    controller.observe_state_changes(move |_| {
        let _ = changed.send(true);
    });
    let c = controller.clone();
    let id = session.clone();
    let responder = thread::spawn(move || {
        let mut forms = 0;
        let mut urls = 0;
        let deadline = std::time::Instant::now() + Duration::from_secs(120);
        while let Ok(true) =
            stopped.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
        {
            if let Some(request) = c.pending_interaction(id.as_str()).unwrap() {
                let response = match request.payload {
                    InteractionPayload::Form(_) => {
                        forms += 1;
                        json!({"action":"accept","content":{"workers":3}})
                    }
                    InteractionPayload::Url(_) => {
                        urls += 1;
                        json!({"action":"decline","content":null})
                    }
                    _ => panic!("Unexpected capability"),
                };
                c.respond_interaction(id.as_str(), &request.request_id, response)
                    .unwrap();
            }
        }
        (forms, urls)
    });
    let (_cancel, receiver) = mpsc::channel();
    crate::agent_runtime::publish_turn_tools(session.as_str(), Arc::new(tools.clone()));
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let result = host.run_turn(session.as_str(), AgentTurnRequest {
                                                                      image_offsets: &[],
        elicitation_handler: None,
        cwd:directory.path(),
        prompt:"Synthetic capability test. First call sdable_list_capabilities. Then call sdable_request_form with message 'Workers?' and requestedSchema {type:'object',required:['workers'],properties:{workers:{type:'integer',title:'Workers',minimum:1,maximum:8}}}. Submission returns immediately; poll sdable_read_context for its persisted Human answer. Then call sdable_request_url with message 'Review example' and url 'https://example.com/review'. Do not open the URL. Poll sdable_read_context for its persisted result and reply exactly 'workers=3; url=decline'. These are test fixture responses, not real authorization.",
        provider_title:Some("Synthetic capability test"),provider_session_id:None,fork_before_turn_id:None,permission_mode:agents::AgentPermissionMode::default(),permission_handler:None,writable_roots:&[],model:model.as_deref(),reasoning_effort:None,service_tier:None,images:&[],cancel:receiver,dynamic_tools:&tools,
    }, &mut || Ok(()), &mut |_| {});
    let _ = stop.send(false);
    mcp_registry::clear(session.as_str());
    let counts = responder.join().unwrap();
    let result = result.unwrap();
    assert!(catalog_called.load(Ordering::SeqCst));
    assert_eq!(counts, (1, 1));
    assert!(!result.interrupted);
    assert!(
        result.assistant_message.contains("workers=3; url=decline"),
        "{}",
        result.assistant_message
    );
}
