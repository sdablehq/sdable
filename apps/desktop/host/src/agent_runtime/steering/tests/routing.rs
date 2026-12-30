#![cfg(test)]

use super::*;
use std::fs;

const PEER: &str = r#"
import {createInterface} from 'node:readline';
import {appendFileSync, existsSync, watch, writeFileSync} from 'node:fs';
const send = value => process.stdout.write(JSON.stringify({jsonrpc:'2.0', ...value})+'\n');
const options = currentValue => [{id:'mode', category:'mode',type:'select',currentValue,
  options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
let active, deferred;
createInterface({input:process.stdin}).on('line', line => {
  const {id,method,params} = JSON.parse(line);
  const sessionId = params?.sessionId;
  appendFileSync('wire',JSON.stringify({pid:process.pid,id,method,sessionId,input:params?.prompt?.[0]?.text})+'\n');
  if(method==='initialize') {
    const reply = {id,result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'test'},
      _meta:{steering:{supported:!existsSync('disabled')}},agentCapabilities:{sessionCapabilities:{close:{}}}}};
    if (!process.env.SDABLE_TEST_DELAY_PROBE) return send(reply);
    const gate = watch('gate', () => {
      if(!existsSync('gate/release')) return;
      gate.close();
      send(reply);
    });
    writeFileSync('waiting',String(process.pid));
  }
  else if(method==='session/new') send({id,result:{sessionId:'native',configOptions:options('plan')}});
  else if(method==='session/set_config_option') send({id,result:{configOptions:options(params.value)}});
  else if(method==='session/prompt') {
    if(params.prompt[0].text==='reject') return send({id,error:{code:-32000,message:'refused marker'}});
    if(params.prompt[0].text==='disconnect') return process.exit(0);
    active=id;
    send({method:'session/update',params:{sessionId,update:{messageId:'a',sessionUpdate:'agent_message_chunk',content:{type:'text',text:'working'}}}});
  } else if(method==='session/cancel') send({id:active,result:{stopReason:'cancelled'}});
  else if(method==='_session/steering') {
    const text = params.prompt[0].text;
    if(text==='live') {
      send({id,result:{outcome:'injected'}});
      send({method:'session/update',params:{sessionId,update:{messageId:'b',sessionUpdate:'agent_message_chunk',content:{type:'text',text:'consumed'}}}});
    } else if(text==='deferred') {
      deferred=id;
      send({id:active,result:{stopReason:'end_turn'}});
    } else if(text==='fresh') {
      send({id:deferred,result:{outcome:'promptRequired',reason:'noRunningTurn'}});
      send({id,result:{outcome:'injected'}});
    } else send({id,result:{outcome:'promptRequired',reason:'noRunningTurn'}});
  } else if(method==='_test/advance') {
    send({method:'session/update',params:{sessionId,update:{messageId:'b',sessionUpdate:'agent_message_chunk',content:{type:'text',text:'new output'}}}});
    send({id,result:{}});
  }
  else if(id!==undefined) send({id,result:{}});
});
setTimeout(()=>process.exit(1),15000).unref();
"#;

struct Paused {
    entered: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}
impl AcpPrompt for Paused {
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        self.entered.send(()).unwrap();
        self.resume.recv_timeout(Duration::from_secs(5)).unwrap();
        "additional".text_blocks()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Turn,
    Host,
    Cancel,
    DropGuard,
    Close,
    Capability,
}

fn request<'a>(cwd: &'a Path, prompt: &'a str, cancel: mpsc::Receiver<()>) -> AgentTurnRequest<'a> {
    AgentTurnRequest {
        cwd,
        prompt,
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: None,
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel,
        dynamic_tools: &[],
    }
}

fn start(
    controller: &Arc<SessionController>,
    id: &SessionId,
    cwd: &Path,
    prompt: &'static str,
) -> (mpsc::Sender<()>, thread::JoinHandle<AgentTurnOutput>) {
    let (ready, wait) = mpsc::channel();
    let (stop, cancel) = mpsc::channel();
    let controller = controller.clone();
    let id = id.clone();
    let cwd = cwd.to_path_buf();
    let worker = thread::spawn(move || {
        let request = request(&cwd, prompt, cancel);
        controller
            .runtime
            .run_turn(
                id.as_str(),
                "opencode",
                request,
                || Ok(()),
                |snapshot| {
                    if snapshot.assistant_text() == "working" {
                        let _ = ready.send(());
                    }
                },
            )
            .unwrap()
    });
    wait.recv_timeout(Duration::from_secs(5)).unwrap();
    (stop, worker)
}

fn config(cwd: &Path) -> AcpLaunchConfig {
    let entry = cwd.join("peer.mjs");
    fs::write(&entry, PEER).unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "Test ACP",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &entry,
        &cwd.join("unused.mjs"),
    );
    config.program = PathBuf::from("node");
    config.args = vec![entry.into_os_string()];
    config
}

fn exercise(change: Change) {
    let (directory, controller, guard, id) = super::super::delivery_tests::fixture_for("opencode");
    let cwd = directory.path();
    let config = config(cwd);
    let install = || {
        let host = Arc::new(
            AcpHost::start_owned(config.clone(), controller.runtime.owners.clone()).unwrap(),
        );
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("opencode".into(), host.clone());
        host
    };
    let host = install();
    if change == Change::Capability {
        fs::write(cwd.join("disabled"), "").unwrap();
        let first = host
            .ensure_session_server("other", "", agents::AgentPermissionMode::RequestApproval)
            .unwrap();
        assert!(first.steering_transport_error.is_some());
        fs::remove_file(cwd.join("disabled")).unwrap();
    }
    let active = start(&controller, &id, cwd, "original");
    guard.mark_running().unwrap();
    let server = host.servers.lock().unwrap()[id.as_str()].clone();
    assert!(server.steering_transport_error.is_none());
    if change == Change::Capability {
        let busy = host.sessions.lock().unwrap();
        assert!(controller.steering_candidate(&id).unwrap().is_none());
        assert!(!controller.steering_projection(&id).unwrap().available);
        drop(busy);
        let projection = controller.steering_projection(&id).unwrap();
        let candidate = controller.steering_candidate(&id).unwrap().is_some();
        active.0.send(()).unwrap();
        assert!(active.1.join().unwrap().interrupted);
        eprintln!(
            "P06 ACP local={} instance={} native=native prior=false bound=true projection={projection:?} candidate={candidate}",
            id.as_str(),
            server.process.instance_id
        );
        assert!(projection.supported && projection.available && candidate);
        assert!(!controller.runtime.steering_supported("opencode").unwrap());
        return;
    }
    let (turn, handle) = controller.steering_candidate(&id).unwrap().unwrap();
    assert_eq!(&turn, guard.turn_id());
    let (entered, blocked) = mpsc::channel();
    let (proceed, resume) = mpsc::channel();
    let old = thread::spawn(move || handle.inject(Paused { entered, resume }, &[], &[]));
    blocked.recv_timeout(Duration::from_secs(5)).unwrap();
    let finish = |(stop, worker): (mpsc::Sender<()>, thread::JoinHandle<AgentTurnOutput>)| {
        stop.send(()).unwrap();
        let output = worker.join().unwrap();
        assert_eq!(output.provider_session_id.as_deref(), Some("native"));
        assert!(output.interrupted);
    };
    let active = match change {
        Change::Turn => {
            finish(active);
            let second = start(&controller, &id, cwd, "next");
            assert!(Arc::ptr_eq(
                &host.servers.lock().unwrap()[id.as_str()],
                &server
            ));
            Some(second)
        }
        Change::Host => {
            install();
            Some(active)
        }
        Change::Cancel => {
            controller.cancel_turn(id.as_str()).unwrap();
            Some(active)
        }
        Change::DropGuard => {
            drop(guard);
            Some(active)
        }
        Change::Close => {
            finish(active);
            host.close_session(id.as_str()).unwrap();
            None
        }
        Change::Capability => unreachable!(),
    };
    proceed.send(()).unwrap();
    let result = old.join().unwrap().map(|d| d.result);
    if let Some(active) = active {
        finish(active);
    }
    let wire = fs::read_to_string(cwd.join("wire")).unwrap();
    let calls = wire
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|v| {
            matches!(
                v["method"].as_str(),
                Some("session/prompt" | "_session/steering")
            )
        })
        .collect::<Vec<_>>();
    eprintln!(
        "P06 ACP local={} instance={} turn={} change={change:?} result={result:?} calls={calls:?}",
        id.as_str(),
        server.process.instance_id,
        turn.as_str()
    );
    assert_eq!(calls.len(), if change == Change::Turn { 2 } else { 1 });
    assert!(
        calls
            .iter()
            .all(|v| v["method"] == "session/prompt" && v["input"] != "additional")
    );
    assert!(!matches!(
        result,
        Ok(SteeringResult::Injected | SteeringResult::NoRunningTurn)
    ));
}

#[test]
fn previous_turn_cannot_write_to_next_turn_on_same_server() {
    exercise(Change::Turn)
}
#[test]
fn replaced_host_does_not_receive_prepared_input() {
    exercise(Change::Host)
}
#[test]
fn cancelled_turn_does_not_receive_prepared_input() {
    exercise(Change::Cancel)
}
#[test]
fn releasing_the_controller_turn_revokes_its_handle_before_the_worker_exits() {
    exercise(Change::DropGuard)
}
#[test]
fn closed_session_does_not_receive_prepared_input() {
    exercise(Change::Close)
}
#[test]
fn other_connection_cannot_hide_live_steering() {
    exercise(Change::Capability)
}

mod late_probe;
mod receipts;

#[test]
fn late_no_running_turn_receipt_cannot_release_the_following_turns_output_watch() {
    let (directory, controller, guard, id) = super::super::delivery_tests::fixture_for("opencode");
    let cwd = directory.path();
    let host =
        Arc::new(AcpHost::start_owned(config(cwd), controller.runtime.owners.clone()).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), host.clone());
    guard.mark_running().unwrap();
    let (_stop, first) = start(&controller, &id, cwd, "original");
    let server = host.servers.lock().unwrap()[id.as_str()].clone();
    let (_, old) = controller.steering_candidate(&id).unwrap().unwrap();
    let receipt = thread::spawn(move || old.inject("deferred", &[], &[]));
    assert!(!first.join().unwrap().interrupted);

    let (stop, next) = start(&controller, &id, cwd, "next");
    assert!(Arc::ptr_eq(
        &server,
        &host.servers.lock().unwrap()[id.as_str()]
    ));
    let (_, current) = controller.steering_candidate(&id).unwrap().unwrap();
    let delivery = thread::spawn(move || current.inject("fresh", &[], &[]));
    let prior = receipt.join().unwrap().unwrap();
    assert_eq!(prior.result, SteeringResult::NoRunningTurn);
    prior.release(false).unwrap();
    server
        .request("_test/advance", json!({"sessionId":"native"}))
        .unwrap();
    let result = delivery.join().unwrap();
    if let Ok(delivery) = result.as_ref() {
        assert_eq!(delivery.result, SteeringResult::Injected);
    }
    let result = result.and_then(|delivery| delivery.release(true));
    stop.send(()).unwrap();
    assert!(next.join().unwrap().interrupted);
    let wire = fs::read_to_string(cwd.join("wire")).unwrap();
    eprintln!(
        "P06 ACP late original receipt released, following delivery={result:?} calls={wire:?}"
    );
    assert_eq!(wire.matches("_session/steering").count(), 2);
    result.unwrap();
}

#[test]
fn prepared_handle_is_not_a_live_delivery_before_the_following_prompt_is_dispatched() {
    let (directory, controller, guard, id) = super::super::delivery_tests::fixture_for("opencode");
    let cwd = directory.path();
    let host =
        Arc::new(AcpHost::start_owned(config(cwd), controller.runtime.owners.clone()).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), host);
    guard.mark_running().unwrap();
    let (stop, first) = start(&controller, &id, cwd, "original");
    stop.send(()).unwrap();
    assert!(first.join().unwrap().interrupted);
    let (stop, cancelled) = mpsc::channel();
    let mut offered = None;
    let output = controller
        .runtime
        .run_turn_bound(
            id.as_str(),
            "opencode",
            request(cwd, "not sent", cancelled),
            None,
            |_, _| {
                offered = Some(controller.steering_candidate(&id)?.is_some());
                stop.send(()).unwrap();
                Ok(())
            },
            || panic!("cancelled before writing"),
            |_, _| panic!("no output"),
        )
        .unwrap();
    assert!(output.stopped_before_dispatch);
    assert_eq!(
        fs::read_to_string(cwd.join("wire"))
            .unwrap()
            .matches("session/prompt")
            .count(),
        1
    );
    assert_eq!(offered, Some(false));
}

#[test]
fn retiring_a_handle_waiting_for_the_acp_writer_is_a_known_non_delivery() {
    let (directory, controller, guard, id) = super::super::delivery_tests::fixture_for("opencode");
    let cwd = directory.path();
    let host =
        Arc::new(AcpHost::start_owned(config(cwd), controller.runtime.owners.clone()).unwrap());
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), host.clone());
    guard.mark_running().unwrap();
    let (stop, worker) = start(&controller, &id, cwd, "original");
    let server = host.servers.lock().unwrap()[id.as_str()].clone();
    let (_, handle) = controller.steering_candidate(&id).unwrap().unwrap();
    let lock = server.stdin.lock().unwrap();
    let delivery = thread::spawn(move || handle.inject("additional", &[], &[]));
    let deadline = Instant::now() + Duration::from_secs(5);
    while server.pending.lock().unwrap().len() < 2 {
        assert!(
            Instant::now() < deadline,
            "steering did not reach the transport"
        );
        thread::yield_now();
    }
    controller.runtime.acp.lock().unwrap().remove("opencode");
    drop(lock);
    let result = delivery.join().unwrap().unwrap();
    assert_eq!(result.result, SteeringResult::OriginalRunEnded);
    assert!(server.is_alive());
    stop.send(()).unwrap();
    assert!(worker.join().unwrap().interrupted);
    let wire = fs::read_to_string(cwd.join("wire")).unwrap();
    assert_eq!(wire.matches("session/prompt").count(), 1);
    assert!(!wire.contains("_session/steering"));
}
