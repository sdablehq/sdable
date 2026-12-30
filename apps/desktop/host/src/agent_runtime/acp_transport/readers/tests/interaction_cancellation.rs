#![cfg(test)]
use super::*;

fn permission(id: Value) -> Value {
    let mut request = mcp_permission(1, "same-operation");
    request["params"].as_object_mut().unwrap().remove("_meta");
    request["id"] = id;
    request
}

fn cancel(id: Value) -> Value {
    json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":id}})
}

#[test]
fn peer_cancellation_ends_only_the_exact_permission_without_elicitation_support() {
    let replies = permission_wire(|state| {
        *state.connection_capabilities.lock().unwrap() = Default::default();
        let local = state.routes().register(7).unwrap();
        let (updates, other) = mpsc::channel();
        state
            .sessions
            .lock()
            .unwrap()
            .insert("other".into(), updates);
        let (questions, received) = mpsc::channel();
        let (cancelled, observed) = mpsc::channel();
        let (failures, errors) = mpsc::channel();
        state.permission_handlers.lock().unwrap().insert(
            "s".into(),
            AcpPermissionRoute::new(
                Arc::new(move |_, respond| {
                    questions.send(respond).unwrap();
                    let cancelled = cancelled.clone();
                    Ok(Box::new(move || cancelled.send(()).unwrap()))
                }),
                failures,
                None,
            ),
        );
        receive(state, permission(json!(7)));
        receive(state, permission(json!("7")));
        let first = received.try_recv().unwrap();
        let second = received.try_recv().unwrap();
        let update = json!({"method":"session/update","params":{"sessionId":"other","update":{}}});
        receive(state, update.clone());
        assert_eq!(other.try_recv().unwrap(), update);
        receive(state, cancel(json!(7)));
        receive(state, cancel(json!(7)));
        observed.try_recv().unwrap();
        assert!(observed.try_recv().is_err());
        let approve = agents::AgentPermissionResponse::Selected {
            option_id: "allow-original".into(),
        };
        assert!(first(approve.clone()).is_err());
        second(approve).unwrap();
        receive(state, cancel(json!("7")));
        assert!(observed.try_recv().is_err());
        assert!(errors.try_recv().is_err());
        receive(state, json!({"id":7,"result":"local"}));
        assert_eq!(local.try_recv().unwrap()["result"], "local");
    });
    assert_eq!(
        replies,
        vec![
            json!({"jsonrpc":"2.0","id":7,"result":{"outcome":{"outcome":"cancelled"}}}),
            json!({"jsonrpc":"2.0","id":"7","result":{"outcome":{"outcome":"selected","optionId":"allow-original"}}}),
        ]
    );
}

#[test]
fn pending_form_keeps_its_id_across_methods_and_old_connection_close() {
    let form = json!({"jsonrpc":"2.0","id":"same","method":"elicitation/create","params":{
        "sessionId":"s","mode":"form","message":"Name",
        "requestedSchema":{"type":"object","properties":{"name":{"type":"string"}}}
    }});
    let install = |state: &ReaderState| {
        let (responses, received) = mpsc::channel();
        let (failures, _) = mpsc::channel();
        let mut route = AcpPermissionRoute::new(Arc::new(|_, _| unreachable!()), failures, None);
        route.elicitation_handler = Some(Arc::new(move |_, respond| {
            responses.send(respond).unwrap();
            Ok(Box::new(|| {}))
        }));
        state
            .permission_handlers
            .lock()
            .unwrap()
            .insert("s".into(), route);
        receive(state, form.clone());
        received.try_recv().unwrap()
    };
    let replies = permission_wire(|active| {
        let retired = state();
        *retired.connection_capabilities.lock().unwrap() =
            active.connection_capabilities.lock().unwrap().clone();
        let old = install(&retired);
        let live = install(active);
        receive(active, permission(json!("same")));
        retired.close(None);
        receive(&retired, cancel(json!("same")));
        let answer = json!({"action":"accept","content":{"name":"ok"}});
        assert!(old(answer.clone()).is_err());
        live(answer).unwrap();
        receive(active, cancel(json!("same")));
    });
    assert_eq!(
        replies,
        vec![json!({"jsonrpc":"2.0","id":"same","result":{
            "action":"accept","content":{"name":"ok"}
        }})]
    );
}

#[test]
fn same_request_id_in_two_sessions_on_separate_transports_only_replies_once_each() {
    let install = |state: &ReaderState, session: &str| {
        let (pending, callback) = mpsc::channel();
        let (failed, _) = mpsc::channel();
        state.permission_handlers.lock().unwrap().insert(
            session.into(),
            AcpPermissionRoute::new(
                Arc::new(move |_, respond| {
                    pending.send(respond).unwrap();
                    Ok(Box::new(|| {}))
                }),
                failed,
                None,
            ),
        );
        let mut question = permission(json!("same"));
        question["params"]["sessionId"] = json!(session);
        receive(state, question);
        callback.try_recv().unwrap()
    };
    let a = permission_wire(|first| {
        let answer_a = install(first, "a");
        let b = permission_wire(|second| {
            let answer_b = install(second, "b");
            receive(first, cancel(json!("same")));
            receive(first, cancel(json!("same")));
            let approval = agents::AgentPermissionResponse::Selected {
                option_id: "allow-original".into(),
            };
            assert!(answer_a(approval.clone()).is_err());
            answer_b(approval).unwrap();
        });
        assert_eq!(
            b,
            vec![
                json!({"jsonrpc":"2.0","id":"same","result":{"outcome":{"outcome":"selected","optionId":"allow-original"}}})
            ]
        );
    });
    assert_eq!(
        a,
        vec![json!({"jsonrpc":"2.0","id":"same","result":{"outcome":{"outcome":"cancelled"}}})]
    );
}
