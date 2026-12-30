#![cfg(test)]
use super::*;
use crate::agents::AgentPermissionMode;
use sdable_core::session::SessionMessagePartKind;
use std::sync::mpsc;

mod driver;

fn fixture_script(body: &str) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("cursor-bridge.mjs");
    let source = r#"import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const log=new URL('methods.log', import.meta.url).pathname;
const send=(value)=>process.stdout.write(JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line', line=>{
  let request; try { request=JSON.parse(line); } catch { return; }
  const id=request.id, method=request.method, session=request.params?.sessionId ?? 'session';
  appendFileSync(log, method+'\n');
  if(method==='initialize') send({id,result:{available:true,version:'test'}});
  else if(method==='agent') send({id,result:{agentId:'agent-1'}});
  else if(method==='send') {
    send({id,result:{accepted:true,runId:'run-1'}});
    __BODY__
  }
  else if(method==='cancel') { send({id,result:{acknowledged:true}}); send({event:'turn-cancelled',sessionId:session,runId:'run-1'}); }
  else if(method==='steer') send({id,result:{outcome:request.params.runId==='run-1'?'complete_delivered':'unknown',runId:'run-1',seq:2,offset:'offset-2'}});
  else if(method==='release') send({id,result:{}});
  else send({id,result:{}});
});
"#;
    std::fs::write(&script, source.replace("__BODY__", body)).unwrap();
    (root, script)
}

fn node_path() -> PathBuf {
    if let Some(node) = std::env::var_os("SDABLE_TEST_NODE") {
        return node.into();
    }
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join("node");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("node")
}

fn host(script: &Path) -> CursorSdkHost {
    CursorSdkHost::start(CursorSdkConfig {
        adapter_id: "cursor".into(),
        node: node_path(),
        script: script.to_path_buf(),
        mcp_host_script: None,
    })
    .unwrap()
}

fn request<'a>(cancel: mpsc::Receiver<()>) -> AgentTurnRequest<'a> {
    AgentTurnRequest {
        cwd: Path::new("/workspace"),
        prompt: "hello",
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: AgentPermissionMode::FullAccess,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: Some("composer-2"),
        reasoning_effort: Some("high"),
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel,
        dynamic_tools: &[],
    }
}

#[test]
#[ignore = "requires an authenticated packaged Cursor SDK, a selected model and network access"]
fn cursor_sdk_completes_a_real_turn() {
    let root = tempfile::tempdir().unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-cursor-sdk.mjs");
    let model = std::env::var("SDABLE_CURSOR_MODEL").expect("select an available Cursor SDK model");
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let turn = AgentTurnRequest {
        cwd: root.path(),
        prompt: "Do not use any tools. Reply with exactly SDABLE_CURSOR_SDK_OK and nothing else.",
        model: Some(&model),
        reasoning_effort: None,
        ..request(receiver)
    };
    let result = host.run_turn_bound(
        "cursor-live",
        turn,
        &mut |_, _| Ok(()),
        &mut || Ok(()),
        &mut |_, _| {},
    );
    host.release_all();
    let output = result.expect("Cursor SDK turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CURSOR_SDK_OK");
    assert!(output.provider_session_id.is_some_and(|id| !id.is_empty()));
    assert!(output.provider_turn_id.is_some_and(|id| !id.is_empty()));
}

#[test]
fn streamed_text_and_completion_become_one_provider_turn() {
    let (_root, script) = fixture_script(
        "setTimeout(()=>{send({event:'delta',sessionId:session,runId:'run-1',text:'SDK '});send({event:'delta',sessionId:session,runId:'run-1',text:'reply'});send({event:'turn-completed',sessionId:session,runId:'run-1',text:'SDK reply',durationMs:7});},10);",
    );
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let mut deltas = 0;
    let output = host
        .run_turn_bound(
            "session",
            request(receiver),
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |snapshot, update| {
                if update.content == AcpSessionUpdateEffect::NotSessionUpdate {
                    assert!(update.native_changed);
                    assert!(snapshot.parts.is_empty());
                    return;
                }
                deltas += 1;
                assert!(
                    snapshot
                        .parts
                        .iter()
                        .any(|part| part.kind == SessionMessagePartKind::Text)
                );
            },
        )
        .unwrap();
    assert_eq!(output.assistant_message, "SDK reply");
    assert_eq!(output.provider_turn_id.as_deref(), Some("run-1"));
    assert_eq!(output.provider_session_id.as_deref(), Some("agent-1"));
    assert_eq!(output.provider_duration_ms, Some(7));
    assert_eq!(output.provider_turns[0].duration_ms, Some(7));
    assert_eq!(output.provider_turns[0].started_at_ms, None);
    assert_eq!(output.provider_turns[0].completed_at_ms, None);
    assert!(deltas >= 2);
}

#[test]
fn terminal_failure_is_reported_as_a_known_failure() {
    let (_root, script) = fixture_script(
        "setTimeout(()=>{send({event:'turn-failed',sessionId:session,runId:'run-1',message:'cursor failed'});},10);",
    );
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let failure = host
        .run_turn_bound(
            "session",
            request(receiver),
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |_, _| {},
        )
        .unwrap_err();
    assert!(
        !failure.outcome_unknown,
        "a terminal response is a known failure"
    );
    assert!(failure.message.contains("cursor failed"));
}

#[test]
fn cancellation_waits_for_the_native_stop_and_marks_partial_output() {
    let (_root, script) = fixture_script(
        "setTimeout(()=>{send({event:'delta',sessionId:session,runId:'run-1',text:'partial'});},10);",
    );
    let host = host(&script);
    let (sender, receiver) = mpsc::channel();
    let output = host
        .run_turn_bound(
            "session",
            request(receiver),
            &mut |_, _| Ok(()),
            &mut || {
                sender.send(()).unwrap();
                Ok(())
            },
            &mut |_, _| {},
        )
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(output.assistant_message, "");
    assert!(
        output
            .parts
            .iter()
            .all(|part| part.status == SessionMessagePartStatus::Incomplete)
    );
}

#[test]
fn steering_delivery_is_reported_from_the_run_receipt() {
    let (_root, script) = fixture_script("");
    let host = host(&script);
    let (sender, receiver) = mpsc::channel();
    let output = host
        .run_turn_bound(
            "session",
            request(receiver),
            &mut |_, _| Ok(()),
            &mut || {
                assert_eq!(
                    host.steer("session", "appended".into(), "claim-1", "run-1", None)
                        .unwrap(),
                    CursorSteerOutcome::Delivered {
                        seq: 2,
                        offset: "offset-2".to_owned()
                    }
                );
                assert_eq!(
                    host.steer("session", "stale".into(), "claim-2", "other", None)
                        .unwrap(),
                    CursorSteerOutcome::NotDelivered
                );
                sender.send(()).unwrap();
                Ok(())
            },
            &mut |_, _| {},
        )
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(
        host.steer("session", "appended".into(), "claim-1", "run-1", None)
            .unwrap(),
        CursorSteerOutcome::NotDelivered
    );
}

#[test]
fn bridge_catalog_output_is_parsed_as_sdk_catalog() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("cursor-models.mjs");
    std::fs::write(
        &script,
        r#"process.stdout.write(JSON.stringify({models:[{
  id:"composer-2-fast",
  displayName:"Composer 2 Fast",
  description:"fixture",
  parameters:[
    {id:"effort",displayName:"Reasoning",values:[{value:"low"},{value:"high"}]},
    {id:"request-context",displayName:"Context",values:[{value:"large"}]},
    {id:"tier",displayName:"Speed",values:[{value:"standard"},{value:"fast"}]}
  ],
  variants:[{params:[{id:"effort",value:"high"},{id:"request-context",value:"large"},{id:"tier",value:"fast"}],displayName:"High fast",isDefault:true}]
}]})+"\n");"#,
    )
    .unwrap();
    let options = read_catalog(
        &node_path(),
        &script,
        root.path(),
        crate::agents::ModelDiscoveryBudget::default(),
    )
    .unwrap();
    assert_eq!(options.len(), 1);
    let model = &options[0];
    assert_eq!(model.id, "composer-2-fast");
    assert_eq!(model.name, "Composer 2 Fast");
    assert_eq!(model.supported_reasoning_efforts, vec!["low", "high"]);
    assert_eq!(model.default_reasoning_effort.as_deref(), Some("high"));
    assert_eq!(model.supported_service_tiers, vec!["standard", "fast"]);
    assert_eq!(model.default_service_tier.as_deref(), Some("fast"));
}

#[test]
fn unsupported_permission_is_rejected_before_the_sdk_receives_agent_or_send() {
    let (_root, script) = fixture_script("");
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let mut turn = request(receiver);
    turn.permission_mode = AgentPermissionMode::ApproveForMe;
    let failure = host
        .run_turn_bound(
            "session",
            turn,
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |_, _| {},
        )
        .unwrap_err();
    assert!(failure.message.contains("cannot execute permission mode"));
    let methods = std::fs::read_to_string(script.parent().unwrap().join("methods.log")).unwrap();
    assert!(!methods.contains("agent"));
    assert!(!methods.contains("send"));
}

#[test]
fn ordered_image_input_is_rejected_before_the_sdk_receives_agent_or_send() {
    let (_root, script) = fixture_script("");
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let images = vec!["data:image/png;base64,AA==".to_owned()];
    let offsets = vec![1usize];
    let mut turn = request(receiver);
    turn.images = &images;
    turn.image_offsets = &offsets;
    let failure = host
        .run_turn_bound(
            "session",
            turn,
            &mut |_, _| Ok(()),
            &mut || Ok(()),
            &mut |_, _| {},
        )
        .unwrap_err();
    assert!(failure.message.contains("ordered image positions"));
    let methods = std::fs::read_to_string(script.parent().unwrap().join("methods.log")).unwrap();
    assert!(!methods.contains("agent"));
    assert!(!methods.contains("send"));
}

#[test]
fn the_sidecar_models_output_is_parsed_by_the_host_catalog() {
    let root = tempfile::tempdir().unwrap();
    let sdk_root = root.path().join("fake-sdk");
    std::fs::create_dir_all(sdk_root.join("dist/esm")).unwrap();
    std::fs::write(
        sdk_root.join("package.json"),
        r#"{"name":"@cursor/sdk","version":"1.5.6","type":"module"}"#,
    )
    .unwrap();
    std::fs::write(
        sdk_root.join("dist/esm/index.js"),
        r#"export const Cursor = {
  models: { list: async () => [{
    id:"composer-2-fast",
    displayName:"Composer 2 Fast",
    parameters:[
      {id:"effort",displayName:"Reasoning",values:[{value:"low"},{value:"high"}]},
      {id:"tier",displayName:"Speed",values:[{value:"standard"},{value:"fast"}]}
    ],
    variants:[{params:[{id:"effort",value:"high"},{id:"tier",value:"fast"}],displayName:"High fast",isDefault:true}]
  }] }
};
export const Agent = {};
export class JsonlLocalAgentStore {}
"#,
    )
    .unwrap();
    let sidecar =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidecars/cursor-sdk/sdable-cursor-sdk.ts");
    let output = Command::new(node_path())
        .arg(&sidecar)
        .arg("models")
        .env("SDABLE_CURSOR_SDK_ROOT", &sdk_root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "sidecar models failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let options = parse_cursor_models(&value).unwrap();
    assert_eq!(options[0].id, "composer-2-fast");
    assert_eq!(options[0].name, "Composer 2 Fast");
    assert_eq!(options[0].supported_reasoning_efforts, vec!["low", "high"]);
    assert_eq!(options[0].default_reasoning_effort.as_deref(), Some("high"));
    assert_eq!(options[0].supported_service_tiers, vec!["standard", "fast"]);
}

#[test]
fn stop_while_opening_does_not_write_send() {
    let (root, script) = fixture_script("");
    let host = host(&script);
    let (stop, cancel) = mpsc::channel();
    let output = host
        .run_turn_bound(
            "stopped",
            request(cancel),
            &mut |_, _| {
                stop.send(()).unwrap();
                Ok(())
            },
            &mut || panic!("stopped before dispatch"),
            &mut |_, _| panic!("no stream"),
        )
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(output.provider_session_id.as_deref(), Some("agent-1"));
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
        "initialize\nagent\n"
    );
    assert!(host.pending.lock().unwrap().is_empty());
    assert!(host.events.lock().unwrap().is_empty());
}

#[test]
fn lost_or_incomplete_send_receipt_does_not_prove_rejection() {
    for response in [
        "process.exit(0);",
        "send({id,result:{accepted:true}});",
        "send({id,result:{accepted:true,runId:'  '}});",
        "send({id,error:null});",
        "send({id,result:{accepted:true,runId:'run-1'},error:null});",
        "send({id,result:{accepted:true,runId:'run-1'},error:{message:'ambiguous'}});",
        "send({id,error:{message:'agent.send network timeout'}});",
        "send({id,error:{message:'invalid flag',notSent:'true'}});",
        "send({id,error:{message:' ',notSent:true}});",
        "send({id,error:{notSent:true}});",
        "send({id,result:null,error:{message:'conflict',notSent:true}});",
        "send({id,result:{accepted:true,runId:'run-1'},error:{message:'conflict',notSent:true}});",
    ] {
        let (root, script) = fixture_script("");
        let original = std::fs::read_to_string(&script).unwrap();
        std::fs::write(
            &script,
            original.replace("send({id,result:{accepted:true,runId:'run-1'}});", response),
        )
        .unwrap();
        let host = host(&script);
        let (_sender, cancel) = mpsc::channel();
        let failure = host
            .run_turn_bound(
                "lost",
                request(cancel),
                &mut |_, _| Ok(()),
                &mut || panic!("no acceptance"),
                &mut |_, _| {},
            )
            .unwrap_err();
        assert!(failure.outcome_unknown);
        if response.contains("network timeout") {
            assert!(failure.message.contains("agent.send network timeout"));
        }
        assert!(host.events.lock().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(root.path().join("methods.log"))
                .unwrap()
                .lines()
                .filter(|method| *method == "send")
                .count(),
            1
        );
    }
}

#[test]
fn explicit_preflight_refusal_proves_send_was_not_attempted() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "send({id,result:{accepted:true,runId:'run-1'}});",
        "send({id,error:{message:'invalid input',notSent:true}});",
    );
    let host = host(&script);
    let (_, cancel) = mpsc::channel();
    let failure = host
        .run_turn_bound(
            "refused",
            request(cancel),
            &mut |_, _| Ok(()),
            &mut || panic!("no acceptance"),
            &mut |_, _| panic!("no stream"),
        )
        .unwrap_err();
    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("invalid input"));
    assert!(host.receipts.pending_references().is_empty());
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
        "initialize\nagent\nsend\n"
    );
}

#[test]
fn accepted_then_disconnected_keeps_native_identity_without_inventing_text_or_clocks() {
    let (root, script) = fixture_script("process.stdout.write('',()=>process.exit(0));");
    let host = host(&script);
    let (_, cancel) = mpsc::channel();
    let mut accepted = 0;
    let mut receipts = vec![];
    let failure = host
        .run_turn_bound(
            "accepted",
            request(cancel),
            &mut |_, _| Ok(()),
            &mut || {
                accepted += 1;
                Ok(())
            },
            &mut |snapshot, update| {
                assert!(update.native_changed);
                assert_eq!(update.content, AcpSessionUpdateEffect::NotSessionUpdate);
                assert!(snapshot.parts.is_empty());
                assert!(snapshot.provider_duration_ms.is_none());
                receipts.extend(snapshot.provider_turns.clone());
            },
        )
        .unwrap_err();
    let wire = std::fs::read_to_string(root.path().join("methods.log")).unwrap();
    eprintln!(
        "P06 Cursor local=accepted wire={wire:?} accepted={accepted} runs={receipts:?} unknown={}",
        failure.outcome_unknown
    );
    assert_eq!(wire.lines().filter(|method| *method == "send").count(), 1);
    assert_eq!(accepted, 1);
    assert!(failure.outcome_unknown);
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].provider_turn_id, "run-1");
    assert!(receipts[0].started_at_ms.is_none());
    assert!(receipts[0].completed_at_ms.is_none());
    assert!(receipts[0].duration_ms.is_none());
    assert!(
        host.sessions.lock().unwrap()["accepted"]
            .active_run
            .is_none()
    );
}

fn replace_script(script: &Path, before: &str, after: &str) {
    let source = std::fs::read_to_string(script).unwrap();
    assert!(source.contains(before));
    std::fs::write(script, source.replace(before, after)).unwrap();
}

#[test]
fn timed_out_send_cannot_complete_a_later_turn_and_early_owned_deltas_survive() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "send({id,result:{accepted:true,runId:'run-1'}});",
        r#"
        if (request.params.defer) { globalThis.oldId=id; return; }
        send({id:globalThis.oldId,result:{accepted:true,runId:'old'}});
        send({event:'delta',sessionId:session,runId:'old',text:'stale'});
        send({event:'delta',sessionId:session,runId:'new',text:'early'});
        send({id,result:{accepted:true,runId:'new'}});
        send({event:'delta',sessionId:session,text:'missing'});
        send({event:'thinking',sessionId:session,runId:'old',text:'stale'});
        send({event:'turn-completed',sessionId:session,runId:'old',text:'wrong'});
        send({event:'turn-failed',sessionId:session,runId:'old',message:'wrong'});
        send({event:'turn-cancelled',sessionId:session,runId:'old'});
        send({event:'turn-completed',sessionId:session,runId:''});
        send({event:'delta',sessionId:session,runId:'new',text:' + late'});
        send({event:'turn-completed',sessionId:session,runId:'new',durationMs:12});
    "#,
    );
    let host = host(&script);
    let (_, cancel) = mpsc::channel();
    host.ensure_session("s", &request(cancel), &mut |_, _| Ok(()))
        .unwrap();
    let timeout = host
        .exchange(
            "send",
            json!({"sessionId":"s","defer":true}),
            Duration::from_millis(10),
            None,
            None,
        )
        .unwrap_err();
    assert!(timeout.outcome_unknown && timeout.message.contains("in time"));
    let references = host.receipts.pending_references();
    assert_eq!(references.len(), 1);
    assert!(timeout.message.contains(references[0].as_str()));
    assert!(host.pending.lock().unwrap().is_empty());
    let (_, cancel) = mpsc::channel();
    let turn = AgentTurnRequest {
        provider_session_id: Some("agent-1"),
        ..request(cancel)
    };
    let output = host
        .run_turn_bound(
            "s",
            turn,
            &mut |_, _| panic!("reopened"),
            &mut || {
                assert_eq!(
                    host.sessions.lock().unwrap()["s"].active_run.as_deref(),
                    Some("new")
                );
                assert!(host.release_session("s").is_err());
                Ok(())
            },
            &mut |snapshot, _| {
                assert_eq!(snapshot.provider_turns[0].provider_turn_id, "new");
                assert!(
                    snapshot
                        .parts
                        .iter()
                        .all(|p| p.provider_turn_id.as_deref() == Some("new"))
                );
            },
        )
        .unwrap();
    assert_eq!(output.provider_turn_id.as_deref(), Some("new"));
    assert_eq!(output.assistant_message, "early + late");
    assert!(host.receipts.pending_references().is_empty());
    assert_eq!(output.provider_duration_ms, Some(12));
    assert_eq!(output.parts.len(), 1);
    assert!(!output.interrupted);
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
        "initialize\nagent\nsend\nsend\n"
    );
}

#[test]
fn failed_or_malformed_release_blocks_reuse_until_confirmed() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "else if(method==='release') send({id,result:{}});",
        r#"
        else if (method==='release') {
            const attempt=globalThis.attempt=(globalThis.attempt||0)+1;
            if (attempt===1) send({id,error:{message:'release failed'}});
            else if (attempt===2) send({id,result:null});
            else send({id,result:{}});
        }
    "#,
    );
    let host = host(&script);
    let (_, cancel) = mpsc::channel();
    host.ensure_session("s", &request(cancel), &mut |_, _| Ok(()))
        .unwrap();
    for _ in 0..2 {
        assert!(host.release_session("s").is_err());
        assert_eq!(host.owned_session_ids().unwrap(), vec!["s"]);
        let (_, cancel) = mpsc::channel();
        let turn = AgentTurnRequest {
            provider_session_id: Some("agent-1"),
            ..request(cancel)
        };
        assert!(host.ensure_session("s", &turn, &mut |_, _| Ok(())).is_err());
    }
    host.release_session("s").unwrap();
    assert!(host.owned_session_ids().unwrap().is_empty());
    host.release_session("s").unwrap();
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
        "initialize\nagent\nrelease\nrelease\nrelease\n"
    );
}

#[test]
fn failed_mcp_close_retains_session_and_bridge_without_releasing_sdk_twice() {
    let (root, script) = fixture_script("");
    let host = host(&script);
    let (_, cancel) = mpsc::channel();
    host.ensure_session("s", &request(cancel), &mut |_, _| Ok(()))
        .unwrap();
    let bridge = Arc::new(
        crate::agent_runtime::acp_mcp_bridge::AcpMcpBridge::start("cursor-release-failure".into())
            .unwrap(),
    );
    host.bridges
        .lock()
        .unwrap()
        .insert("s".into(), bridge.clone());
    bridge.fail_listener_for_test(std::io::Error::other("listener failed"));
    assert!(host.release_session("s").is_err());
    assert!(host.sessions.lock().unwrap().contains_key("s"));
    assert!(host.bridges.lock().unwrap().contains_key("s"));
    host.release_session("s").unwrap();
    assert!(host.owned_session_ids().unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
        "initialize\nagent\nrelease\n"
    );
}

#[test]
fn failed_open_or_identity_checkpoint_revokes_mcp_even_when_release_requires_retry() {
    for (agent, checkpoint) in [
        ("send({id,error:{message:'agent failed'}});", false),
        ("send({id,result:{}});", false),
        ("send({id,result:{agentId:'agent-1'}});", true),
    ] {
        let (root, script) = fixture_script("");
        replace_script(&script, "send({id,result:{agentId:'agent-1'}});", agent);
        replace_script(
            &script,
            "else if(method==='release') send({id,result:{}});",
            "else if(method==='release') { if(globalThis.retried) send({id,result:{}}); else {globalThis.retried=true;send({id,error:{message:'retry release'}});} }",
        );
        let mut host = host(&script);
        host.config.mcp_host_script = Some(script.clone());
        let bridge = host.ensure_bridge("provisional").unwrap();
        assert_eq!(host.owned_session_ids().unwrap(), vec!["provisional"]);
        let (_, cancel) = mpsc::channel();
        let failure = host
            .run_turn_bound(
                "provisional",
                request(cancel),
                &mut |agent_id, _| {
                    assert!(checkpoint);
                    assert_eq!(agent_id, "agent-1");
                    Err(ErrorInput::message("identity checkpoint failed"))
                },
                &mut || panic!("not sent"),
                &mut |_, _| panic!("no event"),
            )
            .unwrap_err();
        assert!(!failure.outcome_unknown);
        if checkpoint {
            assert!(failure.message.contains("identity checkpoint failed"));
        }
        assert!(host.events.lock().unwrap().is_empty());
        assert_eq!(failure.handling_errors.len(), 1);
        assert!(!bridge.is_running_for_test());
        assert!(host.bridges.lock().unwrap().is_empty());
        assert_eq!(host.owned_session_ids().unwrap(), vec!["provisional"]);
        host.release_session("provisional").unwrap();
        assert!(host.owned_session_ids().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
            "initialize\nagent\nrelease\nrelease\n"
        );
    }
}

#[test]
fn stop_and_failed_dispatch_checkpoint_cancel_only_the_accepted_run() {
    for checkpoint_failed in [false, true] {
        let (root, script) = fixture_script("");
        replace_script(
            &script,
            "send({id,result:{accepted:true,runId:'run-1'}});",
            "send({id,result:{accepted:true,runId:'run-cancel-target'}});",
        );
        replace_script(
            &script,
            "send({id,result:{acknowledged:true}}); send({event:'turn-cancelled',sessionId:session,runId:'run-1'});",
            r#"
              if (request.params.sessionId !== 'cancel-session' || request.params.runId !== 'run-cancel-target') {
                send({id,error:{message:'wrong cancellation target'}});
                return;
              }
              send({id,result:{acknowledged:true}});
              send({event:'turn-cancelled',sessionId:session,runId:request.params.runId});
            "#,
        );
        let host = host(&script);
        let (stop, cancel) = mpsc::channel();
        let result = host.run_turn_bound(
            "cancel-session",
            request(cancel),
            &mut |_, _| Ok(()),
            &mut || {
                if checkpoint_failed {
                    return Err(ErrorInput::message("dispatch checkpoint failed"));
                }
                stop.send(()).unwrap();
                Ok(())
            },
            &mut |_, _| {},
        );
        if checkpoint_failed {
            let failure = result.unwrap_err();
            assert!(failure.outcome_unknown);
            assert!(failure.message.contains("dispatch checkpoint failed"));
            assert!(failure.handling_errors.is_empty());
        } else {
            let output = result.unwrap();
            assert!(output.interrupted);
            assert_eq!(
                output.provider_turn_id.as_deref(),
                Some("run-cancel-target")
            );
        }
        assert_eq!(
            std::fs::read_to_string(root.path().join("methods.log")).unwrap(),
            "initialize\nagent\nsend\ncancel\n"
        );
    }
}

#[test]
fn steering_holds_faster_output_until_the_position_is_committed() {
    use crate::agent_runtime::steering::SteeringBoundary;
    let (_root, script) = fixture_script("");
    replace_script(
        &script,
        "else if(method==='steer') send",
        r#"else if(method==='steer') {
      if (!request.params.lookupOnly) {
        send({event:'delta',sessionId:session,runId:'run-1',text:'before'});
        send({event:'steering-cut',sessionId:session,runId:'run-1',claimId:'claim'});
        send({event:'delta',sessionId:session,runId:'run-1',text:'after'});
        send({event:'turn-completed',sessionId:session,runId:'run-1',text:'after'});
        send({id,result:{outcome:'delivered_position_unknown',runId:'run-1'}});
      } else send({id,result:{outcome:'complete_delivered',runId:'run-1',seq:2,offset:'offset-2'}});
    }
    else if(false) send"#,
    );
    let host = host(&script);
    let (_sender, receiver) = mpsc::channel();
    let (ready, started) = mpsc::channel();
    let (visible, updates) = mpsc::channel();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            host.run_turn_bound(
                "session",
                request(receiver),
                &mut |_, _| Ok(()),
                &mut || {
                    ready.send(()).unwrap();
                    Ok(())
                },
                &mut |snapshot, _| {
                    if !snapshot.parts.is_empty() {
                        visible.send(()).unwrap()
                    }
                },
            )
        });
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        let cut = host.expect_cut("session", "run-1", "claim").unwrap();
        let result = host
            .steer("session", "input".into(), "claim", "run-1", None)
            .unwrap();
        assert_eq!(
            result,
            CursorSteerOutcome::Delivered {
                seq: 2,
                offset: "offset-2".into()
            }
        );
        let cut = cut.wait().unwrap();
        assert!(updates.try_recv().is_ok());
        assert!(updates.try_recv().is_err());
        Box::new(cut).release(true).unwrap();
        assert_eq!(
            worker.join().unwrap().unwrap().assistant_message,
            "beforeafter"
        );
        assert!(updates.try_recv().is_ok());
    });
}

#[test]
fn stop_during_a_steering_cut_reaches_the_original_run_before_release() {
    let (root, script) = fixture_script("");
    let host = host(&script);
    let (cancel, receiver) = mpsc::channel();
    let (ready, started) = mpsc::channel();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            host.run_turn_bound(
                "s",
                request(receiver),
                &mut |_, _| Ok(()),
                &mut || {
                    ready.send(()).unwrap();
                    Ok(())
                },
                &mut |_, _| {},
            )
        });
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        let pending = host.expect_cut("s", "run-1", "original").unwrap();
        host.events.lock().unwrap()["s"]
            .send(json!({"event":"steering-cut","runId":"run-1","claimId":"original"}))
            .unwrap();
        let held = pending.wait().unwrap();
        cancel.send(()).unwrap();
        let until = Instant::now() + Duration::from_secs(3);
        while !std::fs::read_to_string(root.path().join("methods.log"))
            .unwrap()
            .contains("cancel")
        {
            assert!(
                Instant::now() < until,
                "steering settlement blocked cancellation"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(held);
        assert!(worker.join().unwrap().unwrap().interrupted);
    });
}

#[test]
fn unsuccessful_position_lookup_keeps_the_original_delivery_evidence() {
    let (root, script) = fixture_script("");
    replace_script(
        &script,
        "else if(method==='steer') send",
        r#"else if(method==='steer'){
        if(!request.params.lookupOnly) send({id,result:{outcome:'delivered_position_unknown',runId:'run-1'}});
        else if(request.params.claimId==='error') send({id,error:{message:'lookup failed'}});
        else send({id,result:{outcome:'unknown'}});
    }else if(false) send"#,
    );
    let host = host(&script);
    let (stop, cancel) = mpsc::channel();
    host.run_turn_bound(
        "s",
        request(cancel),
        &mut |_, _| Ok(()),
        &mut || {
            for claim in ["error", "unknown"] {
                assert_eq!(
                    host.steer("s", "body".into(), claim, "run-1", None)
                        .unwrap(),
                    CursorSteerOutcome::DeliveredWithoutPosition
                );
            }
            stop.send(()).unwrap();
            Ok(())
        },
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(root.path().join("methods.log"))
            .unwrap()
            .lines()
            .filter(|line| *line == "steer")
            .count(),
        4
    );
}
