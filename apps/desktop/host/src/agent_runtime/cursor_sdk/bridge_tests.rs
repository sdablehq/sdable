#![cfg(test)]
use super::*;
use crate::agents::AgentPermissionMode;
use sdable_core::session::SessionMessagePartKind;
use std::sync::mpsc;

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
  else if(method==='steer') send({id,result:{outcome:'complete_delivered',runId:'run-1',seq:2,offset:'offset-2'}});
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
            &mut |snapshot, _| {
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
                sender.send(()).unwrap();
                Ok(())
            },
            &mut |_, _| {},
        )
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(
        host.steer("session", "appended".into(), "claim-1").unwrap(),
        CursorSteerOutcome::Delivered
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
