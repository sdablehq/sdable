use super::*;

#[test]
fn repaired_settings_resume_idle_acp_once_after_confirmed_retirement() {
    for negotiated in [true, false] {
        let controller = SessionController::new();
        let runtime = &controller.runtime;
        let fixture = Native::new();
        if !negotiated {
            let source = std::fs::read_to_string(&fixture.script).unwrap();
            std::fs::write(
                &fixture.script,
                source.replace(",sessionCapabilities:{close:{}}", ""),
            )
            .unwrap();
        }
        fixture.acp(runtime);
        let cwd = fixture.root.path();
        let first = runtime
            .run_turn(
                SESSION,
                "opencode",
                request(cwd, "first"),
                || Ok(()),
                |_| {},
            )
            .unwrap();
        let native = first.provider_session_id.as_deref().unwrap();
        let old = runtime.acp.lock().unwrap().get("opencode").unwrap().clone();
        let server = old.servers.lock().unwrap()[SESSION].clone();
        for _ in 0..2 {
            controller
                .publish_preparation_input("opencode", |changed| {
                    *changed = true;
                    Ok(())
                })
                .unwrap();
        }
        fixture.acp(runtime);
        assert_eq!(
            fixture
                .log("acp")
                .iter()
                .filter(|e| e["method"] == "session/prompt")
                .count(),
            1
        );
        let mut dispatched = 0;
        let next = runtime.run_turn_bound(
            SESSION,
            "opencode",
            AgentTurnRequest {
                provider_session_id: Some(native),
                ..request(cwd, "repaired")
            },
            None,
            |id, path| {
                assert_eq!((id, path), (native, cwd));
                assert!(server.process.is_settled());
                assert!(!old.owns(SESSION)?);
                Ok(())
            },
            || {
                dispatched += 1;
                Ok(())
            },
            |_, _| {},
        );
        let log = fixture.log("acp");
        controller.stop_session_runtime(SESSION).unwrap();
        assert_eq!(next.unwrap().provider_session_id.as_deref(), Some(native));
        assert_eq!(dispatched, 1);
        let calls = |method: &str| {
            log.iter()
                .filter(|e| e["method"] == method)
                .collect::<Vec<_>>()
        };
        assert_eq!(calls("session/new").len(), 1);
        let prompts = calls("session/prompt");
        assert_eq!(prompts.len(), 2);
        assert_eq!(prompts[0]["input"], "first");
        assert_eq!(prompts[1]["input"], "repaired");
        assert_ne!(prompts[0]["instance"], prompts[1]["instance"]);
        let loads = calls("session/load");
        assert_eq!(loads.len(), 1);
        assert_eq!(loads[0]["sessionId"], native);
        assert_eq!(loads[0]["instance"], prompts[1]["instance"]);
        let closes = calls("session/close");
        assert_eq!(closes.len(), usize::from(negotiated));
        if negotiated {
            assert_eq!(closes[0]["instance"], prompts[0]["instance"]);
            assert_eq!(closes[0]["sessionId"], native);
        }
    }
}

#[test]
fn repair_does_not_retry_failed_cursor_open_compensation() {
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    let source = std::fs::read_to_string(&fixture.script).unwrap().replace(
        "else if(id!==undefined)reply({});",
        "else if(method==='release'&&!globalThis.refused){globalThis.refused=true;reply({unexpected:true});} else if(id!==undefined)reply({});",
    );
    std::fs::write(&fixture.script, source).unwrap();
    fixture.cursor(runtime);
    let cwd = fixture.root.path();
    let failure = runtime
        .run_turn_bound(
            SESSION,
            "cursor",
            AgentTurnRequest {
                permission_mode: AgentPermissionMode::FullAccess,
                ..request(cwd, "unopened")
            },
            None,
            |_, _| Err("identity checkpoint failed".into()),
            || panic!("unopened dispatch"),
            |_, _| {},
        )
        .unwrap_err();
    assert!(failure.message.contains("identity checkpoint failed"));
    assert_eq!(failure.handling_errors.len(), 1);
    controller.invalidate("cursor");
    runtime
        .prepare_cursor_sdk_at_generation(
            "cursor",
            controller.preparation_generation("cursor").unwrap(),
            CursorSdkConfig {
                adapter_id: "cursor".into(),
                node: fixture.node.clone(),
                script: fixture.script.clone(),
                mcp_host_script: None,
            },
        )
        .unwrap();
    assert!(
        runtime
            .run_turn(
                SESSION,
                "cursor",
                AgentTurnRequest {
                    permission_mode: AgentPermissionMode::FullAccess,
                    provider_session_id: Some("cursor-agent"),
                    ..request(cwd, "blocked")
                },
                || panic!("compensation pending"),
                |_| {},
            )
            .is_err()
    );
    let calls = fixture.log("cursor");
    assert_eq!(calls.iter().filter(|e| e["method"] == "release").count(), 1);
    assert_eq!(calls.iter().filter(|e| e["method"] == "agent").count(), 1);
    assert!(!calls.iter().any(|e| e["method"] == "send"));
    controller.stop_session_runtime(SESSION).unwrap();
    let calls = fixture.log("cursor");
    let releases = calls
        .iter()
        .filter(|e| e["method"] == "release")
        .collect::<Vec<_>>();
    assert_eq!(releases.len(), 2);
    assert_eq!(releases[0]["instance"], releases[1]["instance"]);
}

#[test]
fn repair_cannot_take_a_busy_driver_or_retry_a_failed_release() {
    for busy in [true, false] {
        let (controller, original) = setup();
        let runtime = &controller.runtime;
        let cwd = Path::new("/workspace");
        runtime
            .run_turn(SESSION, ADAPTER, request(cwd, "first"), || Ok(()), |_| {})
            .unwrap();
        let held = busy.then(|| runtime.acquire_driver(ADAPTER, SESSION, false).unwrap());
        if !busy {
            original.release_fails.store(true, Ordering::SeqCst);
            assert!(runtime.release_driver(SESSION, false).is_err());
            original.release_fails.store(false, Ordering::SeqCst);
        }
        controller.invalidate(ADAPTER);
        let next = Arc::new(Probe::default());
        runtime
            .drivers
            .lock()
            .unwrap()
            .publish(ADAPTER.into(), next.clone())
            .unwrap();
        assert!(
            runtime
                .run_turn(
                    SESSION,
                    ADAPTER,
                    AgentTurnRequest {
                        provider_session_id: Some(NATIVE),
                        ..request(cwd, "blocked")
                    },
                    || panic!("cannot send"),
                    |_| {},
                )
                .is_err()
        );
        assert!(next.events.lock().unwrap().is_empty());
        assert!(original.owns(SESSION).unwrap());
        assert_eq!(
            original.events.lock().unwrap().len(),
            if busy { 2 } else { 3 }
        );
        drop(held);
        controller.stop_session_runtime(SESSION).unwrap();
        assert!(!original.owns(SESSION).unwrap());
    }
}

#[test]
fn refused_handoff_never_opens_the_replacement_or_retries_on_send() {
    let (controller, original) = setup();
    let runtime = &controller.runtime;
    let cwd = Path::new("/workspace");
    runtime
        .run_turn(SESSION, ADAPTER, request(cwd, "first"), || Ok(()), |_| {})
        .unwrap();
    controller.invalidate(ADAPTER);
    let next = Arc::new(Probe::default());
    runtime
        .drivers
        .lock()
        .unwrap()
        .publish(ADAPTER.into(), next.clone())
        .unwrap();
    original.release_fails.store(true, Ordering::SeqCst);
    let attempt = || {
        runtime
            .run_turn(
                SESSION,
                ADAPTER,
                AgentTurnRequest {
                    provider_session_id: Some(NATIVE),
                    ..request(cwd, "blocked")
                },
                || panic!("cannot send"),
                |_| {},
            )
            .unwrap_err()
    };
    let failure = attempt();
    assert!(
        failure.message.contains("release refused"),
        "{}",
        failure.message
    );
    original.release_fails.store(false, Ordering::SeqCst);
    attempt();
    assert!(next.events.lock().unwrap().is_empty());
    assert_eq!(
        *original.events.lock().unwrap(),
        ["open local-session", "send \"first\"", "refused"]
    );
    controller.stop_session_runtime(SESSION).unwrap();
    assert!(!original.owns(SESSION).unwrap());
}

#[test]
fn release_wait_cannot_move_a_turn_to_a_new_publication() {
    let (controller, old) = setup();
    let runtime = &controller.runtime;
    let cwd = Path::new("/workspace");
    runtime
        .run_turn(SESSION, ADAPTER, request(cwd, "first"), || Ok(()), |_| {})
        .unwrap();
    controller.invalidate(ADAPTER);
    let replacement = Arc::new(Probe::default());
    let newer = Arc::new(Probe::default());
    runtime
        .drivers
        .lock()
        .unwrap()
        .publish(ADAPTER.into(), replacement.clone())
        .unwrap();
    let attempt = |path, native| {
        runtime.run_turn(
            SESSION,
            ADAPTER,
            AgentTurnRequest {
                provider_session_id: native,
                ..request(path, "stale")
            },
            || panic!("cannot send"),
            |_| {},
        )
    };
    assert!(attempt(cwd, None).is_err());
    assert!(attempt(cwd, Some("incorrect")).is_err());
    assert!(attempt(Path::new("/wrong"), Some(NATIVE)).is_err());
    assert!(old.owns(SESSION).unwrap());
    let (started, observe) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    *old.pause_release.lock().unwrap() = Some((started, paused));
    thread::scope(|scope| {
        let worker = scope.spawn(|| attempt(cwd, Some(NATIVE)));
        observe.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(runtime.bindings.try_lock().is_ok());
        assert!(runtime.drivers.try_lock().is_ok());
        assert!(runtime.preparation_generations.try_lock().is_ok());
        assert!(runtime.release_driver(SESSION, false).is_err());
        assert!(attempt(cwd, Some(NATIVE)).is_err());
        controller.invalidate(ADAPTER);
        runtime
            .drivers
            .lock()
            .unwrap()
            .publish(ADAPTER.into(), newer.clone())
            .unwrap();
        resume.send(()).unwrap();
        assert!(worker.join().unwrap().is_err());
    });
    assert!(!old.owns(SESSION).unwrap());
    assert!(replacement.events.lock().unwrap().is_empty());
    assert!(newer.events.lock().unwrap().is_empty());
    runtime
        .run_turn(
            SESSION,
            ADAPTER,
            AgentTurnRequest {
                provider_session_id: Some(NATIVE),
                ..request(cwd, "fresh")
            },
            || Ok(()),
            |_| {},
        )
        .unwrap();
    assert_eq!(
        *newer.events.lock().unwrap(),
        ["open local-session", "send \"fresh\""]
    );
    controller.stop_session_runtime(SESSION).unwrap();
}
