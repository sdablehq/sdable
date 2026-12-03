#![cfg(test)]
use super::*;

fn rpc() -> Value {
    json!({"jsonrpc":"2.0","id":11,"method":"elicitation/create","params":{
        "sessionId":"native-session","toolCallId":"original-call","mode":"form","message":"选择环境",
        "requestedSchema":{"type":"object","properties":{"count":{"type":"integer","minimum":1}},"required":["count"]}
    }})
}

fn codex_question() -> Value {
    json!({"jsonrpc":"2.0","id":31,"method":"elicitation/create","params":{
        "sessionId":"native-session","toolCallId":"question-item","mode":"form",
        "message":"Codex needs your input to continue.","_meta":{"codex":{"autoResolutionMs":null}},
        "requestedSchema":{"type":"object","properties":{
            "deployment":{"type":"string","title":"选择环境","description":"部署方式",
                "_meta":{"codex":{"isOther":true,"isSecret":false}},
                "oneOf":[{"const":"staging","title":"预发布","description":"先验证"},
                    {"const":"production","title":"生产","description":"直接部署"},
                    {"const":"None of the above","title":"None of the above","description":"Provide a different answer in the note field."}]},
            "deployment_note":{"type":"string","title":"Additional answer or note",
                "_meta":{"codex":{"questionId":"deployment","role":"user_note","isSecret":false}}}
        },"required":["deployment"]}
    }})
}

#[test]
fn codex_titled_choices_keep_native_values_and_readable_guidance() {
    let request = parse(&codex_question()["params"]).unwrap();
    let projected = serde_json::to_value(&request).unwrap();
    assert_eq!(
        projected["arguments"]["requestedSchema"]["properties"]["deployment"]["enum"],
        json!(["staging", "production", "None of the above"])
    );
    let guidance =
        projected["arguments"]["requestedSchema"]["properties"]["deployment"]["description"]
            .as_str()
            .unwrap();
    assert!(guidance.contains("预发布 (staging): 先验证"));
    assert!(
        request
            .validate_response(&json!({"action":"accept","content":{"deployment":"staging"}}))
            .is_ok()
    );
    assert!(
        request
            .validate_response(&json!({"action":"accept","content":{"deployment":"预发布"}}))
            .is_err()
    );
    assert!(request.validate_response(&json!({"action":"accept","content":{"deployment":"None of the above","deployment_note":"指定环境"}})).is_ok());
    let mut invalid = codex_question();
    invalid["params"]["requestedSchema"]["properties"]["deployment"]["oneOf"][0]["pattern"] =
        json!("ignored");
    assert!(parse(&invalid["params"]).is_err());
    let mut secret = codex_question();
    secret["params"]["requestedSchema"]["properties"]["deployment"]["_meta"]["codex"]["isSecret"] =
        json!(true);
    assert!(parse(&secret["params"]).is_err());
}

#[test]
fn codex_form_uses_original_callback_after_correction_and_keeps_rpc_identity() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut echo = Command::new("node")
        .args([
            "-e",
            "process.stdin.on('data', b => process.stdout.write(b))",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = Arc::new(Mutex::new(echo.stdin.take()));
    let registry = AcpElicitationRegistry::new(input.clone());
    let (tx, rx) = mpsc::channel();
    let (failures, _) = mpsc::channel();
    let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
    route.elicitation_handler = Some(Arc::new(move |request, respond| {
        assert_eq!(request.tool_call_id.as_deref(), Some("question-item"));
        tx.send((request.payload, respond)).unwrap();
        Ok(Box::new(|| {}))
    }));
    registry.dispatch(&codex_question(), Some(route), false);
    let (payload, respond) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let consumer: InteractionPayload = serde_json::from_value(payload).unwrap();
    consumer.validate().unwrap();
    let entry = registry.pending.lock().unwrap()["31"].clone();
    assert!(
        registry
            .finish(
                "31",
                &entry,
                json!({"action":"accept","content":{"deployment":"unknown"}})
            )
            .is_err()
    );
    assert!(registry.pending.lock().unwrap().contains_key("31"));
    let content = json!({"deployment":"staging"});
    respond(json!({"action":"accept","content":content})).unwrap();
    let mut line = String::new();
    BufReader::new(echo.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["id"], 31);
    assert_eq!(
        response["result"],
        json!({"action":"accept","content":content})
    );
    assert!(registry.pending.lock().unwrap().is_empty());
    assert!(
        registry
            .finish("31", &entry, json!({"action":"cancel"}))
            .is_err()
    );
    input.lock().unwrap().take();
    assert!(echo.wait().unwrap().success());
}
#[test]
fn form_schema_and_answer_are_validated_without_inventing_an_answer() {
    let request = parse(&rpc()["params"]).unwrap();
    assert!(
        request
            .validate_response(&json!({"action":"accept","content":{"count":0}}))
            .is_err()
    );
    assert!(
        request
            .validate_response(&json!({"action":"accept","content":{"count":2}}))
            .is_ok()
    );
    assert!(
        request
            .validate_response(&json!({"action":"cancel"}))
            .is_ok()
    );
    let mut bad = rpc();
    bad["params"]["requestedSchema"]["properties"]["count"]["pattern"] = json!("ignored");
    assert!(parse(&bad["params"]).is_err());
    let mut url = rpc();
    url["params"] = json!({"sessionId":"s","mode":"url","message":"打开","url":"https://example.com/authorize","elicitationId":"url-flow"});
    assert!(parse(&url["params"]).is_ok());
    url["params"]["url"] = json!("javascript:alert(1)");
    assert!(parse(&url["params"]).is_err());
}
#[test]
fn disconnect_and_expiry_cancel_original_callback_and_late_response_is_rejected() {
    for expire in [false, true] {
        let registry = AcpElicitationRegistry::new(Arc::new(Mutex::new(None)));
        let (tx, rx) = mpsc::channel();
        let (failure, _) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let observed = cancelled.clone();
        let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failure, None);
        route.elicitation_handler = Some(Arc::new(move |request, respond| {
            assert_eq!(request.tool_call_id.as_deref(), Some("original-call"));
            tx.send(respond).unwrap();
            let observed = observed.clone();
            Ok(Box::new(move || {
                observed.store(true, Ordering::SeqCst);
            }))
        }));
        registry.dispatch(&rpc(), Some(route.clone()), false);
        let respond = rx.recv().unwrap();
        if expire {
            let entry = registry.pending.lock().unwrap()["11"].clone();
            registry.cancel("11", &entry);
        } else {
            registry.cancel_all();
        }
        assert!(cancelled.load(Ordering::SeqCst));
        assert!(respond(json!({"action":"accept","content":{"count":1}})).is_err());
        assert!(registry.pending.lock().unwrap().is_empty());
        registry.dispatch(&rpc(), Some(route), false);
        assert!(
            rx.try_recv().is_err(),
            "expired request must not open another modal"
        );
    }
}

#[test]
fn url_completion_ends_the_pending_modal_and_ignores_unknown_ids() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut echo = Command::new("node")
        .args([
            "-e",
            "process.stdin.on('data', b => process.stdout.write(b))",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = Arc::new(Mutex::new(echo.stdin.take()));
    let registry = AcpElicitationRegistry::new(input.clone());
    let (tx, rx) = mpsc::channel();
    let (failures, _) = mpsc::channel();
    let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
    route.elicitation_handler = Some(Arc::new(move |_request, respond| {
        tx.send(respond).unwrap();
        Ok(Box::new(|| {}))
    }));
    let mut url = rpc();
    url["params"] = json!({"sessionId":"s","mode":"url","message":"打开","url":"https://example.com/authorize","elicitationId":"url-flow"});
    registry.dispatch(&url, Some(route.clone()), false);
    let respond = rx.recv().unwrap();
    let stdout = echo.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut duplicate = url.clone();
    duplicate["id"] = json!(12);
    registry.dispatch(&duplicate, Some(route), false);
    let mut duplicate_line = String::new();
    reader.read_line(&mut duplicate_line).unwrap();
    let duplicate_response: Value = serde_json::from_str(&duplicate_line).unwrap();
    assert_eq!(duplicate_response["id"], 12);
    assert!(
        duplicate_response["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Duplicated")
    );
    registry.complete_url("missing");
    assert_eq!(registry.pending.lock().unwrap().len(), 1);
    registry.complete_url("url-flow");
    assert!(registry.pending.lock().unwrap().is_empty());
    assert!(registry.url_ids.lock().unwrap().is_empty());
    assert!(respond(json!({"action":"accept"})).is_err());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["id"], 11);
    assert_eq!(response["result"], json!({"action":"accept"}));
}

#[test]
fn timeout_retires_the_same_callback_and_cannot_be_answered_later() {
    for panic_on_cancel in [false, true] {
        let registry = AcpElicitationRegistry::new(Arc::new(Mutex::new(None)));
        let (response_sender, response_receiver) = mpsc::channel();
        let (cancel_sender, cancel_receiver) = mpsc::channel();
        let (failures, failure_receiver) = mpsc::channel();
        let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
        route.elicitation_handler = Some(Arc::new(move |_, respond| {
            response_sender.send(respond).unwrap();
            let cancel_sender = cancel_sender.clone();
            Ok(Box::new(move || {
                cancel_sender.send(()).unwrap();
                if panic_on_cancel {
                    panic!("timeout cancellation failed");
                }
            }))
        }));
        registry.dispatch_with_timeout(&rpc(), Some(route), false, Duration::from_millis(10));
        let respond = response_receiver.recv().unwrap();
        cancel_receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        assert!(registry.pending.lock().unwrap().is_empty());
        assert!(respond(json!({"action":"accept","content":{"count":1}})).is_err());
        if panic_on_cancel {
            let failure = failure_receiver
                .recv_timeout(Duration::from_secs(1))
                .unwrap();
            assert!(
                failure
                    .as_error()
                    .to_string()
                    .contains("timeout cancellation failed")
            );
        }
    }
}
