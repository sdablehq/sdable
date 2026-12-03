#![cfg(test)]
use super::*;
use crate::response::{AppResponse, unwind};
use sdable_core::session_context::OutputLocale;
use std::{fs, panic::AssertUnwindSafe};

const TOOL: &str = "sdable_live_host_boundary";
const NORMAL_SESSION: &str = "codex-live-host-failures";
const LEAVING_SESSION: &str = "codex-live-host-caller-leaves";

struct LiveOwner {
    host: Arc<AcpHost>,
    cancel: Option<mpsc::Sender<()>>,
    release: Option<mpsc::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for LiveOwner {
    fn drop(&mut self) {
        if let Some(release) = &self.release {
            let _ = release.send(());
        }
        if let Some(cancel) = &self.cancel {
            let _ = cancel.send(());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        for session in [NORMAL_SESSION, LEAVING_SESSION] {
            let _ = self.host.stop_session_runtime(session);
            mcp_registry::clear(session);
        }
    }
}

fn command_result(mode: &str, missing: &Path) -> Result<Value, sdable_core::error::ScopedError> {
    unwind::sync(
        "liveResponseCommand",
        AssertUnwindSafe(|| {
            crate::command_error_scope!("agentToolFailed", {
                match mode {
                    "success" => Ok(json!({"mode":mode})),
                    "panic" => panic!("live Host command body panic"),
                    _ => fs::read(missing)
                        .map(|_| json!({}))
                        .map_err(ErrorInput::from),
                }
            })
        }),
    )
    .and_then(|result| result.map_err(|error| error.into_failure()))
}

fn observed_part_metadata(part: &sdable_core::session::SessionMessagePart) -> Value {
    json!({
        "id": part.id,
        "tool_name": part.tool_name,
        "kind": part.kind,
        "activityKind": part.activity_kind,
        "status": part.status,
        "toolKind": part.tool_data.as_ref().and_then(|data| data.kind),
    })
}

fn observe_leaving_turn(path: &Path, event: Value) -> Result<(), ErrorInput> {
    use std::io::Write;
    println!("Host failure live leaving observation: {event}");
    let mut bytes = serde_json::to_vec(&event).expect("minimal observation metadata");
    bytes.push(b'\n');
    let result = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(&bytes));
    result.map_err(|error| {
        let mut failure =
            sdable_core::error::ErrorScope::named("errorHandlingFailed").source(error);
        crate::runtime_log::host_diagnostics::record(&mut failure);
        failure.into()
    })
}

fn wait_for_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "real MCP tap did not signal {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn write_mcp_tap(root: &Path, bridge: &Path, diagnostics: &Path) -> PathBuf {
    let tap = root.join("observed-mcp-host.mjs");
    fs::write(
        root.join("tap-session.json"),
        json!(NORMAL_SESSION).to_string(),
    )
    .unwrap();
    let source = format!(
        r#"
import {{spawn}} from 'node:child_process';
import {{createServer,connect}} from 'node:net';
import {{createInterface}} from 'node:readline';
import {{appendFileSync,existsSync,readFileSync,writeFileSync,watch}} from 'node:fs';
import {{dirname}} from 'node:path';
const [endpoint,token]=process.argv.slice(2);
// Both fixture Sessions are sequential. Bind each actual sidecar at startup;
// the authenticated endpoint/token and forwarded requests are never persisted.
const session=JSON.parse(readFileSync({session},'utf8'));
const discoveryRequests=new Map();
function discovery(metadata) {{
  appendFileSync({discovery},JSON.stringify({{session,sidecarPid:process.pid,...metadata}})+'\n');
}}
discovery({{event:'sidecarStarted'}});
const [host,port]=endpoint.split(':');
const sockets=new Set();
const relay=createServer(downstream=>{{
  const upstream=connect({{host,port:Number(port)}});
  sockets.add(upstream);
  upstream.on('error',()=>downstream.destroy());
  downstream.on('error',()=>upstream.destroy());
  upstream.on('close',()=>{{sockets.delete(upstream);downstream.destroy();}});
  downstream.on('close',()=>upstream.destroy());
  downstream.pipe(upstream); upstream.pipe(downstream);
}});
await new Promise(resolve=>relay.listen(0,'127.0.0.1',resolve));
const child=spawn(process.execPath,[{bridge},'127.0.0.1:'+relay.address().port,token],
  {{stdio:['pipe','pipe','inherit']}});
createInterface({{input:process.stdin}}).on('line',line=>{{
  let request; try {{request=JSON.parse(line);}} catch {{}}
  if(request && ['initialize','tools/list'].includes(request.method) && request.id!==undefined) {{
    discoveryRequests.set(request.id,request.method);
    discovery({{event:'discoveryRequested',method:request.method}});
  }}
  child.stdin.write(line+'\n');
}}).on('close',()=>child.stdin.end());
child.stdin.on('error',()=>{{}});
createInterface({{input:child.stdout}}).on('line',line=>{{
  let value; try {{value=JSON.parse(line);}} catch {{process.stdout.write(line+'\n');return;}}
  const method=discoveryRequests.get(value.id);
  if(method) {{
    discoveryRequests.delete(value.id);
    const succeeded=value.error===undefined && value.result!==undefined;
    const metadata={{event:'discoveryReturned',method,succeeded}};
    if(typeof value.error?.code==='number') metadata.errorCode=value.error.code;
    if(method==='tools/list' && succeeded) {{
      metadata.toolsPresent=Array.isArray(value.result?.tools);
      metadata.toolNames=Array.isArray(value.result?.tools)
        ? value.result.tools.map(tool=>tool?.name).filter(name=>typeof name==='string') : [];
    }}
    if(method==='initialize' && succeeded && typeof value.result?.protocolVersion==='string') {{
      metadata.protocolVersion=value.result.protocolVersion;
    }}
    discovery(metadata);
  }}
  const structured=value.result?.structuredContent;
  if(structured && typeof structured.message==='string' && typeof value.result.isError==='boolean') {{
    const data=structured.data;
    const diagnostic=value.result.isError && data && typeof data==='object' ? {{...data}} : data;
    if(value.result.isError && diagnostic) delete diagnostic.code;
    appendFileSync({responses},JSON.stringify({{
      isError:value.result.isError, code:value.result.isError ? data?.code : 0,
      errorId:data?.errorId??null,
      scenario:data?.scenario??null,
      context:data?.context??null,
      data:diagnostic??null
    }})+'\n');
  }}
  process.stdout.write(line+'\n');
}});
let disconnecting=false;
const disconnectNow=()=>{{
  if(!disconnecting && existsSync({disconnect})) {{
    disconnecting=true;
    changes.close();
    // Reset the actual authenticated connection, so delivery cannot succeed
    // after this caller leaves. The Host still owns its accepted handler.
    for(const socket of sockets) socket.resetAndDestroy();
    child.kill('SIGTERM');
  }}
}};
const changes=watch(dirname({disconnect}),disconnectNow);
disconnectNow();
child.on('exit',code=>{{
  discovery({{event:'sidecarExited',exitCode:code,
    pendingDiscoveryMethods:[...discoveryRequests.values()]}});
  changes.close();
  if(disconnecting) writeFileSync({disconnected},'real MCP client exited');
  relay.close();
  for(const socket of sockets) socket.destroy();
  process.exit(code??0);
}});
"#,
        bridge = json!(bridge),
        responses = json!(root.join("responses.jsonl")),
        disconnect = json!(root.join("disconnect")),
        disconnected = json!(root.join("disconnected")),
        session = json!(root.join("tap-session.json")),
        discovery = json!(diagnostics.join("mcp-discovery.jsonl")),
    );
    fs::write(&tap, source).unwrap();
    tap
}

fn live_diagnostics_root(root: &Path) -> PathBuf {
    if let Some(path) = std::env::var_os("SDABLE_HOST_FAILURE_LIVE_EVIDENCE") {
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir().unwrap().join(path)
        };
        let parent = path.parent().expect("evidence file parent");
        fs::create_dir_all(parent).unwrap();
        let parent = fs::canonicalize(parent).unwrap();
        assert!(
            !parent.starts_with(fs::canonicalize(root).unwrap()),
            "live diagnostics must be outside the disposable test fixture directory"
        );
        let prefix = format!(
            "{}.diagnostics-",
            path.file_name()
                .expect("evidence file name")
                .to_string_lossy()
        );
        let directory = tempfile::Builder::new()
            .prefix(&prefix)
            .tempdir_in(parent)
            .unwrap()
            .keep();
        println!("Host failure live diagnostics: {}", directory.display());
        directory
    } else {
        root.join("diagnostics")
    }
}

#[test]
#[ignore = "requires installed Codex ACP, credentials and network; run alone for Host diagnostics"]
fn codex_host_command_failures_keep_identity_and_settle_after_client_leaves() {
    let connector =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("installed connector"));
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("installed Codex CLI"));
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(connector.is_file() && executable.is_file() && bridge.is_file());
    let root = tempfile::tempdir().unwrap();
    let diagnostics_root = live_diagnostics_root(root.path());
    crate::runtime_log::host_diagnostics::install(diagnostics_root.clone(), "host-failure-live")
        .unwrap();
    let tap = write_mcp_tap(root.path(), &bridge, &diagnostics_root);
    let processes = Arc::new(AcpProcessOwners::default());
    let host = Arc::new(
        AcpHost::start_owned(
            codex_acp_launch_config(&node, &connector, &executable, &tap, None),
            processes.clone(),
        )
        .unwrap(),
    );
    let mut owner = LiveOwner {
        host: host.clone(),
        cancel: None,
        release: None,
        worker: None,
    };
    let observed = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let handler_observed = observed.clone();
    let missing = root.path().join("not-created-by-this-test");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    let (settled_tx, settled_rx) = mpsc::channel();
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::unknown(), name:agents::ToolName::test(TOOL),
        description:"Exercise the Host command boundary once per requested mode. Failures have unknown outcome: never retry them.".into(),
        input_schema:json!({"type":"object","additionalProperties":false,"required":["mode"],"properties":{"mode":{"type":"string","enum":["success","error","panic","leave"]}}}),
        action_execution_id:None,
        handler: agents::tool_handler(move |arguments| {
            let mode = arguments["mode"].as_str().ok_or("mode missing")?;
            if mode == "leave" {
                entered_tx.send(()).map_err(ErrorInput::source)?;
                release_rx.lock().unwrap().recv_timeout(Duration::from_secs(30)).map_err(ErrorInput::source)?;
            }
            let result = command_result(mode, &missing);
            let response = serde_json::to_value(AppResponse::from_result(OutputLocale::EnUs, result.clone())).unwrap();
            handler_observed.lock().unwrap().push((mode.into(), response.clone()));
            if mode == "leave" { let _ = settled_tx.send(()); }
            result.map_err(ErrorInput::from)
        }),
    }];
    publish_turn_tools(NORMAL_SESSION, Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    owner.cancel = Some(cancel.clone());
    let (watchdog_done, watchdog_finished) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if watchdog_finished
            .recv_timeout(Duration::from_secs(180))
            .is_err()
        {
            let _ = cancel.send(());
        }
    });
    let output = host.run_turn(NORMAL_SESSION, AgentTurnRequest {
                                                                    image_offsets: &[],
        elicitation_handler: None,
        cwd:root.path(),
        prompt:"Call sdable_live_host_boundary in sequence with mode success, then error, then panic. Call each mode exactly once, wait for each result, and never retry a failure. Do not call any other tool. Then reply SDABLE_HOST_FAILURES_OBSERVED.",
        provider_title:Some("Host failure verification"),provider_session_id:None,fork_before_turn_id:None,
        permission_mode:agents::AgentPermissionMode::default(),permission_handler:None,writable_roots:&[],
        model:None,reasoning_effort:Some("low"),service_tier:None,images:&[],cancel:receiver,dynamic_tools:&tools,
    }, &mut || Ok(()), &mut |_| {});
    let _ = watchdog_done.send(());
    watchdog.join().unwrap();
    let output = output.expect("real Codex ACP failure-observation turn");
    assert!(!output.interrupted);
    let calls = observed.lock().unwrap().clone();
    assert_eq!(
        calls
            .iter()
            .map(|(mode, _)| mode.as_str())
            .collect::<Vec<_>>(),
        vec!["success", "error", "panic"],
        "uncertain commands must not be replayed"
    );
    let wire = fs::read_to_string(root.path().join("responses.jsonl")).unwrap();
    let wire: Vec<Value> = wire
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        wire.len(),
        3,
        "all three responses must pass the real MCP stdio channel"
    );
    for ((mode, response), delivered) in calls.iter().zip(&wire) {
        assert_eq!(delivered["isError"], json!(mode != "success"));
        assert_eq!(delivered["code"], response["code"]);
        if mode != "success" {
            assert!(response["data"]["errorId"].as_str().is_some());
            assert_eq!(delivered["errorId"], response["data"]["errorId"]);
            let mut expected_diagnostic = response["data"].clone();
            expected_diagnostic["context"]["toolName"] = json!("sdable_live_host_boundary");
            assert_eq!(
                delivered["data"], expected_diagnostic,
                "real Agent transport retains the complete owned diagnostic and current tool context"
            );
            if mode == "error" {
                assert!(
                    response["data"]["sources"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|source| source["ioKind"] == "NotFound"
                            && source["rawOsError"].is_i64())
                );
            }
        }
    }
    assert_eq!(
        calls[2].1["data"]["context"]["executionOutcome"],
        "unconfirmed"
    );
    let part_metadata: Vec<Value> = output.parts.iter().map(observed_part_metadata).collect();
    println!("Host failure live ACP parts: {}", json!(part_metadata));
    let parts_path = diagnostics_root.join("acp-parts.json");
    fs::write(
        &parts_path,
        serde_json::to_vec_pretty(&part_metadata).unwrap(),
    )
    .unwrap();
    println!(
        "Host failure live ACP part metadata: {}",
        parts_path.display()
    );
    let tool_parts: Vec<_> = output
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::ToolCall
                && part.activity_kind
                    != Some(sdable_core::session::SessionActivityKind::ApprovalReview)
        })
        .collect();
    assert_eq!(
        tool_parts.len(),
        3,
        "only the requested real MCP tools may execute"
    );
    let acp_failure_count = tool_parts
        .iter()
        .filter(|part| part.status == SessionMessagePartStatus::Incomplete)
        .count();
    assert_eq!(
        acp_failure_count, 2,
        "MCP isError must become ACP failed tool facts"
    );
    let partial_path = diagnostics_root.join("structured-responses.json");
    let mut partial = json!({
        "provider":"codex", "stage":"structuredResponsesAsserted", "overallStatus":"incomplete",
        "hostProcessId":std::process::id(), "callerLeftStatus":"notExecuted",
        "observedCommands":calls.iter().map(|(mode,response)| json!({
            "mode":mode,"code":response["code"],"errorId":response["data"]["errorId"],"data":response["data"]
        })).collect::<Vec<_>>(),
        "mcpResponses":wire, "callCount":calls.len(), "acpFailureCount":acp_failure_count,
        "asserted":["sameCodeAndErrorId","completeDataEqual","nativeNotFoundAndRawOsError","threeCallsWithoutReplay"],
        "cleanupStatus":"notExecuted"
    });
    let save_partial =
        |receipt: &Value| fs::write(&partial_path, serde_json::to_vec_pretty(receipt).unwrap());
    save_partial(&partial).unwrap();
    let close = host.stop_session_runtime(NORMAL_SESSION);
    partial["cleanupStatus"] = json!(if close.is_ok() { "passed" } else { "failed" });
    if close.is_err() {
        partial["overallStatus"] = json!("failed");
    }
    let saved = save_partial(&partial);
    close.unwrap();
    saved.unwrap();
    mcp_registry::clear(NORMAL_SESSION);

    fs::write(
        root.path().join("tap-session.json"),
        json!(LEAVING_SESSION).to_string(),
    )
    .unwrap();
    publish_turn_tools(LEAVING_SESSION, Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    owner.cancel = Some(cancel.clone());
    owner.release = Some(release_tx.clone());
    let work_host = host.clone();
    let work_root = root.path().to_path_buf();
    let (output_tx, output_rx) = mpsc::channel();
    let observation_path = diagnostics_root.join("leaving-observation.jsonl");
    println!(
        "Host failure live leaving metadata: {}",
        observation_path.display()
    );
    let worker_observation = observation_path.clone();
    let observation_started = Instant::now();
    owner.worker = Some(thread::spawn(move || {
        observe_leaving_turn(&worker_observation, json!({"event":"started", "atMs":0}))
            .expect("persist leaving turn start");
        let result = work_host.run_turn(LEAVING_SESSION, AgentTurnRequest {
                                                                              image_offsets: &[],
            elicitation_handler: None,
            cwd:&work_root,
            prompt:"Call sdable_live_host_boundary exactly once with mode leave. Never retry it, even if transport fails. Do not use other tools.",
            provider_title:Some("Host caller departure verification"),provider_session_id:None,fork_before_turn_id:None,
            permission_mode:agents::AgentPermissionMode::default(),permission_handler:None,writable_roots:&[],
            model:None,reasoning_effort:Some("low"),service_tier:None,images:&[],cancel:receiver,dynamic_tools:&tools,
        }, &mut || {
            observe_leaving_turn(&worker_observation, json!({
                "event":"dispatched", "atMs":observation_started.elapsed().as_millis(),
            }))
        }, &mut |snapshot| {
            observe_leaving_turn(&worker_observation, json!({
                "event":"snapshot", "atMs":observation_started.elapsed().as_millis(),
                "contextPreparation":snapshot.context_preparation,
                "parts":snapshot.parts.iter().map(observed_part_metadata).collect::<Vec<_>>(),
            })).expect("persist leaving turn snapshot");
        });
        let returned = match &result {
            Ok(output) => json!({
                "event":"returned", "atMs":observation_started.elapsed().as_millis(),
                "ok":true, "interrupted":output.interrupted,
                "parts":output.parts.iter().map(observed_part_metadata).collect::<Vec<_>>(),
            }),
            Err(failure) => {
                let mut error = sdable_core::error::ErrorScope::named("agentTurnFailed")
                    .capture(failure.clone().into_error());
                crate::runtime_log::host_diagnostics::record(&mut error);
                json!({
                    "event":"returned", "atMs":observation_started.elapsed().as_millis(),
                    "ok":false, "outcomeUnknown":failure.outcome_unknown,
                    "code":error.code.get(), "errorId":error.error_id(),
                    "handlingErrorCount":failure.handling_errors.len(),
                })
            }
        };
        observe_leaving_turn(&worker_observation, returned).expect("persist leaving turn return");
        let _ = output_tx.send(result);
    }));
    let handler_deadline = Instant::now() + Duration::from_secs(120);
    let mut returned_without_handler = false;
    let entered = loop {
        let remaining = handler_deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break Err(mpsc::RecvTimeoutError::Timeout);
        }
        match entered_rx.recv_timeout(remaining.min(Duration::from_millis(25))) {
            Err(mpsc::RecvTimeoutError::Timeout)
                if owner
                    .worker
                    .as_ref()
                    .is_some_and(|worker| worker.is_finished()) =>
            {
                match entered_rx.try_recv() {
                    Ok(()) => break Ok(()),
                    Err(_) => {
                        returned_without_handler = true;
                        break Err(mpsc::RecvTimeoutError::Timeout);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            result => break result,
        }
    };
    if entered.is_err() {
        let calls = observed.lock().unwrap();
        let unsettled = processes.unsettled_count();
        if let Err(error) = &unsettled {
            let mut failure =
                sdable_core::error::ErrorScope::named("agentTurnFailed").capture(error.clone());
            crate::runtime_log::host_diagnostics::record(&mut failure);
        }
        let calls_by_mode: Vec<Value> = ["success", "error", "panic", "leave"]
            .iter()
            .map(|mode| json!({
                "mode":mode, "count":calls.iter().filter(|(observed_mode,_)| observed_mode.as_str() == *mode).count(),
            }))
            .collect();
        observe_leaving_turn(
            &observation_path,
            json!({
                "event":"handler_wait_failed", "atMs":observation_started.elapsed().as_millis(),
                "preconditionUnmet":returned_without_handler,
                "reason":if returned_without_handler {"turnReturnedWithoutHandler"} else {"handlerWaitFailed"},
                "workerFinished":owner.worker.as_ref().is_some_and(|worker| worker.is_finished()),
                "callsByMode": calls_by_mode,
                "unsettledProcessOwners":unsettled.as_ref().ok(),
                "ownerObservationFailed":unsettled.is_err(),
            }),
        )
        .expect("persist leaving turn wait failure");
    }
    entered.expect("real Agent entered accepted Host handler");
    drop(output_rx);
    fs::write(
        root.path().join("disconnect"),
        "disconnect actual MCP client",
    )
    .unwrap();
    wait_for_file(&root.path().join("disconnected"));
    assert!(
        settled_rx.try_recv().is_err(),
        "caller departure cannot settle blocked Host work"
    );
    let _ = cancel.send(());
    release_tx.send(()).unwrap();
    settled_rx.recv_timeout(Duration::from_secs(30)).unwrap();
    owner.worker.take().unwrap().join().unwrap();
    host.stop_session_runtime(LEAVING_SESSION).unwrap();
    mcp_registry::clear(LEAVING_SESSION);
    let unsettled_process_owners = processes.unsettled_count().unwrap();
    assert_eq!(
        unsettled_process_owners, 0,
        "all original ACP process/reader owners must retire"
    );
    let calls = observed.lock().unwrap();
    let caller_left_calls = calls.iter().filter(|(mode, _)| mode == "leave").count();
    assert_eq!(caller_left_calls, 1);
    let primary = &calls.last().unwrap().1["data"]["errorId"];
    let diagnostics = crate::runtime_log::host_diagnostics::read(None);
    assert!(diagnostics.error.is_none());
    let records: Vec<Value> = diagnostics
        .content
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let client_diagnostic = records
        .iter()
        .find(|record| {
            record["data"]["errorId"] == *primary
                && record["data"]["context"]["operation"] == "mcpClient"
        })
        .expect("original bridge must receive and diagnose the same result after caller leaves");
    if let Some(path) = std::env::var_os("SDABLE_HOST_FAILURE_LIVE_EVIDENCE") {
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir().unwrap().join(path)
        };
        let parent = path.parent().expect("evidence file parent");
        fs::create_dir_all(parent).unwrap();
        let parent = fs::canonicalize(parent).unwrap();
        assert!(
            !parent.starts_with(fs::canonicalize(root.path()).unwrap()),
            "live evidence must be outside the disposable test fixture directory"
        );
        let path = parent.join(path.file_name().expect("evidence file name"));
        let evidence = json!({
            "observedCommands": calls.iter().map(|(mode,response)| json!({
                "mode": mode,
                "code": response["code"],
                "errorId": response["data"]["errorId"],
                "data": response["data"],
            })).collect::<Vec<_>>(),
            "mcpResponses": wire.iter().map(|response| json!({
                "isError": response["isError"],
                "code": response["code"],
                "errorId": response["errorId"],
                "data": response["data"],
            })).collect::<Vec<_>>(),
            "acpParts": part_metadata,
            "acpToolFacts": {
                "total": tool_parts.len(),
                "failed": acp_failure_count,
            },
            "callerLeft": {
                "calls": caller_left_calls,
                "receivedBy": client_diagnostic["data"]["context"]["operation"],
                "code": client_diagnostic["code"],
                "errorId": client_diagnostic["data"]["errorId"],
                "data": client_diagnostic["data"],
            },
            "unsettledProcessOwners": unsettled_process_owners,
        });
        fs::write(&path, serde_json::to_vec_pretty(&evidence).unwrap()).unwrap();
        println!("Host failure live evidence: {}", path.display());
    }
    eprintln!(
        "PASS real Codex ACP: command success/Err/panic preserved MCP errorId and failed facts; departed caller did not replay or discard original owner settlement"
    );
}

#[path = "host_failure_live_tests/session_failure_recovery.rs"]
mod session_failure_recovery;
