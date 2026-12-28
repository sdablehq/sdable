#![cfg(test)]
use super::*;

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises production async Service protocol"
)]
#[test]
fn async_bundle_validation_preserves_failure_and_explicit_retry() {
    let root = tempfile::tempdir().unwrap();
    let (registry, node, _, service) = fixture(root.path());
    tauri::async_runtime::block_on(async {
        for fail in [false, true, false] {
            let result = call(
                &registry,
                &node,
                &service.bundle,
                json!({"action":"validate","arguments":{"fail":fail}}),
                Duration::from_secs(5),
            )
            .await;
            assert_eq!(result.is_err(), fail);
            if fail {
                assert!(
                    result
                        .unwrap_err()
                        .as_error()
                        .to_string()
                        .contains("test failure")
                );
            }
        }
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "Locate the actual Node binary for subprocess fixtures"
)]
pub(crate) fn node_executable() -> PathBuf {
    let node = Command::new("node")
        .args(["-p", "process.execPath"])
        .output()
        .unwrap();
    assert!(node.status.success());
    let path = PathBuf::from(String::from_utf8(node.stdout).unwrap().trim());
    assert!(path.is_absolute() && path.is_file());
    path
}

pub(crate) fn fixture(
    root: &Path,
) -> (
    PreviewBundleRegistry,
    PathBuf,
    AttemptServiceBinding,
    ProjectServiceDefinition,
) {
    let registry = PreviewBundleRegistry::from_configuration(
        root.join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let service = crate::preview_provider::tests::service();
    let mut binding = crate::preview_provider::tests::binding(root, "freeze");
    let orchestration_directory = root.join("tilt/generation-freeze");
    fs::create_dir_all(&orchestration_directory).unwrap();
    binding.orchestration_directory = Some(orchestration_directory);
    let directory = root.join("bundles/web/2.0.0");
    fs::create_dir_all(directory.join("service-bundle")).unwrap();
    fs::write(
        directory.join("manifest.json"),
        json!({"id":"web","version":"2.0.0","sha256":"a".repeat(64),"protocolVersion":1,"serviceProtocol":{"protocolVersion":1,"resourceProtocolVersion":1},"entry":"service-bundle/entry.mjs"}).to_string(),
    )
    .unwrap();
    fs::write(
        directory.join("service-bundle/protocol.json"),
        r#"{"protocolVersion":1,"resourceProtocolVersion":1}"#,
    )
    .unwrap();
    fs::write(directory.join("service-bundle/entry.mjs"),r#"let input='';for await(const c of process.stdin)input+=c;const r=JSON.parse(input);if(r.arguments?.fail){process.stderr.write('test failure');process.exit(1);}console.log(JSON.stringify({protocolVersion:1,result:{state:r.action==='start'?'ready':'stopped',endpoint:null}}));"#).unwrap();
    fs::write(
        directory.join("bundle-materials.json"),
        json!({
            "schemaVersion":1,"id":"web","entry":"service-bundle/entry.mjs",
            "requiredFiles":["service-bundle/entry.mjs","service-bundle/protocol.json"]
        })
        .to_string(),
    )
    .unwrap();
    crate::preview_bundle::PreviewBundleRegistry::seed_test_installation(
        &root.join("bundles"),
        crate::preview_bundle::PreviewBundleId::Web,
        "2.0.0",
        &[],
        &"a".repeat(64),
    );

    (registry, node_executable(), binding, service)
}

#[test]
fn stopped_generation_cannot_restart_and_late_old_receipt_cannot_settle_new_run() {
    let root = tempfile::tempdir().unwrap();
    let (registry, node, binding, mut service) = fixture(root.path());
    execute_blocking(
        &registry,
        root.path(),
        &node,
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
    )
    .unwrap();
    let directory = run_directory(root.path(), &binding);
    let original = fs::read(directory.join("service.json")).unwrap();
    execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "stop",
        json!({}),
        json!([]),
        |_| panic!("resource cleanup must not call the Bundle transport"),
    )
    .unwrap();
    assert_eq!(
        crate::resource_owner::inspect(&directory)
            .unwrap()
            .unwrap()
            .phase,
        crate::resource_owner::ResourcePhase::Stopped
    );
    let same_generation_restart = execute_with(
        &registry,
        root.path(),
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |_| panic!("stopped generation must not be reused"),
    )
    .unwrap_err();
    assert!(
        same_generation_restart
            .as_error()
            .to_string()
            .contains("generation")
    );
    assert_eq!(fs::read(directory.join("service.json")).unwrap(), original);

    service.configuration.configuration = json!({"changed":true});
    let mut next_binding = binding.clone();
    let next_orchestration = root.path().join("tilt/generation-next");
    fs::create_dir_all(&next_orchestration).unwrap();
    next_binding.orchestration_directory = Some(next_orchestration);
    execute_with(
        &registry,
        root.path(),
        &next_binding,
        &service,
        "start",
        json!({}),
        json!([]),
        |request| {
            assert_eq!(request["action"], "start");
            Ok(json!({"state":"ready","endpoint":null}))
        },
    )
    .unwrap();
    fs::write(directory.join("settled.json"), br#"{"stopped":true}"#).unwrap();
    assert!(occupied_bundle_ids(root.path()).unwrap().contains("web"));
    assert_eq!(
        crate::resource_owner::inspect(&directory)
            .unwrap()
            .unwrap()
            .phase,
        crate::resource_owner::ResourcePhase::Prepared
    );
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root awaits the async production owner"
)]
fn exact_bundle_and_cross_process_uninstall_guard_fail_closed() {
    let root = tempfile::tempdir().unwrap();
    let (registry, node, binding, service) = fixture(root.path());
    let mut wrong = service.bundle.clone();
    wrong.digest = "b".repeat(64);
    assert!(registry.service_entry(&wrong).is_err());
    let guard = registry.service_guard(false).unwrap();
    assert!(registry.service_guard(true).is_err());
    drop(guard);
    execute_blocking(
        &registry,
        root.path(),
        &node,
        &binding,
        &service,
        "start",
        json!({}),
        json!([]),
    )
    .unwrap();
    let status = sdable_core::node_runtime::NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some(node.to_string_lossy().into_owned()),
        version: Some("v22.0.0".into()),
        minimum_version: "22.0.0".into(),
        source: None,
        npm: None,
    };
    let error = tauri::async_runtime::block_on(registry.uninstall(
        crate::preview_bundle::PreviewBundleId::Web,
        &status,
        |id| {
            if occupied_bundle_ids(root.path())?.contains(id.as_str()) {
                return Err("Bundle is referenced by an unsettled Service run".into());
            }
            Ok(())
        },
    ))
    .unwrap_err();
    assert!(
        error.as_error().to_string().contains("unsettled"),
        "{error}",
        error = error.as_error()
    );
}
