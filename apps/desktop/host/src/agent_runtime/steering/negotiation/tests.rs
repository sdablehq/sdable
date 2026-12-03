#![cfg(test)]
use super::*;
use crate::agent_connectors::{ConnectorCandidate, ConnectorVerification};
use serde_json::json;

fn material(adapter: &str) -> ConnectorLaunchMaterial {
    let package = crate::agent_connectors::npm_directory::managed_package(adapter).unwrap();
    ConnectorLaunchMaterial {
        package: package.into(),
        version: "1.12.0-sdable.4".into(),
        support: None,
    }
}

fn initialize(material: &ConnectorLaunchMaterial) -> Value {
    json!({
        "agentInfo": {"name": material.package, "version": material.version},
        "_meta": {"steering": {"contractVersion": 1, "supported": true, "hostOwnedIdle": true, "boundary":"nativeHook", "hostCommit":true}}
    })
}

#[test]
fn historical_version_evidence_does_not_grant_or_revoke_the_current_contract() {
    for adapter in ["claude"] {
        let mut installed = material(adapter);
        let response = initialize(&installed);
        assert!(negotiated_steering(adapter, &response, Some(&installed)).is_ok());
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
            assert!(negotiated_steering(adapter, &response, Some(&installed)).is_ok());
            assert_eq!(installed.support, before, "Audit facts are not rewritten");
            let mut missing = response.clone();
            missing["_meta"] = json!({});
            assert_eq!(
                negotiated_steering(adapter, &missing, Some(&installed)),
                Err(SteeringUnavailable::NotDeclared)
            );
        }
    }
}

#[test]
fn raw_upstream_steering_never_authorizes_mid_generation_delivery() {
    for adapter in ["codex", "claude"] {
        let installed = material(adapter);
        let mut response = initialize(&installed);
        assert!(negotiated_steering(adapter, &response, Some(&installed)).is_ok());
        response["_meta"]["steering"]["contractVersion"] = json!(2);
        assert_eq!(
            negotiated_steering(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
        response["_meta"]["steering"] =
            json!({"contractVersion":1, "supported":true, "hostOwnedIdle":true});
        assert_eq!(
            negotiated_steering(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
        response = initialize(&installed);
        response["_meta"]["steering"]["hostCommit"] = json!(false);
        assert_eq!(
            negotiated_steering(adapter, &response, Some(&installed)),
            Err(SteeringUnavailable::ContractUnsupported)
        );
    }
}

#[test]
fn current_package_identity_is_required_even_when_the_peer_declares_the_contract() {
    let installed = material("codex");
    let response = initialize(&installed);
    assert_eq!(
        negotiated_steering("codex", &response, None),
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
            negotiated_steering("codex", &invalid, Some(&installed)),
            Err(SteeringUnavailable::IdentityMismatch)
        );
    }
    for adapter in ["claude", "opencode", "cursor"] {
        assert!(negotiated_steering(adapter, &response, Some(&installed)).is_err());
    }
}
