use super::*;
use crate::agent_runtime::{SdkHost, SessionController, SteeringResult};
use sdable_core::session::SessionId;

struct FollowUp;

impl AcpPrompt for FollowUp {
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        "follow-up".text_blocks()
    }
    fn supplement_meta(&self) -> Option<Value> {
        Some(json!({"sdable.com/input-claim":{"turnId":"claim"}}))
    }
}

#[test]
fn cursor_binding_steers_the_active_run_and_retains_resume_only_history() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "else if(method==='steer') send",
        r#"else if(method==='steer') {
      if (request.params.claimId !== 'claim' || request.params.text !== 'follow-up') process.exit(1);
      send({event:'steering-cut',sessionId:session,runId:'run-1',claimId:'claim'});
      send({id,result:{outcome:'complete_delivered',runId:request.params.runId,seq:2,offset:'offset-2'}});
      send({event:'turn-completed',sessionId:session,runId:'run-1',text:'done'});
    }
    else if(false) send"#,
    );
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    runtime.sdk.lock().unwrap().insert(
        "cursor".into(),
        Arc::new(SdkHost::Cursor(Arc::new(host(&script)))),
    );
    let id = SessionId::from("session".to_owned());
    let (cancel, receiver) = mpsc::channel();
    let (ready, started) = mpsc::channel();
    let output = std::thread::scope(|scope| {
        let _cancel = cancel;
        let worker = scope.spawn(|| {
            runtime.run_turn(
                "session",
                "cursor",
                request(receiver),
                || {
                    ready.send(()).unwrap();
                    Ok(())
                },
                |_| {},
            )
        });
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(runtime.steering_supported("cursor").unwrap());
        {
            let cursor = runtime.sdk.lock().unwrap()["cursor"].cursor().unwrap();
            let _busy = cursor.sessions.lock().unwrap();
            assert!(
                controller
                    .steering_connection("cursor", &id, false)
                    .unwrap()
                    .is_none()
            );
        }
        let route = controller
            .steering_connection("cursor", &id, false)
            .unwrap()
            .unwrap();
        route.require_compatible().unwrap();
        let delivery = route.inject(FollowUp, &[], &[]).unwrap();
        assert_eq!(delivery.result, SteeringResult::Injected);
        assert_eq!(delivery.position.as_ref().unwrap().run_id, "run-1");
        delivery.release(true).unwrap();
        worker.join().unwrap().unwrap()
    });
    assert_eq!(output.provider_session_id.as_deref(), Some("agent-1"));
    assert_eq!(output.provider_turn_id.as_deref(), Some("run-1"));
    assert!(matches!(
        runtime
            .read_full_history(
                "cursor",
                "session",
                "agent-1",
                root.path(),
                "composer-2",
                AgentPermissionMode::FullAccess
            )
            .unwrap(),
        AgentHistoryReadResult::ResumeOnly
    ));
    runtime
        .release_closed_sessions(&["session".into()])
        .unwrap();
    assert!(
        controller
            .steering_connection("cursor", &id, false)
            .unwrap()
            .is_none()
    );
    let methods = std::fs::read_to_string(root.path().join("methods.log")).unwrap();
    assert_eq!(
        methods.lines().collect::<Vec<_>>(),
        ["initialize", "agent", "send", "steer", "release"]
    );
}

#[test]
fn cancellation_acknowledgement_cannot_override_completed_run() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "send({event:'turn-cancelled',sessionId:session,runId:'run-1'});",
        "send({event:'turn-completed',sessionId:session,runId:'run-1',text:'completed first'});",
    );
    let host = host(&script);
    let (stop, cancel) = mpsc::channel();
    let output = host
        .run_turn_bound(
            "race",
            request(cancel),
            &mut |_, _| Ok(()),
            &mut || {
                stop.send(()).unwrap();
                Ok(())
            },
            &mut |_, _| {},
        )
        .unwrap();
    let methods = std::fs::read_to_string(root.path().join("methods.log")).unwrap();
    eprintln!(
        "P06 Cursor local=race native=agent-1 run=run-1 methods={methods:?} terminal=turn-completed interrupted={}",
        output.interrupted
    );
    assert_eq!(methods, "initialize\nagent\nsend\ncancel\n");
    assert!(!output.interrupted);
    assert_eq!(output.assistant_message, "completed first");
}

#[test]
fn replacing_cursor_during_input_preparation_makes_no_steering_call() {
    struct Replacing<'a>(&'a SessionController);
    impl AcpPrompt for Replacing<'_> {
        fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
            self.0.runtime.sdk.lock().unwrap().remove("cursor").unwrap();
            FollowUp.text_blocks()
        }
        fn supplement_meta(&self) -> Option<Value> {
            FollowUp.supplement_meta()
        }
    }
    let (root, script) = fixture_script("");
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let original = Arc::new(SdkHost::Cursor(Arc::new(host(&script))));
    runtime
        .sdk
        .lock()
        .unwrap()
        .insert("cursor".into(), original.clone());
    let (stop, cancel) = mpsc::channel();
    let (ready, wait) = mpsc::channel();
    std::thread::scope(|scope| {
        let running = scope.spawn(|| {
            runtime.run_turn(
                "session",
                "cursor",
                request(cancel),
                || {
                    ready.send(()).unwrap();
                    Ok(())
                },
                |_| {},
            )
        });
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        let route = controller
            .steering_connection("cursor", &SessionId::from("session".to_owned()), false)
            .unwrap()
            .unwrap();
        let result = route.inject(Replacing(&controller), &[], &[]).unwrap();
        stop.send(()).unwrap();
        assert!(running.join().unwrap().unwrap().interrupted);
        assert_eq!(result.result, SteeringResult::OriginalRunEnded);
    });
    let wire = std::fs::read_to_string(root.path().join("methods.log")).unwrap();
    eprintln!("P06 Cursor local=session run=run-1 removed during input methods={wire:?}");
    assert_eq!(wire, "initialize\nagent\nsend\ncancel\n");
}

#[test]
fn cancel_requires_the_target_runs_terminal_and_preserves_observed_output() {
    for confirmed in [true, false] {
        let (root, script) =
            fixture_script("send({event:'delta',sessionId:session,runId:'run-1',text:'partial'});");
        if !confirmed {
            replace_script(
                &script,
                "send({event:'turn-cancelled',sessionId:session,runId:'run-1'});",
                "send({event:'turn-cancelled',sessionId:session,runId:'other'});process.stdout.write('',()=>process.exit(0));",
            );
        }
        let host = host(&script);
        let (stop, cancel) = mpsc::channel();
        let mut seen = String::new();
        let result = host.run_turn_bound(
            "stopping",
            request(cancel),
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |snapshot, _| {
                if seen.is_empty() && !snapshot.parts.is_empty() {
                    seen = snapshot.assistant_text();
                    stop.send(()).unwrap();
                }
            },
        );
        assert_eq!(seen, "partial");
        if confirmed {
            let output = result.unwrap();
            assert!(output.interrupted);
            assert_eq!(output.assistant_message, seen);
            assert_eq!(output.parts[0].status, SessionMessagePartStatus::Incomplete);
        } else {
            assert!(result.unwrap_err().outcome_unknown);
        }
        assert_eq!(
            std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
            "initialize\nagent\nsend\ncancel\n"
        );
    }
}
