use super::*;
use std::os::unix::fs::PermissionsExt;

const ACP: &str = "opencode";

#[test]
fn failed_same_launch_probe_keeps_the_idle_owner_for_explicit_resume() {
    exercise_preparation(false);
}

#[test]
fn replacing_the_launch_retires_the_borrowed_owner_before_explicit_resume() {
    exercise_preparation(true);
}

fn exercise_preparation(change_launch: bool) {
    let controller = SessionController::new();
    let runtime = &controller.runtime;
    let fixture = Native::new();
    let cwd = fixture.root.path();
    let source = std::fs::read_to_string(&fixture.script).unwrap().replace(
        "if(method==='initialize') reply(",
        "if(method==='initialize' && existsSync('reject')) send({id,error:{code:-32000,message:'fixture handshake rejected'}}); else if(method==='initialize') reply(",
    ).replace("instance:process.pid,", "instance:process.pid,program:process.argv[1],");
    let source = format!("#!/usr/bin/env node\nimport {{existsSync}} from 'node:fs';\n{source}");
    let original = &fixture.script;
    let alternate = cwd.join("alternate.mjs");
    for path in [original, &alternate] {
        std::fs::write(path, &source).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let prepare = |program: &Path| {
        controller.prepare_at_generation_with_intent(
            ACP,
            0,
            program,
            None,
            Some(&fixture.node),
            None,
            Some(original),
            None,
            PreparationIntent::Probe,
        )
    };
    let release_probe = |connection| {
        controller
            .release_probe_transport(ACP, connection, Instant::now() + Duration::from_secs(3))
            .unwrap()
    };
    let first = prepare(original).unwrap();
    let first_turn = runtime
        .run_turn(SESSION, ACP, request(cwd, "initial"), || Ok(()), |_| {})
        .unwrap();
    let native = first_turn.provider_session_id.as_deref().unwrap();
    assert_eq!(native, "acp-agent");
    assert!(release_probe(&first));
    let host = runtime.acp.lock().unwrap().get(ACP).unwrap().clone();
    let old = Arc::downgrade(&host);
    let process = host.servers.lock().unwrap()[SESSION].process.clone();
    let borrowed = change_launch.then_some(host);
    let program = if change_launch {
        &alternate
    } else {
        let reject = cwd.join("reject");
        std::fs::write(&reject, "").unwrap();
        let error = prepare(original).err().expect("probe handshake must fail");
        assert!(
            error
                .as_error()
                .to_string()
                .contains("fixture handshake rejected"),
            "{error:?}"
        );
        std::fs::remove_file(reject).unwrap();
        original
    };
    let prepared = prepare(program).unwrap();
    assert!(!controller.preparation_is_current(ACP, &first));
    assert!(controller.preparation_is_current(ACP, &prepared));
    assert!(release_probe(&prepared));
    let before = fixture.log("acp");
    assert_eq!(
        before
            .iter()
            .filter(|r| r["method"] == "session/prompt")
            .count(),
        1
    );
    let retained = old.upgrade().is_some();
    let result = runtime.run_turn_bound(
        SESSION,
        ACP,
        AgentTurnRequest {
            provider_session_id: Some(native),
            ..request(cwd, "resumed")
        },
        None,
        |id, path| {
            assert_eq!((id, path), (native, cwd));
            assert!(process.is_settled());
            Ok(())
        },
        || Ok(()),
        |_, _| {},
    );
    let log = fixture.log("acp");
    eprintln!(
        "changed_launch={change_launch} old_owner_retained={retained} resume={:?}",
        result.as_ref().err()
    );
    controller.stop_session_runtime(SESSION).unwrap();
    assert_eq!(result.unwrap().provider_session_id.as_deref(), Some(native));
    assert!(retained);
    if let Some(owner) = borrowed {
        assert!(!owner.owns(SESSION).unwrap());
    }
    assert!(old.upgrade().is_none());
    let calls = |method: &str| {
        log.iter()
            .filter(|r| r["method"] == method)
            .collect::<Vec<_>>()
    };
    let prompts = calls("session/prompt");
    assert_eq!(calls("session/new").len(), 1);
    assert_eq!(prompts.len(), 2);
    assert_eq!(prompts[0]["input"], "initial");
    assert_eq!(prompts[1]["input"], "resumed");
    assert_ne!(prompts[0]["instance"], prompts[1]["instance"]);
    assert!(
        prompts[1]["program"]
            .as_str()
            .unwrap()
            .ends_with(program.file_name().unwrap().to_str().unwrap())
    );
    for (method, index) in [("session/close", 0), ("session/load", 1)] {
        let events = calls(method);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["sessionId"], native);
        assert_eq!(events[0]["instance"], prompts[index]["instance"]);
    }
}

#[test]
fn late_failed_handshake_cannot_remove_a_same_generation_successor() {
    let controller = SessionController::new();
    let fixture = Native::new();
    let cwd = fixture.root.path();
    let old = cwd.join("blocked.mjs");
    let current = &fixture.script;
    let source = format!(
        "#!/usr/bin/env node\n{}",
        std::fs::read_to_string(current).unwrap()
    );
    std::fs::write(current, &source).unwrap();
    std::fs::write(
        &old,
        source
            .replace(
                "if(method==='initialize') reply(",
                r#"
if(method==='initialize'){
  appendFileSync('waiting','ready');
  const timer = setInterval(()=>{
    if(!existsSync('finish'))return;
    clearInterval(timer);
    appendFileSync('rejected','after-successor');
    send({id,error:{code:-32000,message:'late handshake rejected'}});
  },10);
  return;
}
if(method==='initialize') reply("#,
            )
            .replace(
                "import {appendFileSync}",
                "import {appendFileSync,existsSync}",
            ),
    )
    .unwrap();
    for program in [&old, current] {
        std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let prepare = |program: &Path| {
        controller.prepare_at_generation_with_intent(
            ACP,
            0,
            program,
            None,
            Some(&fixture.node),
            None,
            Some(current),
            None,
            PreparationIntent::Probe,
        )
    };
    // The first capability handshake is serialized per adapter. Establish
    // that profile before racing two subsequent probes.
    let initial = prepare(current).unwrap();
    assert!(
        controller
            .release_probe_transport(ACP, &initial, Instant::now() + Duration::from_secs(3))
            .unwrap()
    );
    let prepared = thread::scope(|scope| {
        let worker = scope.spawn(|| prepare(&old));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !cwd.join("waiting").exists() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        let prepared = prepare(current);
        assert!(!worker.is_finished());
        std::fs::write(cwd.join("finish"), "").unwrap();
        let failure = worker
            .join()
            .unwrap()
            .err()
            .expect("old handshake must be stale");
        assert!(
            failure
                .as_error()
                .to_string()
                .contains("preparation inputs or connection changed")
        );
        assert_eq!(
            std::fs::read_to_string(cwd.join("rejected")).unwrap(),
            "after-successor"
        );
        prepared.unwrap()
    });
    assert!(controller.preparation_is_current(ACP, &prepared));
    controller
        .runtime
        .run_turn(SESSION, ACP, request(cwd, "current"), || Ok(()), |_| {})
        .unwrap();
    let calls = fixture.log("acp");
    let prompts = calls
        .iter()
        .filter(|v| v["method"] == "session/prompt")
        .collect::<Vec<_>>();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0]["input"], "current");
    controller.stop_session_runtime(SESSION).unwrap();
    assert!(
        controller
            .release_probe_transport(ACP, &prepared, Instant::now() + Duration::from_secs(3))
            .unwrap()
    );
}
