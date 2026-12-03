#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Finite fixture exercises the existing async Bundle protocol admission."
)]
use super::*;

#[test]
fn runtime_actions_cannot_omit_workspace_to_use_the_shared_configuration_path() {
    let root = tempfile::tempdir().unwrap();
    let (registry, node, _, service) = tests::fixture(root.path());
    tauri::async_runtime::block_on(async {
        for action in ["start", "releaseComputer"] {
            let result = call(
                &registry,
                &node,
                &service.bundle,
                json!({"action":action}),
                Duration::from_secs(5),
            )
            .await;
            let error = result.unwrap_err();
            let scoped = error
                .find_source::<sdable_core::error::ScopedError>()
                .unwrap();
            assert_eq!(
                scoped.code,
                sdable_core::error::ErrorScope::named("previewIntegrationProtocol")
                    .descriptor()
                    .code
            );
            assert!(scoped.technical_detail.contains("bound workspace"));
        }
    });
}
