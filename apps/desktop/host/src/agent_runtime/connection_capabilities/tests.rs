#![cfg(test)]
use super::*;

#[test]
fn negotiation_keeps_unknown_unsupported_and_failed_separate() {
    let peer = json!({"agentInfo":{"version":"fixture"}, "agentCapabilities":{"loadSession":true}});
    let mut matrix =
        ConnectionCapabilities::negotiate(&peer, provider_definition(AcpProviderId::Custom));
    assert!(matrix.supports(ConnectionCapability::SessionRestore));
    assert_eq!(
        matrix.facts[&ConnectionCapability::PromptImage].status,
        CapabilityStatus::Unsupported
    );
    assert_eq!(
        matrix.facts[&ConnectionCapability::NativeTurnFacts].status,
        CapabilityStatus::Unknown
    );
    matrix.transport_failed("reader disconnected");
    assert_eq!(
        matrix.facts[&ConnectionCapability::SessionRestore].status,
        CapabilityStatus::Failed
    );
    assert_eq!(
        matrix.facts[&ConnectionCapability::PromptImage].status,
        CapabilityStatus::Unsupported
    );
    assert_eq!(
        matrix.facts[&ConnectionCapability::NativeTurnFacts].status,
        CapabilityStatus::Unknown
    );
    assert!(
        matrix.facts[&ConnectionCapability::SessionRestore]
            .reason
            .as_ref()
            .unwrap()
            .contains("disconnected")
    );
}

fn codex_steering_material() -> crate::agent_connectors::ConnectorLaunchMaterial {
    crate::agent_connectors::ConnectorLaunchMaterial {
        package: "@agentclientprotocol/codex-acp".into(),
        version: "2.6.0".into(),
        support: None,
    }
}

fn codex_steering_declaration(
    material: &crate::agent_connectors::ConnectorLaunchMaterial,
) -> Value {
    json!({
        "agentInfo": {"name": material.package, "version": material.version},
        "_meta": {"steering": {
            "supported": true, "contractVersion": 1,
            "boundary": "postModelRequest", "hostOwnedIdle": true
        }}
    })
}

#[test]
fn steering_matrix_reads_supported_unknown_identity_and_undeclared_separately() {
    let material = codex_steering_material();
    let supported = steering_fact(
        AcpProviderId::Codex,
        "codex",
        &codex_steering_declaration(&material),
        Some(&material),
    );
    assert_eq!(supported.status, CapabilityStatus::Supported);

    let undeclared = steering_fact(
        AcpProviderId::Codex,
        "codex",
        &json!({"agentInfo": {"name": material.package, "version": material.version}}),
        Some(&material),
    );
    assert_eq!(undeclared.status, CapabilityStatus::Unsupported);
    assert!(undeclared.reason.unwrap().contains("did not declare"));

    let unknown_identity = steering_fact(
        AcpProviderId::Codex,
        "codex",
        &codex_steering_declaration(&material),
        None,
    );
    assert_eq!(unknown_identity.status, CapabilityStatus::Unsupported);
    assert!(
        unknown_identity
            .reason
            .unwrap()
            .contains("artifact identity is unknown")
    );

    let mut mismatched = codex_steering_declaration(&material);
    mismatched["agentInfo"]["version"] = json!("2.5.0");
    let identity_mismatch =
        steering_fact(AcpProviderId::Codex, "codex", &mismatched, Some(&material));
    assert_eq!(identity_mismatch.status, CapabilityStatus::Unsupported);
    assert!(
        identity_mismatch
            .reason
            .unwrap()
            .contains("differs from the launched")
    );

    let foreign = steering_fact(
        AcpProviderId::Codex,
        "codex",
        &json!({"agentInfo": {"name": material.package, "version": material.version},
            "_meta": {"steering": {"supported": true, "contractVersion": 1,
                "boundary": "claudeHooks", "hostOwnedIdle": true}}}),
        Some(&material),
    );
    assert_eq!(foreign.status, CapabilityStatus::Unsupported);
}

#[test]
fn opencode_steering_is_supported_by_its_own_declaration() {
    let declared = json!({
        "agentInfo": {"name": "OpenCode", "version": "2.5.1"},
        "_meta": {"steering": {"supported": true}}
    });
    let fact = steering_fact(AcpProviderId::OpenCode, "opencode", &declared, None);
    assert_eq!(fact.status, CapabilityStatus::Supported);

    let undeclared = steering_fact(
        AcpProviderId::OpenCode,
        "opencode",
        &json!({"agentInfo": {"name": "OpenCode", "version": "2.5.1"}}),
        None,
    );
    assert_eq!(undeclared.status, CapabilityStatus::Unsupported);
    assert!(undeclared.reason.unwrap().contains("did not declare"));

    let unverified = steering_fact(AcpProviderId::Cursor, "cursor", &declared, None);
    assert_eq!(unverified.status, CapabilityStatus::Unsupported);
}

#[test]
fn upstream_codex_target_keeps_private_facts_unavailable() {
    let declared = json!({"agentInfo":{"version":"2.6.0"},"agentCapabilities":{
        "loadSession":true,"sessionCapabilities":{"resume":{}}}});
    let current =
        ConnectionCapabilities::negotiate(&declared, provider_definition(AcpProviderId::Codex));
    assert!(current.supports(ConnectionCapability::FullHistoryReplay));
    assert!(current.supports(ConnectionCapability::SessionRestore));
    assert!(!current.supports(ConnectionCapability::PaginatedHistory));
    assert!(!current.supports(ConnectionCapability::NativeTurnFacts));
    assert!(current.delivery_differences.is_empty());
}

#[test]
fn shared_history_extension_does_not_depend_on_vendor_identity() {
    let peer = json!({"agentCapabilities":{"promptCapabilities":{"image":true},"_meta":{
        "sdable.com/history-read":{"version":1,"pagination":{"version":1,"method":"_sdable/read-history"}}
    }}});
    let matrix =
        ConnectionCapabilities::negotiate(&peer, provider_definition(AcpProviderId::Custom));
    assert!(matrix.supports(ConnectionCapability::PromptImage));
    assert!(matrix.supports(ConnectionCapability::PaginatedHistory));
    assert!(!matrix.supports(ConnectionCapability::ExactTurnHistory));
    assert_eq!(matrix.actual_declaration, peer["agentCapabilities"]);
    assert!(matrix.target_declaration.is_null());
}

#[test]
fn claude_duration_does_not_claim_native_identity_and_unknown_version_stays_unknown() {
    let result = json!({"agentInfo":{"version":"0.79.0"},"agentCapabilities":{"loadSession":true}});
    let matrix =
        ConnectionCapabilities::negotiate(&result, provider_definition(AcpProviderId::Claude));
    assert!(matrix.supports(ConnectionCapability::NativeDuration));
    assert!(matrix.supports(ConnectionCapability::Elicitation));
    assert!(!matrix.supports(ConnectionCapability::NativeTurnFacts));
    assert!(!matrix.supports(ConnectionCapability::PaginatedHistory));
    assert!(matrix.supports(ConnectionCapability::FullHistoryReplay));
    let unknown = ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{"loadSession":true}}),
        provider_definition(AcpProviderId::Claude),
    );
    assert_eq!(
        unknown.facts[&ConnectionCapability::NativeDuration].status,
        CapabilityStatus::Unknown
    );
    assert!(unknown.supports(ConnectionCapability::FullHistoryReplay));
}

#[test]
fn live_query_uses_exact_connection_and_disconnect_does_not_erase_declaration() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("capabilities.mjs");
    std::fs::write(
        &script,
        r#"
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r = JSON.parse(line);
 if (r.method !== 'initialize') throw Error('query must not send a request');
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,
 agentInfo:{name:'fixture',version:'actual'},agentCapabilities:{loadSession:true}}})+'\n');
});
"#,
    )
    .unwrap();
    let mut config = direct_acp_launch_config(
        "custom",
        "fixture",
        AcpProviderId::Custom,
        Some(Path::new("node")),
        Path::new("node"),
        &root.path().join("unused"),
    );
    config.args = vec![script.into_os_string()];
    config.current_dir = root.path().to_path_buf();
    let controller = SessionController::default();
    let host =
        Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
    let server = host
        .ensure_session_server("session", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("custom".into(), host);
    let before = controller.connection_capabilities("custom").unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].instance_id, server.process.instance_id);
    assert_eq!(before[0].session_id, "session");
    assert!(
        before[0]
            .capabilities
            .supports(ConnectionCapability::SessionRestore)
    );
    server.alive.store(false, Ordering::Release);
    let after = controller.connection_capabilities("custom").unwrap();
    assert_eq!(
        after[0].capabilities.facts[&ConnectionCapability::SessionRestore].status,
        CapabilityStatus::Failed
    );
    assert_eq!(
        after[0].capabilities.facts[&ConnectionCapability::NativeDuration].status,
        CapabilityStatus::Unknown
    );
    assert_eq!(
        after[0].capabilities.actual_declaration,
        before[0].capabilities.actual_declaration
    );
    assert!(
        controller
            .connection_capabilities("absent")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn finite_probe_records_failure_and_retry_without_reviving_closed_or_unsupported() {
    let mut matrix = ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{"loadSession":true}}),
        provider_definition(AcpProviderId::Custom),
    );
    let before = matrix.facts.clone();
    assert!(matrix.record_probe(
        ConnectionCapability::ModelDiscovery,
        CapabilityFact::failed("probe failed", "actual probe")
    ));
    assert!(matrix.record_probe(
        ConnectionCapability::ModelDiscovery,
        CapabilityFact::supported("actual retry")
    ));
    assert!(matrix.supports(ConnectionCapability::ModelDiscovery));
    for (key, value) in &before {
        if *key != ConnectionCapability::ModelDiscovery {
            assert_eq!(&matrix.facts[key], value);
        }
    }
    assert!(!matrix.record_probe(
        ConnectionCapability::ManagedDelegation,
        CapabilityFact::supported("unverified")
    ));
    assert_eq!(
        matrix.facts[&ConnectionCapability::ManagedDelegation].status,
        CapabilityStatus::Unsupported
    );
    matrix.transport_failed("closed");
    assert!(!matrix.record_probe(
        ConnectionCapability::ModelDiscovery,
        CapabilityFact::supported("late success")
    ));
    assert!(matrix.record_probe(
        ConnectionCapability::NativeTurnFacts,
        CapabilityFact::failed("first probe disconnected", "actual probe")
    ));
    assert_eq!(
        matrix.facts[&ConnectionCapability::NativeTurnFacts].status,
        CapabilityStatus::Failed
    );
}

fn image_model(id: &str, modalities: &[&str]) -> crate::agents::AgentModelOption {
    crate::agents::AgentModelOption {
        provider_id: None,
        id: id.into(),
        name: id.into(),
        description: None,
        is_default: false,
        input_modalities: modalities
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
        image_input: Default::default(),
        default_reasoning_effort: None,
        supported_reasoning_efforts: Vec::new(),
        default_service_tier: None,
        supported_service_tiers: Vec::new(),
    }
}

fn image_capable_connection(image: bool) -> ConnectionCapabilities {
    ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{"promptCapabilities":{"image":image}}}),
        provider_definition(AcpProviderId::Custom),
    )
}

fn prompt_image_status(connection: &ConnectionCapabilities) -> Option<CapabilityStatus> {
    connection
        .facts
        .get(&ConnectionCapability::PromptImage)
        .map(|fact| fact.status)
}

#[test]
fn image_input_combines_connection_support_with_model_declaration() {
    let supported = prompt_image_status(&image_capable_connection(true));
    let unsupported = prompt_image_status(&image_capable_connection(false));

    assert!(
        image_input_eligibility(supported, &image_model("unknown", &[])).accepted,
        "unknown model modalities stay open when the connection declares image support"
    );
    assert!(
        image_input_eligibility(supported, &image_model("vision", &["text", "image"])).accepted
    );

    let excluded = image_input_eligibility(supported, &image_model("text-only", &["text"]));
    assert!(!excluded.accepted);
    assert!(excluded.reason.unwrap().contains("text-only"));

    let unavailable = image_input_eligibility(unsupported, &image_model("unknown", &[]));
    assert!(!unavailable.accepted);
    assert!(unavailable.reason.unwrap().contains("does not advertise"));

    let unconfirmed = image_input_eligibility(None, &image_model("unknown", &[]));
    assert!(!unconfirmed.accepted);
    assert!(unconfirmed.reason.unwrap().contains("has not advertised"));
}

#[test]
fn image_input_recomputes_after_model_or_connection_change() {
    let connection = prompt_image_status(&image_capable_connection(true));
    let unknown = image_model("unknown", &[]);
    let text_only = image_model("text-only", &["text"]);
    assert!(image_input_eligibility(connection, &unknown).accepted);
    assert!(!image_input_eligibility(connection, &text_only).accepted);

    let rebuilt = prompt_image_status(&image_capable_connection(false));
    assert!(!image_input_eligibility(rebuilt, &unknown).accepted);
    assert!(image_input_eligibility(connection, &unknown).accepted);
}

#[test]
fn host_admission_rejects_images_without_a_current_connection_declaration() {
    let controller = SessionController::default();
    let model = image_model("unknown", &[]);
    let eligible = controller
        .image_input_eligibility("custom", Some(&model))
        .unwrap();
    assert!(!eligible.accepted);
    assert!(eligible.reason.unwrap().contains("has not advertised"));
    assert!(
        controller
            .image_input_eligibility("custom", None)
            .unwrap()
            .reason
            .unwrap()
            .contains("not in the current catalog")
    );
}

fn metadata_with_model(
    model: crate::agents::AgentModelOption,
) -> crate::agents::AgentMetadataCache {
    use crate::agents::{
        AgentMetadataCache, AgentMetadataEntry, AgentProbe, AgentProbeState,
        AgentRuntimeFingerprint,
    };
    let mut cache = AgentMetadataCache::default();
    cache.entries.insert(
        "custom".into(),
        AgentMetadataEntry {
            adapter: "custom".into(),
            runtime_fingerprint: AgentRuntimeFingerprint {
                agent: "custom".into(),
                runtime: "acp".into(),
            },
            probe: AgentProbe {
                id: "custom".into(),
                name: "Fixture".into(),
                runtime_contract: "acp".into(),
                state: AgentProbeState::Ready,
                executable_path: None,
                version: None,
                account: None,
                account_signed_in: false,
                account_authentication_checked: false,
                account_authentication_detail: None,
                api_key_stored: false,
                authenticated: false,
                auth_method: None,
                chat_capable: true,
                custom_path: true,
                detail: None,
            },
            models: vec![model],
            executable_path: "/fixture/agent".into(),
            version: "1".into(),
            version_major: Some(1),
            validated_at_ms: 1,
        },
    );
    cache
}

#[test]
fn host_admission_bypasses_empty_images_and_rejects_with_a_reason() {
    let controller = SessionController::default();
    let metadata = metadata_with_model(image_model("unknown", &[]));
    assert!(admit_image_input(&controller, &metadata, "custom", "unknown", &[]).is_ok());
    let image = ["data:image/png;base64,AA==".to_string()];
    let rejected = admit_image_input(&controller, &metadata, "custom", "unknown", &image)
        .unwrap_err()
        .as_error()
        .to_string();
    assert!(rejected.contains("has not advertised"));
    let missing = admit_image_input(&controller, &metadata, "custom", "absent", &image)
        .unwrap_err()
        .as_error()
        .to_string();
    assert!(missing.contains("not in the current catalog"));
}

#[test]
fn image_eligibility_follows_the_most_recent_connection_declaration() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("prompt-image.mjs");
    std::fs::write(
        &script,
        r#"
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r = JSON.parse(line);
 if (r.method !== 'initialize') throw Error('unexpected request');
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,
  agentInfo:{name:'fixture',version:'actual'},
  agentCapabilities:{promptCapabilities:{image: process.env.PROMPT_IMAGE === '1'}}}})+'\n');
});
"#,
    )
    .unwrap();
    let controller = SessionController::default();
    let model = image_model("unknown", &[]);
    let mut hosts = Vec::new();
    for (index, image) in [true, false, true].into_iter().enumerate() {
        let mut config = direct_acp_launch_config(
            "custom",
            "fixture",
            AcpProviderId::Custom,
            Some(Path::new("node")),
            Path::new("node"),
            &root.path().join("unused"),
        );
        config.args = vec![script.clone().into_os_string()];
        config.current_dir = root.path().to_path_buf();
        config
            .environment
            .insert("PROMPT_IMAGE".into(), if image { "1" } else { "0" }.into());
        let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap();
        host.ensure_session_server(
            &format!("session-{index}"),
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
        let eligibility = controller
            .image_input_eligibility("custom", Some(&model))
            .unwrap();
        assert_eq!(
            eligibility.accepted, image,
            "connection {index} must use its own prompt image declaration"
        );
        hosts.push(host);
    }
    drop(hosts);
    let _ = controller.force_close_agent_connections(Duration::from_secs(2));
}
