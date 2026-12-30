#![cfg(test)]

use super::*;
use crate::agent_runtime::{cursor_sdk::CursorSdkConfig, sdk_contract::SdkContractConfig};

fn request<P>(cwd: &Path, prompt: P) -> AgentTurnRequest<'_, P> {
    AgentTurnRequest {
        cwd,
        prompt,
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: PERMISSION,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: None,
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel: mpsc::channel().1,
        dynamic_tools: &[],
    }
}

fn setup() -> (SessionController, Arc<Probe>) {
    let controller = SessionController::new();
    let probe = Arc::new(Probe::default());
    controller
        .runtime
        .drivers
        .lock()
        .unwrap()
        .publish(ADAPTER.into(), probe.clone())
        .unwrap();
    (controller, probe)
}

#[test]
fn conflicting_registration_cannot_shadow_a_prepared_driver() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    assert!(runtime.prepared_driver("unknown").unwrap().is_none());
    let result = runtime.prepare_sdk_contract(ADAPTER, SdkContractConfig::complete(ADAPTER));
    eprintln!("duplicate registration accepted={}", result.is_ok());
    assert!(result.is_err());
    assert!(runtime.sdk_host(ADAPTER).unwrap().is_none());
    assert!(probe.events.lock().unwrap().is_empty());
}

#[test]
fn unbound_non_acp_owner_releases_once() {
    let (controller, probe) = setup();
    probe.open.store(true, Ordering::SeqCst);
    for _ in 0..2 {
        controller
            .runtime
            .release_closed_sessions(&[SESSION.into()])
            .unwrap();
    }
    eprintln!("unbound release {:?}", probe.events.lock().unwrap());
    assert_eq!(*probe.events.lock().unwrap(), ["close local-session"]);
}

#[test]
fn no_second_open_or_delivery_across_exit_during_identity_checkpoint() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let (ready, started) = mpsc::channel();
    let (resume, blocked) = mpsc::channel();
    let cwd = Path::new("/workspace");
    let result = thread::scope(|scope| {
        let worker = scope.spawn(move || {
            runtime.run_turn_bound(
                SESSION,
                ADAPTER,
                request(cwd, "stale"),
                None,
                |_, _| {
                    ready.send(()).unwrap();
                    blocked.recv_timeout(Duration::from_secs(5)).unwrap();
                    Ok(())
                },
                || Ok(()),
                |_, _| {},
            )
        });
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(
            runtime
                .run_turn(SESSION, ADAPTER, request(cwd, "overlap"), || Ok(()), |_| {})
                .is_err()
        );
        controller.begin_exit().unwrap();
        controller.resume_connection_admission();
        resume.send(()).unwrap();
        worker.join().unwrap()
    });
    eprintln!(
        "exit during open success={} events={:?}",
        result.is_ok(),
        probe.events.lock().unwrap()
    );
    assert!(result.is_err() || result.unwrap().interrupted);
    assert_eq!(*probe.events.lock().unwrap(), ["open local-session"]);
}

struct Native {
    root: tempfile::TempDir,
    script: PathBuf,
    node: PathBuf,
}

impl Native {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("route.mjs");
        std::fs::write(&script,r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const cursor = process.argv[2]==='serve';
let promptId;
const log=new URL(cursor?'cursor.log':'acp.log',import.meta.url);
const send=value=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',...value})+'\n');
const options=[{id:'mode',category:'mode',type:'select',currentValue:'plan',options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
createInterface({input:process.stdin}).on('line',line=>{
  const {id,method,params:p}=JSON.parse(line);
  const sessionId=p?.sessionId, input=p?.text??p?.prompt?.[0]?.text;
  appendFileSync(log,JSON.stringify({instance:process.pid,id,method,sessionId,input,agentId:p?.agentId,runId:p?.runId,claimId:p?.claimId})+'\n');
  const reply=result=>send({id,result});
  if(method==='initialize') reply(cursor?{available:true,version:'test'}:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
  else if(method==='agent') reply({agentId:'cursor-agent'});
  else if(method==='send'){
    reply({accepted:true,runId:'cursor-run'});
    if(input!=='hold-cursor')send({event:'turn-completed',sessionId,runId:'cursor-run',text:'done'});
  } else if(method==='cancel') {
    reply({acknowledged:true});
    send({event:'turn-cancelled',sessionId,runId:p.runId});
  } else if(method==='steer') {
    send({event:'steering-cut',sessionId,runId:p.runId,claimId:p.claimId});
    reply({outcome:'complete_delivered',runId:p.runId,seq:2,offset:'offset-2'});
  } else if(method==='session/new'||method==='session/load') reply({sessionId:'acp-agent',configOptions:options});
  else if(method==='session/prompt'){
    if(input==='hold-acp')promptId=id;
    else reply({stopReason:'end_turn'});
  } else if(method==='session/cancel')send({id:promptId,result:{stopReason:'cancelled'}});
  else if(id!==undefined)reply({});
});
setTimeout(()=>process.exit(1),15000).unref();
"#).unwrap();
        let node = std::env::var_os("SDABLE_TEST_NODE")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::split_paths(&std::env::var_os("PATH")?)
                    .map(|p| p.join("node"))
                    .find(|p| p.is_file())
            })
            .unwrap();
        Self { root, script, node }
    }

    fn cursor(&self, runtime: &AgentRuntimeSupervisor) {
        let config = CursorSdkConfig {
            adapter_id: "cursor".into(),
            node: self.node.clone(),
            script: self.script.clone(),
            mcp_host_script: None,
        };
        runtime
            .prepare_cursor_sdk_at_generation("cursor", 0, config)
            .unwrap();
    }

    fn acp(&self, runtime: &AgentRuntimeSupervisor) {
        let mut config = direct_acp_launch_config(
            "opencode",
            "route",
            AcpProviderId::OpenCode,
            Some(&self.node),
            &self.script,
            &self.script,
        );
        config.program = self.node.clone();
        config.args = vec![self.script.clone().into_os_string()];
        let host = Arc::new(AcpHost::start_owned(config, runtime.owners.clone()).unwrap());
        runtime.acp.lock().unwrap().insert("opencode".into(), host);
    }

    fn log(&self, name: &str) -> Vec<Value> {
        let raw = std::fs::read_to_string(self.root.path().join(format!("{name}.log")))
            .unwrap_or_default();
        eprintln!("{name} native calls\n{raw}");
        raw.lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect()
    }
}

#[test]
fn three_active_drivers_share_one_supervisor_without_cross_delivery() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let fixtures = Native::new();
    fixtures.acp(runtime);
    fixtures.cursor(runtime);
    let first = runtime.prepared_driver("cursor").unwrap().unwrap();
    fixtures.cursor(runtime);
    assert!(Arc::ptr_eq(
        &first,
        &runtime.prepared_driver("cursor").unwrap().unwrap()
    ));
    let cwd = fixtures.root.path();
    let cases = [
        (
            "opencode",
            "acp-local",
            "acp-agent",
            PERMISSION,
            AgentHistoryReadMode::FullReplay,
        ),
        (
            "cursor",
            "cursor-local",
            "cursor-agent",
            AgentPermissionMode::FullAccess,
            AgentHistoryReadMode::ResumeOnly,
        ),
        (
            ADAPTER,
            SESSION,
            NATIVE,
            PERMISSION,
            AgentHistoryReadMode::FullReplay,
        ),
    ];
    for (adapter, local, native, permission_mode, _) in cases {
        let mut opened = Vec::new();
        let mut dispatched = 0;
        let output = runtime
            .run_turn_bound(
                local,
                adapter,
                AgentTurnRequest {
                    permission_mode,
                    ..request(cwd, local)
                },
                None,
                |id, _| {
                    opened.push(id.to_owned());
                    Ok(())
                },
                || {
                    dispatched += 1;
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
        eprintln!(
            "driver={adapter} session={local} native={opened:?} turn={:?} dispatched={dispatched} interrupted={}",
            output.provider_turn_id, output.interrupted
        );
        assert_eq!(opened, [native]);
        assert_eq!(output.provider_session_id.as_deref(), Some(native));
        assert_eq!(dispatched, 1);
    }
    for (adapter, local, native, permission, mode) in cases.into_iter().rev() {
        for (other, _, _, _, _) in cases {
            if adapter != other {
                assert!(
                    runtime
                        .history_read_mode(other, local, "", permission)
                        .is_err()
                );
            }
        }
        assert_eq!(
            runtime
                .history_read_mode(adapter, local, "", permission)
                .unwrap(),
            mode
        );
        let read = runtime
            .read_full_history(adapter, local, native, cwd, "", permission)
            .unwrap();
        assert!(matches!(
            (mode, read),
            (
                AgentHistoryReadMode::FullReplay,
                AgentHistoryReadResult::Replay(_)
            ) | (
                AgentHistoryReadMode::ResumeOnly,
                AgentHistoryReadResult::ResumeOnly
            )
        ));
    }
    for (_, local, _, _, _) in cases {
        for _ in 0..2 {
            controller.stop_session_runtime(local).unwrap();
        }
    }
    let cursor = fixtures.log("cursor");
    let acp = fixtures.log("acp");
    eprintln!("independent {:?}", probe.events.lock().unwrap());
    for (log, method, input) in [
        (&cursor, "send", "cursor-local"),
        (&acp, "session/prompt", "acp-local"),
    ] {
        let inputs = log
            .iter()
            .filter(|v| v["method"] == method)
            .map(|v| v["input"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(inputs, [input]);
    }
    assert_eq!(
        cursor.iter().filter(|v| v["method"] == "release").count(),
        1
    );
    assert_eq!(
        acp.iter().filter(|v| v["method"] == "session/load").count(),
        1
    );
    assert_eq!(
        *probe.events.lock().unwrap(),
        [
            "open local-session",
            "send \"local-session\"",
            "history remote-session",
            "close local-session"
        ]
    );
}

#[test]
fn replacing_cursor_at_identity_checkpoint_never_writes_the_old_input() {
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    fixture.cursor(runtime);
    let result = runtime.run_turn_bound(
        SESSION,
        "cursor",
        AgentTurnRequest {
            permission_mode: AgentPermissionMode::FullAccess,
            ..request(fixture.root.path(), "stale")
        },
        None,
        |_, _| {
            runtime.sdk.lock().unwrap().remove("cursor");
            fixture.cursor(runtime);
            Ok(())
        },
        || Ok(()),
        |_, _| {},
    );
    let log = fixture.log("cursor");
    eprintln!("replacement success={}", result.is_ok());
    assert!(!log.iter().any(|v| v["method"] == "send"));
    assert!(result.is_err() || result.unwrap().interrupted);
}

// Both protocols do additional work after the durable identity checkpoint.
// Reopen admission inside that work, before either transport can take stdin.
struct ExitOnMaterial<'a> {
    controller: &'a SessionController,
    cursor: bool,
    checked: &'a AtomicBool,
}

impl ExitOnMaterial<'_> {
    fn revoke(&self) {
        assert!(!self.checked.swap(true, Ordering::SeqCst));
        self.controller.begin_exit().unwrap();
        self.controller.resume_connection_admission();
    }
}

impl AcpPrompt for ExitOnMaterial<'_> {
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        if !self.cursor {
            self.revoke();
        }
        "stale".text_blocks()
    }

    fn output_schema(&self) -> Option<&Value> {
        if self.cursor {
            self.revoke();
        }
        None
    }
}

#[test]
fn resumed_admission_rejects_prepared_input_but_accepts_a_fresh_acquisition() {
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    fixture.acp(runtime);
    fixture.cursor(runtime);
    let cwd = fixture.root.path();
    for (driver, session, native, permission_mode, log, method) in [
        (
            "cursor",
            "cursor-local",
            "cursor-agent",
            AgentPermissionMode::FullAccess,
            "cursor",
            "send",
        ),
        (
            "opencode",
            "acp-local",
            "acp-agent",
            PERMISSION,
            "acp",
            "session/prompt",
        ),
    ] {
        let checked = AtomicBool::new(false);
        let prompt = ExitOnMaterial {
            controller: &controller,
            cursor: driver == "cursor",
            checked: &checked,
        };
        let output = runtime.run_turn_bound(
            session,
            driver,
            AgentTurnRequest {
                permission_mode,
                ..request(cwd, prompt)
            },
            None,
            |id, _| {
                assert_eq!(id, native);
                assert!(!checked.load(Ordering::SeqCst));
                Ok(())
            },
            || panic!("stale dispatch"),
            |_, _| {},
        );
        assert!(checked.load(Ordering::SeqCst));
        assert!(!output.unwrap_err().outcome_unknown);
        let output = runtime
            .run_turn(
                session,
                driver,
                AgentTurnRequest {
                    permission_mode,
                    provider_session_id: Some(native),
                    ..request(cwd, "fresh")
                },
                || Ok(()),
                |_| {},
            )
            .unwrap();
        assert_eq!(output.provider_session_id.as_deref(), Some(native));
        controller.stop_session_runtime(session).unwrap();
        let calls = fixture.log(log);
        let inputs = calls
            .iter()
            .filter(|v| v["method"] == method)
            .map(|v| v["input"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(inputs, ["fresh"]);
    }
}

#[test]
fn unbound_release_distinguishes_conflict_lookup_failure_and_absence() {
    for closed in [false, true] {
        let (controller, probe) = setup();
        let runtime = &controller.runtime;
        let other = Arc::new(Probe::default());
        runtime
            .drivers
            .lock()
            .unwrap()
            .publish("other".into(), other.clone())
            .unwrap();
        runtime.release_driver(SESSION, closed).unwrap();
        for owner in [&probe, &other] {
            owner.open.store(true, Ordering::SeqCst);
        }
        let conflict = runtime.release_driver(SESSION, closed).unwrap_err();
        assert!(conflict.as_error().to_string().contains("Ambiguous"));
        other.lookup_fails.store(true, Ordering::SeqCst);
        let failed = runtime.release_driver(SESSION, closed).unwrap_err();
        assert!(
            failed
                .as_error()
                .to_string()
                .contains("ownership unavailable")
        );
        for owner in [&probe, &other] {
            assert!(owner.events.lock().unwrap().is_empty());
        }
        other.lookup_fails.store(false, Ordering::SeqCst);
        other.open.store(false, Ordering::SeqCst);
        runtime.release_driver(SESSION, closed).unwrap();
        runtime.release_driver(SESSION, closed).unwrap();
        let expected = if closed {
            vec!["close local-session"]
        } else {
            vec!["native", "close local-session"]
        };
        assert_eq!(*probe.events.lock().unwrap(), expected);
        assert!(other.events.lock().unwrap().is_empty());
    }
}

#[test]
fn original_cleanup_survives_invalidation_and_cannot_be_transferred() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let cwd = Path::new("/workspace");
    runtime
        .run_turn(
            SESSION,
            ADAPTER,
            request(cwd, "original"),
            || Ok(()),
            |_| {},
        )
        .unwrap();
    probe.release_fails.store(true, Ordering::SeqCst);
    assert!(runtime.release_driver(SESSION, false).is_err());
    let old = Arc::downgrade(&probe);
    drop(probe);
    runtime.invalidate(ADAPTER, || {});
    let retired = runtime.prepared_driver(ADAPTER).unwrap().is_none();
    let retained = old.upgrade();
    eprintln!(
        "P06 invalidation retired={retired} cleanup retained={}",
        retained.is_some()
    );
    assert!(retired);
    let original = retained.unwrap();
    let next = Arc::new(Probe::default());
    runtime
        .drivers
        .lock()
        .unwrap()
        .publish(ADAPTER.into(), next.clone())
        .unwrap();
    assert!(
        runtime
            .run_turn(SESSION, ADAPTER, request(cwd, "blocked"), || Ok(()), |_| {})
            .is_err()
    );
    original.release_fails.store(false, Ordering::SeqCst);
    runtime.release_driver(SESSION, false).unwrap();
    assert_eq!(
        *original.events.lock().unwrap(),
        [
            "open local-session",
            "send \"original\"",
            "refused",
            "native",
            "close local-session"
        ]
    );
    assert!(next.events.lock().unwrap().is_empty());
    runtime
        .run_turn(SESSION, ADAPTER, request(cwd, "next"), || Ok(()), |_| {})
        .unwrap();
    runtime.release_driver(SESSION, true).unwrap();
    assert_eq!(
        *next.events.lock().unwrap(),
        ["open local-session", "send \"next\"", "close local-session"]
    );
}

#[test]
fn expired_owner_and_empty_cleanup_do_not_report_native_release() {
    let (controller, next) = setup();
    let runtime = &controller.runtime;
    let old: Driver = Arc::new(Probe::default());
    runtime
        .bindings
        .lock()
        .unwrap()
        .insert(SESSION.into(), Binding::new(ADAPTER, &old));
    drop(old);
    next.open.store(true, Ordering::SeqCst);
    assert!(runtime.acquire_driver(ADAPTER, SESSION, true).is_err());
    assert!(!runtime.drop_session(SESSION));
    assert!(next.events.lock().unwrap().is_empty());
    assert!(runtime.drop_session(SESSION));
    runtime.register_history_session(SESSION).unwrap();
    assert!(!runtime.drop_session(SESSION));
    assert_eq!(
        *next.events.lock().unwrap(),
        ["native", "close local-session"]
    );
}

#[test]
fn prior_group_completion_cannot_release_a_new_session_on_the_same_driver() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let ids = [SESSION.to_owned()];
    let send = |input| {
        runtime
            .run_turn(
                SESSION,
                ADAPTER,
                request(Path::new("/workspace"), input),
                || Ok(()),
                |_| {},
            )
            .unwrap()
    };
    send("old");
    assert!(runtime.owned_session_ids().unwrap().contains(&ids[0]));
    let previous = controller
        .prepare_session_closing(&ids, &ids, None)
        .unwrap();
    let complete = || {
        controller
            .close_session_runtimes(
                &ids,
                Some(&previous),
                Instant::now() + Duration::from_secs(2),
                None,
            )
            .unwrap()
    };
    assert!(complete().remaining.is_empty());
    send("new");
    assert!(complete().remaining.is_empty());
    eprintln!(
        "P06 repeated close events={:?}",
        probe.events.lock().unwrap()
    );
    assert!(probe.owns(SESSION).unwrap());
    assert_eq!(
        probe
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|op| op.starts_with("close "))
            .count(),
        1
    );
    controller.stop_session_runtime(SESSION).unwrap();
}

#[test]
fn stale_group_and_force_observations_cannot_release_a_new_driver() {
    for force in [false, true] {
        let (controller, probe) = setup();
        let runtime = &controller.runtime;
        let fixture = Native::new();
        fixture.acp(runtime);
        let cwd = fixture.root.path();
        let ids = [SESSION.to_owned()];
        runtime
            .run_turn(SESSION, "opencode", request(cwd, "old"), || Ok(()), |_| {})
            .unwrap();
        let before = controller.prepare_session_closing(&ids, &[], None).unwrap();
        assert!(!before.remaining.is_empty());
        let deadline = || Instant::now() + Duration::from_secs(3);
        let closed = controller
            .close_session_runtimes(&ids, Some(&before), deadline(), None)
            .unwrap();
        assert!(closed.remaining.is_empty());
        runtime
            .run_turn(
                SESSION,
                ADAPTER,
                request(cwd, "replacement"),
                || Ok(()),
                |_| {},
            )
            .unwrap();
        if force {
            controller
                .force_session_runtimes(&before.remaining, Some(&before), deadline(), None)
                .unwrap();
        } else {
            controller
                .close_session_runtimes(&ids, Some(&before), deadline(), None)
                .unwrap();
        }
        eprintln!(
            "P06 prior process={} force={force} replacement events={:?}",
            before.remaining[0].instance_id,
            probe.events.lock().unwrap()
        );
        assert!(probe.owns(SESSION).unwrap());
        controller.stop_session_runtime(SESSION).unwrap();
    }
}

mod coexistence;

// Mirrors the two steps used by acceptance and workspace recovery: prepare
// synchronously, then hand the captured observation to a close worker.
#[test]
fn a_late_worker_cannot_consume_the_next_prepared_group() {
    let (controller, probe) = setup();
    let runtime = &controller.runtime;
    let ids = [SESSION.to_owned()];
    let send = |input| {
        runtime
            .run_turn(
                SESSION,
                ADAPTER,
                request(Path::new("/workspace"), input),
                || Ok(()),
                |_| {},
            )
            .unwrap()
    };
    let close = |receipt| {
        controller.close_session_runtimes(
            &ids,
            Some(receipt),
            Instant::now() + Duration::from_secs(2),
            None,
        )
    };
    send("old");
    let prior = controller
        .prepare_session_closing(&ids, &ids, None)
        .unwrap();
    assert!(close(&prior).unwrap().remaining.is_empty());
    send("replacement");
    let current = controller
        .prepare_session_closing(&ids, &ids, None)
        .unwrap();
    let late = close(&prior);
    eprintln!(
        "P06 late worker old={prior:?} current={current:?} result={late:?} calls={:?}",
        probe.events.lock().unwrap()
    );
    assert!(
        probe.owns(SESSION).unwrap(),
        "a stale close must leave the new owner for its own worker"
    );
    assert!(close(&current).unwrap().remaining.is_empty());
    assert_eq!(
        probe
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event.starts_with("close "))
            .count(),
        2
    );
}

#[test]
fn disconnected_cursor_is_retired_without_replaying_uncertain_input() {
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    let source = std::fs::read_to_string(&fixture.script).unwrap().replace(
        "if(input!=='hold-cursor')",
        "if(input==='disconnect')process.exit(0); if(input!=='hold-cursor')",
    );
    std::fs::write(&fixture.script, source).unwrap();
    fixture.cursor(runtime);
    let run = |session: &str, input: &str, native| {
        runtime.run_turn(
            session,
            "cursor",
            AgentTurnRequest {
                permission_mode: AgentPermissionMode::FullAccess,
                provider_session_id: native,
                ..request(fixture.root.path(), input)
            },
            || Ok(()),
            |_| {},
        )
    };
    let failure = run(SESSION, "disconnect", None).unwrap_err();
    assert!(failure.outcome_unknown);
    let old = runtime.sdk_host("cursor").unwrap().unwrap();
    assert!(!old.is_initialized());
    let prepared = runtime.prepare_cursor_sdk_at_generation(
        "cursor",
        0,
        CursorSdkConfig {
            adapter_id: "cursor".into(),
            node: fixture.node.clone(),
            script: fixture.script.clone(),
            mcp_host_script: None,
        },
    );
    let cleanup = controller.stop_session_runtime(SESSION);
    eprintln!(
        "P06 bridge disconnected prepare={:?} cleanup={cleanup:?}",
        prepared.as_ref().err()
    );
    prepared.unwrap();
    assert!(!Arc::ptr_eq(
        &old,
        &runtime.sdk_host("cursor").unwrap().unwrap()
    ));
    run("other", "new-session", None).unwrap();
    cleanup.unwrap();
    assert!(old.owned_session_ids().unwrap().is_empty());
    run(SESSION, "explicit-resume", Some("cursor-agent")).unwrap();
    for session in [SESSION, "other"] {
        controller.stop_session_runtime(session).unwrap();
    }
    let calls = fixture.log("cursor");
    let sent = calls
        .iter()
        .filter(|v| v["method"] == "send")
        .map(|v| v["input"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(sent, ["disconnect", "new-session", "explicit-resume"]);
    assert!(calls.iter().any(|v| v["method"] == "agent"
        && v["agentId"] == "cursor-agent"
        && v["sessionId"] == SESSION));
}

#[test]
fn group_release_retry_prepares_a_fresh_handoff_from_saved_facts() {
    let (controller, probe) = setup();
    let ids = [SESSION.to_owned()];
    controller
        .runtime
        .run_turn(
            SESSION,
            ADAPTER,
            request(Path::new("/workspace"), "old"),
            || Ok(()),
            |_| {},
        )
        .unwrap();
    let close = |receipt| {
        controller.close_session_runtimes(
            &ids,
            Some(receipt),
            Instant::now() + Duration::from_secs(2),
            None,
        )
    };
    let first = controller
        .prepare_session_closing(&ids, &ids, None)
        .unwrap();
    let recorded = first.as_ref().clone();
    probe.release_fails.store(true, Ordering::SeqCst);
    assert!(close(&first).is_err());
    assert!(probe.owns(SESSION).unwrap());
    probe.release_fails.store(false, Ordering::SeqCst);
    let retry = controller
        .prepare_session_closing(&ids, &ids, Some(&recorded))
        .unwrap();
    assert!(close(&first).unwrap().remaining.is_empty());
    assert!(probe.owns(SESSION).unwrap());
    assert!(close(&retry).unwrap().remaining.is_empty());
    assert!(close(&retry).unwrap().remaining.is_empty());
    assert!(!probe.owns(SESSION).unwrap());
    assert_eq!(
        *probe.events.lock().unwrap(),
        [
            "open local-session",
            "send \"old\"",
            "refused",
            "close local-session"
        ]
    );
}

mod repair_handoff;

#[cfg(unix)]
mod preparation_handoff;
