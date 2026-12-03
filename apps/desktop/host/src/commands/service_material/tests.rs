#![cfg(test)]
use super::*;

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises the real async Bundle validation producer"
)]
#[test]
fn execution_resolver_validates_current_bundle_with_the_provided_node() {
    let root = tempfile::tempdir().unwrap();
    let (bundles, node, _, mut saved) = crate::service_bundle::tests::fixture(root.path());
    std::fs::write(root.path().join("bundles/web/2.0.0/service-bundle/entry.mjs"), r#"let input='';for await(const c of process.stdin)input+=c;const r=JSON.parse(input);if(r.action!=='validate')process.exit(2);console.log(JSON.stringify({protocolVersion:1,result:{presentation:'embeddedWeb',timeoutSeconds:42}}));"#).unwrap();
    saved.bundle.version = "1.0.0".into();
    saved.timeout_seconds = 120;
    let before = saved.clone();
    let resolved =
        tauri::async_runtime::block_on(resolve_current_service_with_node(&bundles, &saved, &node))
            .unwrap();
    assert_eq!(resolved.bundle.version, "2.0.0");
    assert_eq!(resolved.timeout_seconds, 42);
    assert_eq!(
        resolved.presentation,
        Some(sdable_core::runtime_instance::RuntimePresentationKind::EmbeddedWeb)
    );
    assert_eq!(saved, before);
    let error = tauri::async_runtime::block_on(resolve_current_service_with_node(
        &bundles,
        &saved,
        &root.path().join("missing-node"),
    ))
    .unwrap_err();
    assert!(
        error.find_source::<std::io::Error>().is_some(),
        "the provided Node command is actually used"
    );
}
