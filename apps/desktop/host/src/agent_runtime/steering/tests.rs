#![cfg(test)]
use super::*;

#[test]
fn steering_outcomes_never_treat_ambiguous_delivery_as_retryable() {
    assert_eq!(
        steering_outcome(&json!({"outcome":"injected","boundaryId":"first"})).unwrap(),
        SteeringResult::Injected {
            boundary_id: "first".into()
        }
    );
    assert_eq!(
        steering_outcome(&json!({"outcome":"promptRequired","reason":"noRunningTurn"})).unwrap(),
        SteeringResult::NoRunningTurn
    );
    assert_eq!(
        steering_outcome(&json!({"outcome":"promptRequired","reason":"unsupportedContent"}))
            .unwrap(),
        SteeringResult::UnsupportedContent
    );
    for response in [
        json!({"outcome":"injected"}),
        json!({"outcome":"startedNewTurn"}),
        json!({"outcome":"promptRequired"}),
        json!({}),
        Value::Null,
    ] {
        assert!(steering_outcome(&response).is_err());
    }
}

#[test]
fn codex_steering_projection_and_wire_follow_the_current_connection() {
    use sha2::{Digest, Sha256};
    use std::fs;

    let (directory, controller, mut guard, session) = super::delivery_tests::fixture();
    let entry = directory.path().join("peer.mjs");
    let script = r#"
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { createInterface } from 'node:readline';

createInterface({ input: process.stdin }).on('line', line => {
  const { method, id, params } = JSON.parse(line);
  if (id === undefined) return;
  let result;
  if (method === 'initialize') {
    result = {
      protocolVersion: 1,
      agentInfo: { name: '@agentclientprotocol/codex-acp', version: '2.6.0' },
      _meta: { steering: { supported: !existsSync(new URL('./no-steering', import.meta.url)), contractVersion: 1, hostOwnedIdle: true, boundary: "nativeHook", hostCommit: true } },
    };
  } else {
    assert.equal(method, '_session/steering');
    assert.equal(params.sessionId, 'provider:fixture');
    assert.deepEqual(params._meta, { steering: { idleBehavior: 'promptRequired' } });
    assert.deepEqual(params.prompt, [{ type: 'text', text: params.prompt[0].text }]);
    assert.ok(['active input', 'ended input'].includes(params.prompt[0].text));
    result = params.prompt[0].text === 'active input'
      ? { outcome: 'injected', boundaryId: 'first' }
      : { outcome: 'promptRequired', reason: 'noRunningTurn' };
  }
  process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result }) + '\n');
});
"#;
    fs::write(&entry, script).unwrap();
    fs::write(
        directory.path().join("artifact.json"),
        json!({
            "package": "@agentclientprotocol/codex-acp",
            "version": "2.6.0",
            "entry": "peer.mjs",
            "sha256": format!("{:x}", Sha256::digest(script.as_bytes())),
        })
        .to_string(),
    )
    .unwrap();

    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &entry,
        &entry,
        &directory.path().join("unused.mjs"),
        None,
    );
    config.args = vec![entry.into_os_string()];
    config.current_dir = directory.path().to_path_buf();
    config.mcp_launcher = None;
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let mode = agents::AgentPermissionMode::RequestApproval;
    let server = host
        .ensure_session_server(session.as_str(), "", mode)
        .unwrap();
    host.sessions.lock().unwrap().insert(
        session.as_str().into(),
        AcpSessionRecord {
            cwd: directory.path().to_path_buf(),
            permission_mode: mode,
            writable_roots: Vec::new(),
            provider_session_id: "provider:fixture".into(),
            mcp_bridged: false,
            projection_digest: None,
            rework_handoff: None,
        },
    );
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), Arc::clone(&host));

    let prepared = controller.steering_projection(&session).unwrap();
    assert!(prepared.supported && !prepared.available);
    guard.mark_running().unwrap();
    let running = controller.steering_projection(&session).unwrap();
    assert!(running.available && running.observation > prepared.observation);
    let (target, connection) = controller.steering_candidate(&session).unwrap().unwrap();
    assert_eq!(&target, guard.turn_id());
    connection.require_compatible().unwrap();
    assert_eq!(
        connection.inject("active input", &[], &[]).unwrap(),
        SteeringResult::Injected {
            boundary_id: "first".into()
        }
    );

    let (route, stream) = mpsc::channel();
    server
        .by_session
        .lock()
        .unwrap()
        .insert("provider:fixture".into(), route.clone());
    route
        .send(json!({"priorOutput":"complete sentence"}))
        .unwrap();
    let waiting = connection.clone();
    let fence = std::thread::spawn(move || waiting.flush_output());
    assert_eq!(stream.recv().unwrap()["priorOutput"], "complete sentence");
    let marker = stream.recv().unwrap();
    assert!(!fence.is_finished());
    assert!(server.complete_steering_output(&marker).unwrap());
    fence.join().unwrap().unwrap();
    server.by_session.lock().unwrap().remove("provider:fixture");
    assert!(
        connection.flush_output().is_err(),
        "A closed stream cannot confirm a cut"
    );

    fs::write(directory.path().join("no-steering"), "").unwrap();
    let second = host
        .ensure_session_server("second-session", "", mode)
        .unwrap();
    assert!(
        SteeringConnection {
            server: second,
            session_id: "second-provider".into()
        }
        .require_compatible()
        .is_err()
    );
    assert!(controller.steering_projection(&session).unwrap().available);

    let input = TurnId::from("turn:in-flight".to_owned());
    super::delivery_tests::claim(&controller, &session, &input);
    assert!(!controller.steering_projection(&session).unwrap().available);
    assert_eq!(
        connection.inject("ended input", &[], &[]).unwrap(),
        SteeringResult::NoRunningTurn
    );
    assert_eq!(
        controller
            .settle_steering_delivery(
                &session,
                &input,
                &target,
                SteeringSettlement::NoRunningTurn,
                None
            )
            .unwrap(),
        QueueMessageState::Pending
    );
    assert!(!controller.steering_projection(&session).unwrap().available);
    server.alive.store(false, Ordering::Release);
    assert!(!controller.steering_projection(&session).unwrap().available);
    assert!(controller.steering_candidate(&session).unwrap().is_none());
    server.alive.store(true, Ordering::Release);
    guard.mark_unknown("fixture Turn ended".into()).unwrap();
    assert!(!controller.steering_projection(&session).unwrap().available);
    assert_eq!(
        controller
            .lock_session(&session)
            .unwrap()
            .queued_message(&session, &input)
            .unwrap()
            .state,
        sdable_core::session::QueueMessageState::Suspended
    );
}
