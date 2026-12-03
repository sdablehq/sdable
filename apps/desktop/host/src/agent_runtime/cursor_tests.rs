#![cfg(test)]
use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::fs;

#[cfg(unix)]
#[test]
fn profile_authenticates_after_initialize_before_opening_a_session() {
    let temporary_root = tempfile::Builder::new().prefix("sdable-cursor-auth-").tempdir().unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-cursor-acp.mjs");
    let log = root.join("requests.log");
    fs::write(
            &cli,
            r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const rl = createInterface({ input: process.stdin });
let authenticated = false;
const configOptions = (value = "auto") => [{id:"model",category:"model",type:"select",currentValue:value,options:[{value:"auto",name:"Auto"}]}];
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
rl.on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentCapabilities: { loadSession: true },
      authMethods: [{ id: 'cursor_login', name: 'Cursor Login' }]
    }});
  } else if (request.method === 'authenticate') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.methodId + '\n');
    authenticated = request.params.methodId === 'cursor_login';
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  } else if (request.method === 'session/new') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + '\n');
    if (authenticated) {
      send({ jsonrpc: '2.0', id: request.id, result: { sessionId: 'cursor:one', configOptions:configOptions(), modes: {currentModeId:'agent', availableModes:[{id:'agent'},{id:'ask'}]} } });
    } else {
      send({ jsonrpc: '2.0', id: request.id, error: { code: -32000, message: 'Authentication required' } });
    }
  } else if (request.method === 'session/load') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.sessionId + '\n');
    send({ jsonrpc: '2.0', id: request.id, result: { configOptions:configOptions(), modes: {currentModeId:'agent', availableModes:[{id:'agent'},{id:'ask'}]} } });
  } else if (request.method === 'session/set_config_option') {
    send({jsonrpc:'2.0',id:request.id,result:{configOptions:configOptions(request.params.value)}});
  } else if (request.method === 'session/set_mode') {
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  }
});
"#,
        )
        .expect("fake Cursor ACP runtime");
    let mut permissions = fs::metadata(&cli)
        .expect("Cursor ACP metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).expect("make Cursor ACP executable");
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let host = AcpHost::start(config).expect("start Cursor ACP host");
    let server = host
        .ensure_server("auto", agents::AgentPermissionMode::RequestApproval)
        .expect("authenticate Cursor ACP server");
    let session_id = server
        .new_session(
            &root,
            "auto",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, _| Ok(()),
        )
        .expect("open authenticated Cursor session");
    assert_eq!(session_id, "cursor:one");
    let loaded = server
        .open_session(
            Some("cursor:existing"),
            &root,
            "auto",
            None,
            None,
            None,
            &[],
            None,
            None,
            &mut |_, _| Ok(()),
        )
        .expect("load authenticated Cursor session");
    assert_eq!(loaded, "cursor:existing");
    assert_eq!(
        fs::read_to_string(&log).expect("Cursor ACP request log"),
        "authenticate:cursor_login\nsession/new\nsession/load:cursor:existing\n"
    );
    drop(server);
    drop(host);
    temporary_root.close().expect("temporary Cursor ACP cleanup");
}

#[cfg(unix)]
#[test]
fn cursor_without_the_required_method_fails_closed_before_opening_a_session() {
    let temporary_root = tempfile::Builder::new().prefix("sdable-cursor-auth-missing-").tempdir().unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-cursor-acp.mjs");
    fs::write(
        &cli,
        r#"#!/usr/bin/env node
import { createInterface } from 'node:readline';
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
createInterface({ input: process.stdin }).on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentCapabilities: { loadSession: true },
      authMethods: [{ id: 'other_login', name: 'Other Login' }]
    }});
  }
});
"#,
    )
    .expect("fake Cursor ACP runtime");
    let mut permissions = fs::metadata(&cli)
        .expect("Cursor ACP metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&cli, permissions).expect("make Cursor ACP executable");
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    let host = AcpHost::start(config).expect("start Cursor ACP host");
    let error = match host.ensure_server("auto", agents::AgentPermissionMode::RequestApproval) {
        Ok(_) => panic!("unadvertised Cursor login must fail closed"),
        Err(error) => error,
    };
    assert!(
        error
            .as_error()
            .to_string()
            .contains("did not advertise authentication method cursor_login"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
    drop(host);
    temporary_root.close().expect("temporary Cursor ACP cleanup");
}
