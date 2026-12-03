#![cfg(test)]
use super::*;
use sdable_core::session::TurnId;

fn family() -> (
    tempfile::TempDir,
    Arc<SessionController>,
    SessionTurnGuard,
    SessionId,
    SessionId,
) {
    let (directory, controller, guard, parent) = user_input::tests::fixture();
    guard.mark_running().unwrap();
    let turn = TurnId::from("turn:input".to_owned());
    let child = {
        let mut store = controller.lock_session(&parent).unwrap();
        let mut next = store.clone();
        let child = next
            .admit_delegated_session(
                &parent,
                &turn,
                "live-child",
                "Idle child for bounded observation",
                "codex",
                "fixture-model",
                None,
                None,
            )
            .unwrap()
            .session;
        next.bind_delegated_workspace(&child.id, directory.path().to_string_lossy().into_owned())
            .unwrap();
        store.persist(next).unwrap();
        child.id
    };
    (directory, controller, guard, parent, child)
}

#[test]
fn sdk_stdio_cancellation_reaches_the_production_subagent_wait_owner() {
    let (_directory, controller, _guard, parent, child) = family();
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (settled, result) = mpsc::channel();
    let started = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let waiting = Arc::clone(&started);
    let ended = Arc::clone(&finished);
    let wait_owner = Arc::clone(&controller);
    let wait_parent = parent.clone();
    let wait_child = child.clone();
    let status_started = Arc::clone(&started);
    let status_finished = Arc::clone(&finished);
    mcp_registry::publish(
        parent.as_str(),
        Arc::new(vec![
            agents::DynamicTool {
                name: agents::ToolName::test("wait"),
                description: "Production bounded wait".into(),
                input_schema: json!({"type":"object","properties":{}}),
                effects: agents::ToolEffects::read_only(None),
                action_execution_id: None,
                handler: agents::tool_handler(move |_| {
                    waiting.store(true, Ordering::SeqCst);
                    let outcome = crate::commands::subagent_communication::wait_for_subagents(
                        &wait_owner,
                        &wait_parent,
                        &TurnId::from("turn:input".to_owned()),
                        json!({"sessionIds":[wait_child],"timeoutMs":30000}),
                    );
                    ended.store(true, Ordering::SeqCst);
                    settled
                        .send(outcome.as_ref().is_err_and(|error| error.is_rejection()))
                        .unwrap();
                    outcome
                }),
            },
            agents::DynamicTool {
                name: agents::ToolName::test("status"),
                description: "Observe this test wait without changing it".into(),
                input_schema: json!({"type":"object","properties":{}}),
                effects: agents::ToolEffects::read_only(None),
                action_execution_id: None,
                handler: agents::tool_handler(move |_| {
                    Ok(json!({
                        "started":status_started.load(Ordering::SeqCst), "finished":status_finished.load(Ordering::SeqCst),
                    }))
                }),
            },
        ]),
    );
    let bridge = acp_mcp_bridge::AcpMcpBridge::start(parent.as_str().into()).unwrap();
    let script = r#"
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
const [sdk, sidecar, endpoint, token, playwright] = process.argv.slice(1);
const {expect} = await import(pathToFileURL(playwright));
const {Client} = await import(pathToFileURL(`${sdk}/client/index.js`));
const {StdioClientTransport} = await import(pathToFileURL(`${sdk}/client/stdio.js`));
const client = new Client({name:'host-request-cancellation', version:'1'});
let timer;
try {
  await Promise.race([(async () => {
    await client.connect(new StdioClientTransport({command:process.execPath,args:[sidecar,endpoint,token]}));
    const abort = new AbortController();
    const pending = client.callTool({name:'wait',arguments:{}},undefined,{signal:abort.signal})
      .then(() => false, () => true);
    let status;
    let pollFailure;
    await expect.poll(async () => {
      try {
        status = (await client.callTool({name:'status',arguments:{}})).structuredContent.data;
        return status.started;
      } catch (error) {
        pollFailure = {error};
        return true;
      }
    }, {timeout:1000, intervals:[10]}).toBe(true);
    if (pollFailure) throw pollFailure.error;
    assert.equal(status.started,true); assert.equal(status.finished,false);
    assert.ok((await client.listTools()).tools.some(tool=>tool.name==='wait'));
    abort.abort();
    assert.equal(await pending,true);
    await expect.poll(async () => {
      try {
        status = (await client.callTool({name:'status',arguments:{}})).structuredContent.data;
        return status.finished;
      } catch (error) {
        pollFailure = {error};
        return true;
      }
    }, {timeout:1000, intervals:[10]}).toBe(true);
    if (pollFailure) throw pollFailure.error;
    assert.equal(status.finished,true);
    assert.ok((await client.listTools()).tools.some(tool=>tool.name==='status'));
    console.log('PASS SDK abort -> production stdio sidecar -> Rust connection -> production child wait; healthy queries and catalog remained usable');
  })(),new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Error('stdio verification deadline')),15000)})]);
} finally { clearTimeout(timer); await client.close(); }
"#;
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .arg(manifest.join("../node_modules/@modelcontextprotocol/sdk/dist/esm"))
        .arg(manifest.join("../sidecars/mcp/sdable-mcp-host.ts"))
        .arg(&bridge.endpoint)
        .arg(&bridge.token)
        .arg(manifest.join("../../../quality/node_modules/@playwright/test/index.mjs"))
        .output()
        .unwrap();
    eprintln!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(result.recv_timeout(Duration::from_secs(2)).unwrap());
    assert!(
        controller
            .lock_session(&child)
            .unwrap()
            .turns_for_session(&child)
            .is_empty()
    );
    drop(bridge);
    mcp_registry::clear(parent.as_str());
}
