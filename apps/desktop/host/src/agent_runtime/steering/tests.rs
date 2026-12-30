#![cfg(test)]
use super::*;

#[test]
fn an_adapter_without_a_native_wait_object_still_settles_through_the_public_port() {
    let delivery = SteeringDelivery::without_native(SteeringResult::Injected);
    assert_eq!(delivery.result, SteeringResult::Injected);
    delivery.release(true).unwrap();
    let unconsumed = SteeringDelivery::without_native(SteeringResult::NoRunningTurn);
    assert_eq!(unconsumed.result, SteeringResult::NoRunningTurn);
    unconsumed.release(false).unwrap();
}

#[test]
fn codex_steering_projection_and_wire_follow_the_current_connection() {
    use sha2::{Digest, Sha256};
    use std::fs;

    let (directory, controller, mut guard, session) = super::delivery_tests::fixture();
    let entry = directory.path().join("peer.mjs");
    let commits = directory.path().join("commits.log");
    let script = r#"
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const commit = process.env.SDABLE_TEST_COMMITS;
createInterface({ input: process.stdin }).on('line', line => {
  const { method, id, params } = JSON.parse(line);
  if (id === undefined) return;
  let result;
  if (method === 'initialize') {
    result = {
      protocolVersion: 1,
      agentInfo: { name: '@agentclientprotocol/codex-acp', version: existsSync(new URL('./wrong-version', import.meta.url)) ? '2.5.0' : '2.6.0' },
      _meta: { steering: { supported: !existsSync(new URL('./no-steering', import.meta.url)), contractVersion: 1, hostOwnedIdle: true, boundary: "postModelRequest" } },
    };
  } else if (method === '_session/steering/commit') {
    appendFileSync(commit, `${params.accepted}\n`);
    result = {};
  } else {
    assert.equal(method, '_session/steering');
    assert.equal(params.sessionId, 'provider:fixture');
    assert.deepEqual(params._meta, { steering: { idleBehavior: 'promptRequired' } });
    assert.deepEqual(params.prompt, [{ type: 'text', text: params.prompt[0].text }]);
    assert.ok(['active input', 'ended input'].includes(params.prompt[0].text));
    result = params.prompt[0].text === 'active input'
      ? { outcome: 'injected', boundaryId: 'first', boundary: 'postModelRequest' }
      : { outcome: 'promptRequired', reason: 'noRunningTurn', boundary: 'postModelRequest' };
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
    config.environment.insert(
        "SDABLE_TEST_COMMITS".into(),
        commits.as_os_str().to_os_string(),
    );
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
            mcp_launcher: None,
            projection_digest: None,
            material_receipt: Default::default(),
        },
    );
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("codex".into(), Arc::clone(&host));

    controller
        .runtime
        .history_read_mode("codex", session.as_str(), "", mode)
        .unwrap();
    let _turn = controller
        .runtime
        .hold_test_turn("codex", session.as_str())
        .unwrap();
    let prepared = controller.steering_projection(&session).unwrap();
    assert!(prepared.supported && !prepared.available);
    guard.mark_running().unwrap();
    let running = controller.steering_projection(&session).unwrap();
    assert!(running.available && running.observation > prepared.observation);

    // Keep the installed artifact and Steering declaration, change only the peer's version.
    let mismatch = directory.path().join("wrong-version");
    server.process.request_normal_close().unwrap();
    fs::write(&mismatch, "").unwrap();
    let incompatible = host
        .ensure_session_server(session.as_str(), "", mode)
        .unwrap();
    assert!(server.process.connector_artifact.is_some());
    assert_eq!(
        server.process.connector_artifact,
        incompatible.process.connector_artifact
    );
    assert_eq!(
        incompatible
            .steering_transport_error
            .as_ref()
            .unwrap()
            .as_error()
            .to_string(),
        SteeringUnavailable::IdentityMismatch.to_string()
    );
    let blocked = controller.steering_projection(&session).unwrap();
    assert!(blocked.supported && !blocked.available);
    assert!(controller.steering_candidate(&session).unwrap().is_none());
    assert!(!commits.exists());

    incompatible.process.request_normal_close().unwrap();
    fs::remove_file(mismatch).unwrap();
    let server = host
        .ensure_session_server(session.as_str(), "", mode)
        .unwrap();
    assert!(controller.steering_projection(&session).unwrap().available);
    let (target, connection) = controller.steering_candidate(&session).unwrap().unwrap();
    assert_eq!(&target, guard.turn_id());
    connection.require_compatible().unwrap();

    let (route, stream) = mpsc::channel();
    server
        .by_session
        .lock()
        .unwrap()
        .insert("provider:fixture".into(), route.clone());
    route
        .send(json!({"priorOutput":"complete sentence"}))
        .unwrap();
    let delivering = connection.clone();
    let delivery = std::thread::spawn(move || delivering.inject("active input", &[], &[]));
    assert_eq!(stream.recv().unwrap()["priorOutput"], "complete sentence");
    let marker = stream.recv().unwrap();
    assert!(!delivery.is_finished());
    assert!(server.complete_steering_output(&marker).unwrap());
    let delivery = delivery.join().unwrap().unwrap();
    assert_eq!(delivery.result, SteeringResult::Injected);
    let steered = TurnId::from("turn:native-boundary".to_owned());
    super::delivery_tests::claim(&controller, &session, &steered);
    assert_eq!(
        controller
            .settle_steering_delivery(
                &session,
                &steered,
                &target,
                SteeringSettlement::Injected,
                None,
            )
            .unwrap(),
        QueueMessageState::Dispatched
    );
    delivery.release(true).unwrap();
    assert_eq!(fs::read_to_string(&commits).unwrap(), "true\n");
    assert!(
        controller
            .history_page(session.as_str(), None, 50)
            .unwrap()
            .messages
            .iter()
            .any(|event| event.event_id == "user:turn:native-boundary")
    );

    server.by_session.lock().unwrap().remove("provider:fixture");
    assert!(
        connection.inject("active input", &[], &[]).is_err(),
        "A closed stream cannot confirm a cut"
    );
    assert_eq!(
        fs::read_to_string(&commits).unwrap(),
        "true\nfalse\n",
        "The owning adapter releases its boundary on a failed cut"
    );

    fs::write(directory.path().join("no-steering"), "").unwrap();
    let second = host
        .ensure_session_server("second-session", "", mode)
        .unwrap();
    assert!(
        AcpSteeringRoute {
            server: second,
            session_id: "second-provider".into(),
        }
        .require_compatible()
        .is_err()
    );
    assert!(controller.steering_projection(&session).unwrap().available);

    let input = TurnId::from("turn:in-flight".to_owned());
    super::delivery_tests::claim(&controller, &session, &input);
    assert!(!controller.steering_projection(&session).unwrap().available);
    let ended = connection.inject("ended input", &[], &[]).unwrap();
    assert_eq!(ended.result, SteeringResult::NoRunningTurn);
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

mod routing;
