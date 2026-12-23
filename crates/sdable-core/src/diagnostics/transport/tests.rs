#![cfg(test)]
use super::*;
use crate::error_catalog::ErrorScope;

#[test]
fn rehydration_preserves_unknown_data_and_appends_new_failure_evidence() {
    for raw in [
        json!(null),
        json!([1, {"unknown":"value"}]),
        json!({"scopes":"foreign","handlingErrors":7}),
    ] {
        let original =
            ScopedError::from_diagnostics(ErrorCode::new(40001), raw.clone(), "original");
        assert_eq!(original.diagnostic_data(), raw);
        let mut propagated = ErrorScope::named("agentTurnFailed").propagate(original);
        propagated
            .handling_failed(ErrorScope::named("errorHandlingFailed").message("write denied"));
        let data = propagated.diagnostic_data();
        assert_eq!(data["upstreamData"], raw);
        assert_eq!(data["scopes"][0]["scenario"], "agentTurnFailed");
        assert_eq!(
            data["handlingErrors"][0]["data"]["technicalDetail"],
            "write denied"
        );
        assert_eq!(propagated.code.get(), 40001);
        let minimal = propagated.minimal_diagnostic_data();
        assert_eq!(minimal["upstreamData"], raw);
        assert_eq!(minimal["scopes"][0]["scenario"], "agentTurnFailed");
        assert_eq!(
            minimal["handlingErrors"][0]["data"]["technicalDetail"],
            "write denied"
        );
    }
}

#[test]
fn transported_sources_and_context_survive_wrapping_after_restart() {
    let raw = json!({
        "context":{"expected":1,"actual":2},
        "sources":[{"name":"SqliteError","message":"database locked","code":"BUSY","extra":true}],
        "scopes":[{"module":"change","scenario":"revision"}],
        "handlingErrors":[{"code":90508,"data":{"context":{"phase":"rollback"}}}],
        "unrecognized":{"retain":true}
    });
    let original =
        ScopedError::from_diagnostics(ErrorCode::new(40001), raw.clone(), "stale revision");
    let wrapped = ErrorInput::from(original).context("Could not restore the operation");
    let mut outer = ErrorScope::named("agentTurnFailed").capture(wrapped);
    outer.handling_failed(
        ErrorScope::named("errorHandlingFailed").source(std::io::Error::other("disk full")),
    );
    let data = outer.diagnostic_data();
    assert_eq!(data["context"], raw["context"]);
    assert_eq!(data["unrecognized"], raw["unrecognized"]);
    assert_eq!(
        data["sources"].as_array().unwrap().last().unwrap(),
        &raw["sources"][0]
    );
    assert!(
        data["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"] == "Could not restore the operation")
    );
    assert_eq!(data["handlingErrors"][0], raw["handlingErrors"][0]);
    assert_eq!(data["handlingErrors"].as_array().unwrap().len(), 2);
    assert_eq!(outer.code.get(), 40001);
}

#[test]
fn transport_preserves_supplied_identity_and_does_not_backfill_history() {
    let current = json!({"errorId":"occurrence-1","context":{"phase":"run"}});
    let restored = ScopedError::from_diagnostics(ErrorCode::new(40001), current.clone(), "failed");
    assert_eq!(restored.error_id(), Some("occurrence-1"));
    assert_eq!(restored.diagnostic_data(), current);

    let historical = json!({"context":{"phase":"old"},"sources":[{"message":"old cause"}]});
    let restored = ScopedError::from_diagnostics(ErrorCode::new(40001), historical.clone(), "old");
    assert_eq!(restored.error_id(), None);
    assert_eq!(restored.diagnostic_data(), historical);
    let propagated = ErrorScope::named("agentTurnFailed").propagate(restored);
    assert!(propagated.diagnostic_data().get("errorId").is_none());
}

#[test]
fn minimal_transport_preserves_source_identity_and_propagation() {
    let primary = ErrorScope::named("previewIntegrationProtocol").message("invalid response");
    let raw = primary.diagnostic_data();
    let restored = ScopedError::from_diagnostics(primary.code, raw.clone(), "invalid response");
    let mut propagated = ErrorScope::named("agentTurnFailed").propagate(restored);
    propagated.handling_failed(ErrorScope::named("errorHandlingFailed").message("write denied"));
    let data = propagated.minimal_diagnostic_data();
    assert_eq!(data["errorId"], raw["errorId"]);
    assert_eq!(data["module"], raw["module"]);
    assert_eq!(data["scenario"], raw["scenario"]);
    assert_eq!(data["scopes"][0], raw["scopes"][0]);
    assert_eq!(data["scopes"][1]["scenario"], "agentTurnFailed");
    assert_eq!(
        data["handlingErrors"][0]["data"]["technicalDetail"],
        "write denied"
    );
    assert_eq!(data["projectionIncomplete"], true);

    let historical = ScopedError::from_diagnostics(primary.code, json!({"context":{}}), "old");
    let historical = ErrorScope::named("agentTurnFailed").propagate(historical);
    let data = historical.minimal_diagnostic_data();
    assert!(data.get("errorId").is_none());
    assert!(data.get("module").is_none());
    assert!(data.get("scenario").is_none());
}

#[test]
fn diagnostic_envelopes_roundtrip_opaque_foreign_data_without_backfilling_identity() {
    use crate::error::diagnostic_contract::DiagnosticEnvelope;
    for data in [
        json!(null),
        json!(7),
        json!([true,{"foreign":{"v":1}}]),
        json!({"extension":{"vendor":true}}),
    ] {
        let wire = json!({"code":40001,"data":data,"message":"failed"});
        let typed: DiagnosticEnvelope = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(typed).unwrap(), wire);
        let restored = ScopedError::from_diagnostics(ErrorCode::new(40001), data.clone(), "failed");
        assert_eq!(restored.diagnostic_data(), data);
        assert!(restored.error_id().is_none());
    }
}

#[test]
fn emergency_losses_add_observations_without_overwriting_foreign_loss_fields() {
    let raw = json!({"diagnosticLosses":{"vendor":"opaque"},"sources":[]});
    let error = ScopedError::from_diagnostics(ErrorCode::new(40001), raw.clone(), "historical");
    assert_eq!(error.diagnostic_data(), raw);
    let emergency = error.minimal_diagnostic_data();
    assert_eq!(emergency["upstreamData"], raw);
    assert_eq!(
        emergency["diagnosticLosses"][0]["reason"],
        "emergencyProjection"
    );
}
