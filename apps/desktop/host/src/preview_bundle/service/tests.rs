#![cfg(test)]
use super::*;

#[test]
fn operation_guard_releases_its_lock_even_with_duplicated_descriptor() {
    let root = tempfile::tempdir().unwrap();
    let registry = PreviewBundleRegistry::from_configuration(
        root.path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let first = registry.service_guard(false).unwrap();
    let descriptor = first.0.try_clone().unwrap();
    let second = registry.service_guard(false).unwrap();
    assert!(registry.service_guard(true).is_err());
    drop(first);
    assert!(registry.service_guard(true).is_err());
    drop(second);
    let exclusive = registry.service_guard(true).unwrap();
    assert!(registry.service_guard(false).is_err());
    drop(exclusive);
    assert!(registry.service_guard(false).is_ok());
    drop(descriptor);
}
