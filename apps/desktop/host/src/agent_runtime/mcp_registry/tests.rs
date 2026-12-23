#![cfg(test)]
use super::*;

fn tools(turn: u64) -> Vec<agents::DynamicTool> {
    vec![agents::DynamicTool {
        effects: agents::ToolEffects::unknown(),
        name: agents::ToolName::test("current_turn"),
        description: "Current Turn identity".into(),
        input_schema: json!({"type":"object","properties":{}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| Ok(json!({ "turn": turn }))),
    }]
}

#[test]
fn published_tools_replace_the_previous_turn_and_clear_releases_them() {
    publish("registry-test", Arc::new(tools(1)));
    assert_eq!(revision("registry-test"), 1);
    let first = current("registry-test").unwrap();
    assert_eq!(
        (first[0].handler)(json!({})).unwrap().data.unwrap()["turn"],
        1
    );

    publish("registry-test", Arc::new(tools(2)));
    assert_eq!(revision("registry-test"), 1);
    let second = current("registry-test").unwrap();
    assert_eq!(
        (second[0].handler)(json!({})).unwrap().data.unwrap()["turn"],
        2
    );

    publish(
        "registry-test",
        Arc::new(vec![agents::DynamicTool {
            effects: agents::ToolEffects::read_only(None),
            name: agents::ToolName::test("other_turn"),
            description: "Replaced surface".into(),
            input_schema: json!({"type":"object","properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(|_| Ok(json!({"turn": 3}))),
        }]),
    );
    assert_eq!(revision("registry-test"), 2);

    assert!(current("unknown-session").is_none());
    assert_eq!(revision("unknown-session"), 0);
    clear("registry-test");
    assert!(current("registry-test").is_none());
    assert_eq!(revision("registry-test"), 0);
}

#[test]
fn clearing_a_finished_turn_surface_keeps_the_bridge_tool_set() {
    let mut sessions = sdable_core::session::SessionStore::default();
    let project = sdable_core::ProjectId::from("registry-surface".to_owned());
    let session = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some("attempt".to_owned().into()),
            "opencode".into(),
            "surface".into(),
        )
        .unwrap();
    let role = super::super::capabilities::for_session(&session);
    let surface = Arc::new(super::super::capabilities::TurnSurface::assemble(
        &role,
        &sdable_core::session::TurnId::from("surface-turn".to_owned()),
        ["current_turn".to_owned()],
        super::super::capabilities::execution_boundary(std::path::Path::new("/workspace"), &[]),
        agents::AgentPermissionMode::RequestApproval,
    ));
    publish_surface_with_delivery(
        "surface-clear",
        Some(Arc::clone(&surface)),
        Arc::new(tools(1)),
        None,
        None,
    );
    assert!(turn_surface("surface-clear").is_some());
    let received = delivery_surface("surface-clear");
    assert!(received.authorize("current_turn").unwrap().is_some());
    publish_surface_with_delivery(
        "surface-clear",
        Some(surface),
        Arc::new(tools(2)),
        None,
        None,
    );
    assert!(received.authorize("current_turn").is_err());
    let replacement = delivery_surface("surface-clear");
    assert!(replacement.authorize("current_turn").unwrap().is_some());
    clear_turn_surface("surface-clear");
    assert!(replacement.authorize("current_turn").is_err());
    assert!(
        delivery_surface("surface-clear")
            .authorize("current_turn")
            .is_err()
    );
    assert!(turn_surface("surface-clear").is_none());
    assert!(
        current("surface-clear").is_some(),
        "the bridge keeps its tools for late-call rejection until the next Turn"
    );
    clear("surface-clear");
}

#[test]
fn same_name_discovery_changes_advance_only_the_owning_session_revision() {
    let session = "registry-metadata-change";
    let other = "registry-metadata-other";
    let mut surface = tools(1);
    publish(session, Arc::new(surface.clone()));
    publish(other, Arc::new(tools(1)));
    for (index, field) in ["description", "schema", "effects"].into_iter().enumerate() {
        match field {
            "description" => surface[0].description = "Current Turn target changed".into(),
            "schema" => surface[0].input_schema["additionalProperties"] = json!(false),
            "effects" => surface[0].effects = agents::ToolEffects::read_only(Some(false)),
            _ => unreachable!(),
        }
        publish(session, Arc::new(surface.clone()));
        assert_eq!(revision(session), index as u64 + 2, "{field}");
        assert_eq!(revision(other), 1);
        assert_eq!(
            current(other).unwrap()[0].description,
            "Current Turn identity"
        );
        publish(session, Arc::new(surface.clone()));
        assert_eq!(revision(session), index as u64 + 2);
    }
    clear(session);
    clear(other);
}

#[test]
fn stop_between_predicate_check_and_wait_does_not_lose_the_wake() {
    let session = "registry-stop-wait-handoff";
    publish(session, Arc::new(tools(1)));
    let running = Arc::new(AtomicBool::new(true));
    let waiting_running = Arc::clone(&running);
    let (entered, at_handoff) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let (settled, result) = mpsc::channel();
    let waiter = thread::spawn(move || {
        let value = wait_for_change_before_wait(session, 1, &waiting_running, || {
            entered.send(()).unwrap();
            proceed.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        settled.send(value).unwrap();
    });
    at_handoff.recv_timeout(Duration::from_secs(1)).unwrap();
    running.store(false, Ordering::Release);
    let (woke, wake_result) = mpsc::channel();
    let stopper = thread::spawn(move || {
        wake();
        woke.send(()).unwrap();
    });
    let premature_wake = wake_result.recv_timeout(Duration::from_millis(40));
    release.send(()).unwrap();
    let observed = result.recv_timeout(Duration::from_secs(1));
    if observed.is_err() {
        wake();
    }
    stopper.join().unwrap();
    waiter.join().unwrap();
    clear(session);
    assert!(
        premature_wake.is_err(),
        "stop passed the predicate/wait boundary without synchronization"
    );
    assert_eq!(observed.unwrap(), None);
    assert_eq!(wait_for_change(session, 0, &running), None);
}

#[test]
fn passive_wait_observes_first_publication_changes_and_clear_but_ignores_other_updates() {
    let session = "registry-passive-own-surface";
    let other = "registry-passive-other-surface";
    publish(other, Arc::new(tools(1)));
    let running = Arc::new(AtomicBool::new(true));
    let waiting_running = Arc::clone(&running);
    let (entered, waiting) = mpsc::channel();
    let (settled, result) = mpsc::channel();
    let waiter = thread::spawn(move || {
        let first = wait_for_change_before_wait(session, 0, &waiting_running, || {
            entered.send(()).unwrap();
        });
        settled.send(first).unwrap();
        let next = wait_for_change_before_wait(session, 1, &waiting_running, || {
            entered.send(()).unwrap();
        });
        settled.send(next).unwrap();
    });
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    let mut unrelated = tools(1);
    unrelated[0].description = "Another Session changed".into();
    publish(other, Arc::new(unrelated));
    assert!(result.recv_timeout(Duration::from_millis(40)).is_err());
    publish(session, Arc::new(tools(1)));
    let first = result.recv_timeout(Duration::from_secs(1));
    if first.is_err() {
        running.store(false, Ordering::Release);
        wake();
        waiter.join().unwrap();
        clear(session);
        clear(other);
        panic!("first publication did not wake its waiting bridge");
    }
    assert_eq!(first.unwrap(), Some(1));
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    publish(session, Arc::new(tools(2)));
    assert!(result.recv_timeout(Duration::from_millis(40)).is_err());
    let mut changed = tools(2);
    changed[0].description = "Own Session changed".into();
    publish(session, Arc::new(changed));
    let observed = result.recv_timeout(Duration::from_secs(1));
    if observed.is_err() {
        running.store(false, Ordering::Release);
        wake();
    }
    waiter.join().unwrap();
    assert_eq!(observed.unwrap(), Some(2));
    assert_eq!(
        (current(session).unwrap()[0].handler)(json!({}))
            .unwrap()
            .data
            .unwrap()["turn"],
        2
    );

    let (entered, waiting) = mpsc::channel();
    let (settled, result) = mpsc::channel();
    let waiter = thread::spawn(move || {
        let value = wait_for_change_before_wait(session, 2, &running, || {
            entered.send(()).unwrap();
        });
        settled.send(value).unwrap();
    });
    waiting.recv_timeout(Duration::from_secs(1)).unwrap();
    clear(session);
    let observed = result.recv_timeout(Duration::from_secs(1));
    if observed.is_err() {
        wake();
    }
    waiter.join().unwrap();
    clear(other);
    assert_eq!(observed.unwrap(), None);
}
