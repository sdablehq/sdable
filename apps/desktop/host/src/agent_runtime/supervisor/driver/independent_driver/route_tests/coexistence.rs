use super::*;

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
fn three_simultaneous_runs_steer_cancel_read_release_and_resume_only_their_own_sessions() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    fixture.acp(runtime);
    fixture.cursor(runtime);
    let cwd = fixture.root.path();
    let routes = [
        (
            "opencode",
            "acp-local",
            "acp-agent",
            PERMISSION,
            "hold-acp",
            "again-acp",
        ),
        (
            "cursor",
            "cursor-local",
            "cursor-agent",
            AgentPermissionMode::FullAccess,
            "hold-cursor",
            "again-cursor",
        ),
        (
            ADAPTER,
            SESSION,
            NATIVE,
            PERMISSION,
            "hold-probe",
            "again-probe",
        ),
    ];
    thread::scope(|scope| {
        let (ready, started) = mpsc::channel();
        let mut active = Vec::new();
        for (adapter, local, native, permission_mode, input, _) in routes {
            let (stop, cancel) = mpsc::channel();
            let ready = ready.clone();
            let worker = scope.spawn(move || {
                runtime.run_turn_bound(
                    local,
                    adapter,
                    AgentTurnRequest {
                        cancel,
                        permission_mode,
                        ..request(cwd, input)
                    },
                    None,
                    |id, path| {
                        assert_eq!(id, native);
                        assert_eq!(path, cwd);
                        Ok(())
                    },
                    || {
                        ready.send(local).unwrap();
                        Ok(())
                    },
                    |_, _| {},
                )
            });
            active.push((adapter, local, native, stop, worker));
        }
        let started = (0..3)
            .map(|_| started.recv_timeout(Duration::from_secs(5)).unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            started,
            BTreeSet::from(["acp-local", "cursor-local", SESSION])
        );
        let mut handles = Vec::new();
        for (adapter, local, _, _, _, _) in routes {
            let id = SessionId::from(local.to_owned());
            for (other, _, _, _, _, _) in routes {
                if other != adapter {
                    assert!(
                        controller
                            .steering_connection(other, &id, true)
                            .unwrap()
                            .is_none()
                    );
                }
            }
            let route = controller.steering_connection(adapter, &id, true).unwrap();
            if adapter == "opencode" {
                use crate::agent_runtime::connection_capabilities::{
                    CapabilityStatus, ConnectionCapability,
                };
                let snapshots = controller.connection_capabilities(adapter).unwrap();
                let snapshot = snapshots
                    .iter()
                    .find(|entry| entry.session_id == local)
                    .unwrap();
                let fact = &snapshot.capabilities.facts[&ConnectionCapability::Steering];
                assert_eq!(fact.status, CapabilityStatus::Unsupported);
                let reason = fact.reason.as_deref().unwrap();
                assert_eq!(reason, "The ACP peer did not declare Steering support");
                let route = route.expect("the active ACP session must still have a route");
                assert_eq!(
                    route
                        .require_compatible()
                        .unwrap_err()
                        .as_error()
                        .to_string(),
                    reason
                );
                assert!(route.inject(FollowUp, &[], &[]).is_err());
                eprintln!(
                    "P06 driver={adapter} local={local} instance={} steering={fact:?}",
                    snapshot.instance_id
                );
                continue;
            }
            let route = route.unwrap();
            let delivery = route.inject(FollowUp, &[], &[]).unwrap();
            assert_eq!(delivery.result, SteeringResult::Injected);
            eprintln!(
                "P06 driver={adapter} local={local} steering={:?} position={:?}",
                delivery.result, delivery.position
            );
            if adapter == "cursor" {
                let pos = delivery.position.as_ref().unwrap();
                assert_eq!(pos.run_id, "cursor-run");
                assert_eq!(pos.seq, 2);
                assert_eq!(pos.offset, "offset-2");
            } else {
                assert!(delivery.position.is_none());
            }
            delivery.release(true).unwrap();
            handles.push(route);
        }
        for (adapter, local, native, stop, worker) in active {
            stop.send(()).unwrap();
            let output = worker.join().unwrap().unwrap();
            assert!(output.interrupted);
            assert_eq!(output.provider_session_id.as_deref(), Some(native));
            eprintln!(
                "P06 cancelled driver={adapter} local={local} native={native} turn={:?}",
                output.provider_turn_id
            );
        }
        for handle in handles {
            assert_eq!(
                handle.inject("late", &[], &[]).unwrap().result,
                SteeringResult::OriginalRunEnded
            );
        }
    });
    for (driver, local, native, permission, _, _) in routes.into_iter().rev() {
        let mode = runtime
            .history_read_mode(driver, local, "", permission)
            .unwrap();
        let page = runtime
            .read_native_history_page(
                driver,
                local,
                cwd,
                "",
                permission,
                AgentNativeHistoryRequest::latest(native, 10),
            )
            .unwrap();
        let full = runtime
            .read_full_history(driver, local, native, cwd, "", permission)
            .unwrap();
        eprintln!(
            "P06 driver={driver} local={local} native={native} mode={mode:?} page={page:?} full={full:?}"
        );
        if driver == "cursor" {
            assert!(matches!(
                (mode, page, full),
                (
                    AgentHistoryReadMode::ResumeOnly,
                    AgentHistoryReadResult::ResumeOnly,
                    AgentHistoryReadResult::ResumeOnly
                )
            ));
        } else {
            assert!(matches!(
                (mode, page, full),
                (
                    AgentHistoryReadMode::FullReplay,
                    AgentHistoryReadResult::Unsupported,
                    AgentHistoryReadResult::Replay(_)
                )
            ));
        }
        controller.stop_session_runtime(local).unwrap();
        controller.stop_session_runtime(local).unwrap();
    }
    for (driver, local, native, permission_mode, _, next) in routes {
        let output = runtime
            .run_turn(
                local,
                driver,
                AgentTurnRequest {
                    permission_mode,
                    provider_session_id: Some(native),
                    ..request(cwd, next)
                },
                || Ok(()),
                |_| {},
            )
            .unwrap();
        assert_eq!(output.provider_session_id.as_deref(), Some(native));
        assert!(!output.interrupted);
        controller.stop_session_runtime(local).unwrap();
    }
    let cursor = fixture.log("cursor");
    let acp = fixture.log("acp");
    eprintln!("P06 independent {:?}", probe.events.lock().unwrap());
    let methods = |log: &[Value]| {
        log.iter()
            .map(|v| v["method"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        methods(&cursor),
        [
            "initialize",
            "agent",
            "send",
            "steer",
            "cancel",
            "release",
            "agent",
            "send",
            "release"
        ]
    );
    assert_eq!(cursor[2]["input"], "hold-cursor");
    assert_eq!(cursor[3]["input"], "follow-up");
    assert_eq!(cursor[3]["runId"], "cursor-run");
    assert_eq!(cursor[3]["claimId"], "claim");
    assert_eq!(cursor[4]["runId"], "cursor-run");
    assert_eq!(cursor[6]["agentId"], "cursor-agent");
    assert_eq!(cursor[7]["input"], "again-cursor");
    assert!(cursor[1..].iter().all(|v| v["sessionId"] == "cursor-local"));
    assert_eq!(
        methods(&acp),
        [
            "initialize",
            "session/new",
            "session/prompt",
            "$/cancel_request",
            "session/cancel",
            "session/load",
            "session/close",
            "initialize",
            "session/load",
            "session/prompt",
            "session/close"
        ]
    );
    assert_eq!(acp[2]["input"], "hold-acp");
    assert_eq!(acp[9]["input"], "again-acp");
    assert_ne!(acp[2]["instance"], acp[9]["instance"]);
    for i in [2, 4, 5, 6, 8, 9, 10] {
        assert_eq!(acp[i]["sessionId"], "acp-agent");
    }
    assert_eq!(
        *probe.events.lock().unwrap(),
        [
            "open local-session",
            "send \"hold-probe\"",
            "steer \"follow-up\"",
            "cancel remote-turn",
            "page remote-session",
            "history remote-session",
            "close local-session",
            "open local-session",
            "send \"again-probe\"",
            "close local-session"
        ]
    );
}
