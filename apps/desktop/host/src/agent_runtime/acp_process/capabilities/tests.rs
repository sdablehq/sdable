#![cfg(test)]
use super::*;
use crate::agent_connectors::ConnectorArtifactIdentity;
use crate::agent_runtime::acp_profiles::direct_acp_launch_config;
use crate::agent_runtime::connection_capabilities::CapabilityStatus;
use crate::agent_runtime::providers::AcpProviderId;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

fn config() -> AcpLaunchConfig {
    direct_acp_launch_config(
        "opencode",
        "capability fixture",
        AcpProviderId::OpenCode,
        None,
        Path::new("/tmp/sdable-capability-fixture/opencode"),
        Path::new("/tmp/sdable-capability-fixture/unused.mjs"),
    )
}

fn identity(version: &str, revision: &str) -> ConnectorArtifactIdentity {
    ConnectorArtifactIdentity {
        package: "@agentclientprotocol/opencode-acp".into(),
        version: version.into(),
        sha256: revision.into(),
    }
}

fn initialize_result(version: &str, image: bool) -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": { "name": "OpenCode", "version": version },
        "agentCapabilities": { "promptCapabilities": { "image": image } },
        "authMethods": []
    })
}

fn prompt_image(owners: &AcpProcessOwners) -> Option<CapabilityStatus> {
    owners
        .current_prompt_image("opencode")
        .unwrap()
        .map(|fact| fact.status)
}

#[test]
fn same_committed_material_reuses_one_frozen_profile() {
    let owners = AcpProcessOwners::default();
    let config = config();
    let first = owners
        .initialize_capabilities_for(
            Some(identity("1.0.0", "sha-old")),
            &config,
            &initialize_result("1.0.0", true),
        )
        .unwrap();
    let second = owners
        .initialize_capabilities_for(
            Some(identity("1.0.0", "sha-old")),
            &config,
            &initialize_result("1.0.0", true),
        )
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second));
}

#[test]
fn explicit_upgrade_commit_reestablishes_the_new_material_list() {
    let owners = AcpProcessOwners::default();
    let config = config();
    let old = identity("1.0.0", "sha-old");
    let next = identity("2.0.0", "sha-new");
    let original = owners
        .initialize_capabilities_for(
            Some(old.clone()),
            &config,
            &initialize_result("1.0.0", true),
        )
        .unwrap();
    owners
        .commit_connector_artifact("opencode", Some(next.clone()))
        .unwrap();
    assert!(
        owners
            .initialized_agent_capabilities("opencode")
            .unwrap()
            .is_none()
    );

    let upgraded = owners
        .initialize_capabilities_for(Some(next), &config, &initialize_result("2.0.0", false))
        .unwrap();
    assert_eq!(upgraded.support.agent_version.as_deref(), Some("2.0.0"));
    assert!(!Arc::ptr_eq(&original, &upgraded));
    assert_eq!(prompt_image(&owners), Some(CapabilityStatus::Unsupported));

    let late =
        owners.initialize_capabilities_for(Some(old), &config, &initialize_result("1.0.0", true));
    assert!(late.is_err());
    let current = owners
        .initialized_agent_capabilities("opencode")
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&current, &upgraded));
    assert_eq!(prompt_image(&owners), Some(CapabilityStatus::Unsupported));
}

#[test]
fn unmanaged_connections_keep_the_host_process_freeze() {
    let owners = AcpProcessOwners::default();
    let config = config();
    let first = owners
        .initialize_capabilities_for(None, &config, &initialize_result("1.0.0", true))
        .unwrap();
    let second = owners
        .initialize_capabilities_for(None, &config, &initialize_result("1.0.0", false))
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(
        first
            .support
            .facts
            .get(&crate::agent_runtime::connection_capabilities::ConnectionCapability::PromptImage)
            .map(|fact| fact.status),
        Some(CapabilityStatus::Supported)
    );
    assert_eq!(prompt_image(&owners), Some(CapabilityStatus::Unsupported));
}

#[test]
fn committing_one_adapter_preserves_another_agent_list() {
    let owners = AcpProcessOwners::default();
    let opencode = config();
    let cursor = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        None,
        Path::new("/tmp/sdable-capability-fixture/cursor"),
        Path::new("/tmp/sdable-capability-fixture/unused.mjs"),
    );
    let cursor_profile = owners
        .initialize_capabilities_for(None, &cursor, &initialize_result("9.9.9", true))
        .unwrap();
    owners
        .initialize_capabilities_for(
            Some(identity("1.0.0", "sha-old")),
            &opencode,
            &initialize_result("1.0.0", true),
        )
        .unwrap();
    owners
        .commit_connector_artifact("opencode", Some(identity("2.0.0", "sha-new")))
        .unwrap();
    assert!(
        owners
            .initialized_agent_capabilities("opencode")
            .unwrap()
            .is_none()
    );
    let cursor_after = owners
        .initialized_agent_capabilities("cursor")
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&cursor_profile, &cursor_after));
}

#[test]
fn late_handshake_cannot_write_prompt_image_after_commit() {
    let owners = AcpProcessOwners::default();
    let config = config();
    let old = identity("1.0.0", "sha-old");
    owners
        .commit_connector_artifact("opencode", Some(identity("2.0.0", "sha-new")))
        .unwrap();
    let error = owners
        .record_current_prompt_image(
            "opencode",
            Some(&old),
            &config,
            &initialize_result("1.0.0", true),
        )
        .unwrap_err();
    assert!(!error.as_error().to_string().is_empty());
    assert!(owners.current_prompt_image("opencode").unwrap().is_none());
}

fn write_managed_codex_fixture(directory: &std::path::Path, version: &str) -> std::path::PathBuf {
    std::fs::create_dir_all(directory).unwrap();
    let entry = directory.join("peer.mjs");
    std::fs::write(
        &entry,
        r#"
import { createInterface } from 'node:readline';
import { readFileSync } from 'node:fs';
const version = readFileSync(new URL('./version.txt', import.meta.url), 'utf8').trim();
createInterface({ input: process.stdin }).on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') process.stdout.write(JSON.stringify({
    jsonrpc: '2.0', id: request.id,
    result: {
      protocolVersion: 1,
      agentInfo: { name: '@agentclientprotocol/codex-acp', version },
      agentCapabilities: process.env.SDABLE_TEST_RICH_HANDSHAKE === '1'
        ? { loadSession: true, promptCapabilities: { image: true } }
        : { sessionCapabilities: { close: {} } },
    },
  }) + '\n');
  else if (request.id != null) process.stdout.write(JSON.stringify({
    jsonrpc: '2.0', id: request.id, error: { code: -32601, message: 'unexpected request' }
  }) + '\n');
});
"#,
    )
    .unwrap();
    std::fs::write(directory.join("version.txt"), version).unwrap();
    std::fs::write(
        directory.join("artifact.json"),
        serde_json::json!({
            "package": "@agentclientprotocol/codex-acp",
            "version": version,
            "entry": "peer.mjs",
            "sha256": format!("sha-{version}"),
        })
        .to_string(),
    )
    .unwrap();
    entry
}

fn managed_codex_config(entry: &std::path::Path) -> AcpLaunchConfig {
    let mut config = crate::agent_runtime::codex_acp_launch_config(
        Path::new("node"),
        entry,
        entry,
        &entry.with_file_name("unused.mjs"),
        None,
    );
    config.program = std::path::PathBuf::from("node");
    config.args = vec![entry.as_os_str().to_owned()];
    config.current_dir = entry.parent().unwrap().to_path_buf();
    config.mcp_launcher = None;
    config
}

#[test]
fn same_artifact_reconnect_uses_current_image_restore_and_close_capabilities() {
    let store = tempfile::tempdir().unwrap();
    let entry = write_managed_codex_fixture(&store.path().join("codex"), "1.0.0");
    let owners = Arc::new(AcpProcessOwners::default());
    let mode = agents::AgentPermissionMode::RequestApproval;
    let mut config = managed_codex_config(&entry);
    config
        .environment
        .insert("SDABLE_TEST_RICH_HANDSHAKE".into(), "1".into());
    let first = AcpServer::start_owned(&config, "", mode, "original", &owners).unwrap();
    let frozen = owners
        .initialized_agent_capabilities("codex")
        .unwrap()
        .unwrap();
    assert!(first.initialized_capabilities.protocol.prompt_image);
    assert!(first.initialized_capabilities.protocol.restore.is_some());
    assert!(!first.initialized_capabilities.protocol.close_session);
    first.process.request_normal_close().unwrap();

    let host = AcpHost::start_owned(managed_codex_config(&entry), Arc::clone(&owners)).unwrap();
    let current = host.ensure_session_server("replacement", "", mode).unwrap();
    assert!(first.process.connector_artifact.is_some());
    assert_eq!(
        first.process.connector_artifact,
        current.process.connector_artifact
    );
    assert!(Arc::ptr_eq(
        &frozen,
        &owners
            .initialized_agent_capabilities("codex")
            .unwrap()
            .unwrap()
    ));
    let protocol = current.initialized_capabilities.protocol;
    assert!(!protocol.prompt_image);
    assert!(protocol.restore.is_none());
    assert!(protocol.close_session);
    let observed = current.connection_capabilities.lock().unwrap().clone();
    assert!(!observed.supports(ConnectionCapability::PromptImage));
    assert!(!observed.supports(ConnectionCapability::SessionRestore));
    assert!(!observed.supports(ConnectionCapability::FullHistoryReplay));
    assert!(observed.supports(ConnectionCapability::SessionClose));
    for (images, rejection) in [
        (
            vec!["data:image/png;base64,AA==".to_owned()],
            "image transport",
        ),
        (vec![], "conversation restore"),
    ] {
        let (_sender, cancel) = mpsc::channel();
        let request = AgentTurnRequest {
            cwd: store.path(),
            prompt: "must not be sent",
            provider_title: None,
            provider_session_id: Some("previous-provider-session"),
            fork_before_turn_id: None,
            permission_mode: mode,
            permission_handler: None,
            elicitation_handler: None,
            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &images,
            image_offsets: &[],
            cancel,
            dynamic_tools: &[],
        };
        let error = host
            .open_turn_session("replacement", &request, &mut |_, _| {
                panic!("unexpected open")
            })
            .err()
            .expect("missing capability must prevent opening the turn");
        assert!(
            error.as_error().to_string().contains(rejection),
            "{error:?}"
        );
    }
    current.process.request_normal_close().unwrap();
}

#[test]
fn production_initialization_freezes_by_spawned_artifact_and_rebuilds_after_commit() {
    let store = tempfile::tempdir().unwrap();
    let target = store.path().join("codex");
    let entry = write_managed_codex_fixture(&target, "1.0.0");
    let owners = Arc::new(AcpProcessOwners::default());
    let mode = crate::agents::AgentPermissionMode::RequestApproval;

    let first_host =
        AcpHost::start_owned(managed_codex_config(&entry), Arc::clone(&owners)).unwrap();
    let first = first_host.ensure_server("", mode).unwrap();
    let frozen = owners
        .initialized_agent_capabilities("codex")
        .unwrap()
        .expect("production initialization freezes the capability list");
    assert_eq!(frozen.support.agent_version.as_deref(), Some("1.0.0"));

    let upgraded_identity = {
        write_managed_codex_fixture(&target, "2.0.0");
        crate::agent_connectors::installed_artifact(store.path(), "codex").unwrap()
    };
    owners
        .commit_connector_artifact("codex", Some(upgraded_identity))
        .unwrap();
    assert!(
        owners
            .initialized_agent_capabilities("codex")
            .unwrap()
            .is_none(),
        "the upgrade commit invalidates the frozen list before the new handshake"
    );

    let second_host =
        AcpHost::start_owned(managed_codex_config(&entry), Arc::clone(&owners)).unwrap();
    let second = second_host.ensure_server("", mode).unwrap();
    let rebuilt = owners
        .initialized_agent_capabilities("codex")
        .unwrap()
        .expect("the new handshake rebuilds the list");
    assert_eq!(rebuilt.support.agent_version.as_deref(), Some("2.0.0"));

    let _ = first.process.request_normal_close();
    let _ = second.process.request_normal_close();
    drop(first_host);
    drop(second_host);
}

#[test]
fn recommitting_the_same_artifact_keeps_the_frozen_list() {
    let owners = AcpProcessOwners::default();
    let config = config();
    let current = identity("1.0.0", "sha-old");
    let frozen = owners
        .initialize_capabilities_for(
            Some(current.clone()),
            &config,
            &initialize_result("1.0.0", true),
        )
        .unwrap();
    assert_eq!(prompt_image(&owners), Some(CapabilityStatus::Supported));

    owners
        .commit_connector_artifact("opencode", Some(current.clone()))
        .unwrap();
    let after_repair = owners
        .initialized_agent_capabilities("opencode")
        .unwrap()
        .expect("same-material repair must keep the frozen list");
    assert!(Arc::ptr_eq(&frozen, &after_repair));
    assert_eq!(prompt_image(&owners), Some(CapabilityStatus::Supported));

    assert!(
        owners
            .initialize_capabilities_for(
                Some(identity("0.9.0", "sha-older")),
                &config,
                &initialize_result("0.9.0", true),
            )
            .is_err()
    );
    let still_frozen = owners
        .initialized_agent_capabilities("opencode")
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&frozen, &still_frozen));
}
