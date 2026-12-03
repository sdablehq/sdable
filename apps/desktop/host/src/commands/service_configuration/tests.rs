#![cfg(test)]
use super::*;

#[test]
fn configuration_intent_rejects_read_envelope_and_derived_fields() {
    let input = serde_json::json!({"name":"Web", "bundleId":"web", "configuration":{"start":"npm run dev"}});
    assert!(serde_json::from_value::<ServiceConfigurationInput>(input.clone()).is_ok());
    for (field, value) in [
        (
            "bundle",
            serde_json::json!({"id":"web","version":"1.0.0","digest":"a".repeat(64)}),
        ),
        ("formatVersion", serde_json::json!(1)),
        ("presentation", serde_json::json!("embeddedWeb")),
        ("timeoutSeconds", serde_json::json!(120)),
        ("dependsOnServiceIds", serde_json::json!(["backend"])),
        ("version", serde_json::json!("1.0.0")),
        ("digest", serde_json::json!("a".repeat(64))),
    ] {
        let mut old = input.clone();
        old[field] = value;
        assert!(
            serde_json::from_value::<ServiceConfigurationInput>(old).is_err(),
            "accepted {field}"
        );
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises real Bundle producer"
)]
#[test]
fn configuration_intent_resolves_current_bundle_and_derives_metadata() {
    let root = tempfile::tempdir().unwrap();
    let (bundles, node, _, saved) = crate::service_bundle::tests::fixture(root.path());
    std::fs::write(root.path().join("bundles/web/2.0.0/service-bundle/entry.mjs"), r#"let input='';for await(const c of process.stdin)input+=c;const r=JSON.parse(input);if(r.action!=='validate'||r.dependencyIds[0]!=='backend')process.exit(2);console.log(JSON.stringify({protocolVersion:1,result:{presentation:'embeddedWeb',timeoutSeconds:42}}));"#).unwrap();
    let input = ServiceConfigurationInput {
        name: "Web".into(),
        bundle_id: "web".into(),
        configuration: saved.configuration.configuration,
    };
    let resolved = tauri::async_runtime::block_on(resolve_configuration_input_with_node(
        &bundles,
        &node,
        input,
        vec![sdable_core::runtime::ServiceId::parse("backend").unwrap()],
    ))
    .unwrap();
    assert_eq!(resolved.bundle.version, "2.0.0");
    assert_eq!(resolved.timeout_seconds, 42);
    assert_eq!(
        resolved.presentation,
        Some(sdable_core::runtime_instance::RuntimePresentationKind::EmbeddedWeb)
    );
    assert_eq!(resolved.depends_on_service_ids[0].as_str(), "backend");
}
