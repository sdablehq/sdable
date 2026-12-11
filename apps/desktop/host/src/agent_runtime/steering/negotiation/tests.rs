#![cfg(test)]
use super::*;
use crate::agent_connectors::{ConnectorCandidate, ConnectorVerification};
use crate::agent_runtime::provider_capabilities::adapter_provider;
use serde_json::json;

fn material(adapter: &str) -> ConnectorLaunchMaterial {
    let package = crate::agent_connectors::npm_directory::managed_package(adapter).unwrap();
    ConnectorLaunchMaterial {
        package: package.into(),
        version: "1.12.0-sdable.4".into(),
        support: None,
    }
}

fn boundary(adapter: &str) -> &'static str {
    match adapter {
        "codex" => "postModelRequest",
        "claude" => "claudeHooks",
        other => panic!("unexpected adapter {other}"),
    }
}

fn initialize(adapter: &str, material: &ConnectorLaunchMaterial) -> Value {
    json!({
        "agentInfo": {"name": material.package, "version": material.version},
        "_meta": {"steering": {"contractVersion": 1, "supported": true, "hostOwnedIdle": true, "boundary": boundary(adapter)}}
    })
}

fn negotiate(
    adapter: &str,
    result: &Value,
    installed: Option<&ConnectorLaunchMaterial>,
) -> Result<(), SteeringUnavailable> {
    negotiated_steering(
        adapter_provider(adapter).unwrap(),
        adapter,
        result,
        installed,
    )
}

#[test]
fn historical_version_evidence_does_not_grant_or_revoke_the_current_contract() {
    for adapter in ["claude"] {
        let mut installed = material(adapter);
        let response = initialize(adapter, &installed);
        assert!(negotiate(adapter, &response, Some(&installed)).is_ok());
        for verified_against in [
            None,
            Some(vec![]),
            Some(vec![ConnectorVerification {
                host_version: "previous-recorded-host".into(),
                client_version: "previous-recorded-client".into(),
                capabilities: vec!["steering".into()],
                evidence: "fixture:historical-observation".into(),
            }]),
            Some(vec![ConnectorVerification {
                host_version: env!("CARGO_PKG_VERSION").into(),
                client_version: "current-client".into(),
                capabilities: vec![],
                evidence: String::new(),
            }]),
        ] {
            installed.support = Some(ConnectorCandidate {
                adapter: adapter.into(),
                package: installed.package.clone(),
                version: installed.version.clone(),
                source: "fixture:installed".into(),
                catalog_sha256: "fixture".into(),
                integrity: "fixture".into(),
                upstream_version: None,
                selected_client: None,
                verified_against,
            });
            let before = installed.support.clone();
            assert!(negotiate(adapter, &response, Some(&installed)).is_ok());
            assert_eq!(installed.support, before, "Audit facts are not rewritten");
            let mut missing = response.clone();
            missing["_meta"] = json!({});
            assert_eq!(
                negotiate(adapter, &missing, Some(&installed)),
                Err(SteeringUnavailable::NotDeclared)
            );
        }
    }
}

#[test]
fn raw_upstream_steering_never_authorizes_mid_generation_delivery() {
    for adapter in ["codex", "claude"] {
        let installed = material(adapter);
        let mut response = initialize(adapter, &installed);
        assert!(negotiate(adapter, &response, Some(&installed)).is_ok());
        response["_meta"]["steering"]["contractVersion"] = json!(2);
        assert_eq!(
            negotiate(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
        response["_meta"]["steering"] =
            json!({"contractVersion":1, "supported":true, "hostOwnedIdle":true});
        assert_eq!(
            negotiate(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
        response = initialize(adapter, &installed);
        response["_meta"]["steering"]["hostOwnedIdle"] = json!(false);
        assert_eq!(
            negotiate(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::IdleNotHostOwned)
        );
    }
}

#[test]
fn a_same_shape_declaration_is_only_valid_for_the_adapter_that_declared_it() {
    for adapter in ["codex", "claude"] {
        let installed = material(adapter);
        let mut response = initialize(adapter, &installed);
        response["_meta"]["steering"]["boundary"] = json!(boundary(if adapter == "codex" {
            "claude"
        } else {
            "codex"
        }));
        assert_eq!(
            negotiate(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
    }
}

#[test]
fn current_package_identity_is_required_even_when_the_peer_declares_the_contract() {
    let installed = material("codex");
    let response = initialize("codex", &installed);
    assert_eq!(
        negotiate("codex", &response, None),
        Err(SteeringUnavailable::MaterialUnknown)
    );
    for identity in [
        json!({"name":"@sdable/codex-acp","version":installed.version}),
        json!({"name":installed.package,"version":"1.12.0-sdable.3"}),
        Value::Null,
    ] {
        let mut invalid = response.clone();
        invalid["agentInfo"] = identity;
        assert_eq!(
            negotiate("codex", &invalid, Some(&installed)),
            Err(SteeringUnavailable::IdentityMismatch)
        );
    }
    assert!(negotiate("cursor", &response, Some(&installed)).is_err());
}

#[test]
fn opencode_steering_reads_its_own_native_declaration_without_a_managed_connector() {
    let declared = json!({
        "agentInfo": {"name": "OpenCode", "version": "2.5.1"},
        "_meta": {"steering": {"supported": true}}
    });
    assert!(negotiate("opencode", &declared, None).is_ok());
    assert_eq!(
        negotiate(
            "opencode",
            &json!({"agentInfo": {"name": "OpenCode", "version": "2.5.1"}}),
            None
        ),
        Err(SteeringUnavailable::NotDeclared)
    );
    assert!(negotiate("cursor", &declared, None).is_err());
}
