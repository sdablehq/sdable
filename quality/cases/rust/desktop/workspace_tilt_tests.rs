#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    runtime::*,
};
use std::{
    io::{Read, Write},
    net::TcpStream,
};

pub(super) fn fixture(root: &Path, label: &str) -> RunSpec {
    fixture_for_bundle(
        root,
        label,
        ServiceBundleReference {
            id: "web".into(),
            version: "2.0.0".into(),
            digest: "a".repeat(64),
        },
    )
}

fn fixture_for_bundle(root: &Path, label: &str, bundle: ServiceBundleReference) -> RunSpec {
    let workspace = root.join(label);
    fs::create_dir_all(&workspace).unwrap();
    fs::write(workspace.join("server.mjs"), "import http from 'node:http'; console.log(process.env.MARKER); http.createServer((req,res)=>res.end(process.env.MARKER)).listen(Number(process.env.PORT),'127.0.0.1');").unwrap();
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").unwrap_or_else(|_| "node".into()));
    let service = ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle,
            configuration: serde_json::json!({"kind":"web","execution":{"kind":"hostProcess"},"workingDirectory":".","setup":"","start":format!("exec '{}' server.mjs",node.to_string_lossy().replace('\\', "/").replace('\'', "'\\''")),"environment":format!("MARKER={label}"),"port":5173,"readiness":{"kind":"http","path":"/"},"timeoutSeconds":5}),
            depends_on_service_ids: vec![],
            presentation: Some(sdable_core::runtime_instance::RuntimePresentationKind::EmbeddedWeb),
            timeout_seconds: 5,
        },
    );
    build_run(root, label, node, workspace, service)
}

fn build_run(
    root: &Path,
    label: &str,
    node: PathBuf,
    workspace: PathBuf,
    service: ProjectServiceDefinition,
) -> RunSpec {
    let basis = AttemptRuntimeBasis {
        project_id: ProjectId::from("probe".to_string()),
        change_id: ChangeId::from(label.to_string()),
        attempt_id: AttemptId::from(label.to_string()),
        runtime_revision: 1,
        selection_revision: 1,
        selected_service_ids: vec![service.id.clone()],
        effective_services: vec![service.clone()],
        node_runtime_basis: Some("probe".into()),
        digest: label.into(),
        created_at_ms: 1,
    };
    let binding = AttemptServiceBinding::new(&basis, &service, workspace.clone());
    RunSpec {
        tilt_binary: PathBuf::from("/fixture/unexecuted-tilt"),
        runtime_root: root.join("runtime"),
        directory: PathBuf::new(),
        node,
        services: vec![service],
        bindings: vec![binding],
        preparation: WorkspacePreparation {
            workspace_basis: None,
            project_id: basis.project_id,
            attempt_id: basis.attempt_id,
            workspace,
            command: String::new(),
            node_basis: "probe".into(),
            status: WorkspacePreparationStatus::Skipped,
            started_at_ms: 1,
            finished_at_ms: Some(1),
            exit_code: Some(0),
            output: String::new(),
            output_truncated: false,
            error: None,
            diagnostic: None,
            run_count: 1,
        },
    }
}
fn live_fixture(root: &Path, label: &str) -> RunSpec {
    let mut spec = fixture(root, label);
    spec.tilt_binary = live_tilt_entry();
    spec
}

fn live_tilt_entry() -> PathBuf {
    let entry = PathBuf::from(
        std::env::var_os("SDABLE_TEST_TILT_ENTRY")
            .expect("set the explicitly installed ManagedComponent entry"),
    );
    assert!(entry.is_file(), "installed Tilt entry is unavailable");
    entry
}

fn body(endpoint: &str) -> String {
    let mut stream = TcpStream::connect(endpoint.strip_prefix("http://").unwrap()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .write_all(b"GET / HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut result = String::new();
    stream.read_to_string(&mut result).unwrap();
    result
}
#[test]
#[ignore = "requires built desktop worker, Tilt, Node and loopback access"]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root awaits the async production owner"
)]
fn live_tilt_two_attempts_isolate_ports_logs_and_cleanup() {
    let root = tempfile::tempdir().unwrap();
    let executable = PathBuf::from(
        std::env::var("SDABLE_TEST_WORKSPACE_WORKER").expect("set built worker path"),
    );
    let bundles = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("runtime/bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let node = sdable_core::node_runtime::detect_node_runtime(
        crate::control_plane::process::command_executor().as_ref(),
        &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
    )
    .unwrap();
    assert!(
        tauri::async_runtime::block_on(
            bundles.install(crate::preview_bundle::PreviewBundleId::Web, &node)
        )
        .unwrap()
        .installed
    );
    let web = bundles
        .service_reference(crate::preview_bundle::PreviewBundleId::Web)
        .unwrap();
    let owner = tauri::async_runtime::block_on(crate::base_component::tests::install_live_asset(
        &root.path().join("managed-tilt"),
    ));
    let entry = owner.entry().unwrap().unwrap();
    let live_spec = |label: &str| {
        let mut spec = fixture_for_bundle(root.path(), label, web.clone());
        spec.tilt_binary = entry.clone();
        spec
    };
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| start_with_executable(live_spec("attempt-a"), &executable));
        let b = scope.spawn(|| start_with_executable(live_spec("attempt-b"), &executable));
        (a.join().unwrap().unwrap(), b.join().unwrap().unwrap())
    });
    assert_eq!(
        a[0].state,
        ServiceRuntimeState::Ready,
        "{:?}",
        a[0].last_error
    );
    assert_eq!(
        b[0].state,
        ServiceRuntimeState::Ready,
        "{:?}",
        b[0].last_error
    );
    for binding in [&a[0], &b[0]] {
        let run: RunSpec = serde_json::from_slice(
            &fs::read(
                binding
                    .orchestration_directory
                    .as_ref()
                    .unwrap()
                    .join("run.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            run.tilt_binary, entry,
            "frozen run must use the installed ManagedComponent entry"
        );
    }
    assert!(
        occupied_component_ids(&root.path().join("runtime"))
            .unwrap()
            .contains("tilt")
    );
    let endpoint_a = a[0].endpoint.as_ref().unwrap();
    let endpoint_b = b[0].endpoint.as_ref().unwrap();
    assert_ne!(endpoint_a, endpoint_b);
    assert!(body(endpoint_a).contains("attempt-a"));
    assert!(body(endpoint_b).contains("attempt-b"));
    let logs = crate::runtime_log::batch(
        &crate::service_bundle::run_directory(&root.path().join("runtime"), &a[0])
            .join("runtime.log"),
        "Service",
        None,
    )
    .content;
    assert!(logs.contains("attempt-a"));
    assert!(!logs.contains("attempt-b"));
    assert!(
        tauri::async_runtime::block_on(metrics(
            &root.path().join("runtime"),
            &a[0].project_id,
            &a[0].attempt_id,
            None,
        ))
        .unwrap()
        .unwrap()
        .process_rss_bytes
            > 0
    );
    stop_resource_blocking(&b[0]).unwrap();
    assert!(
        occupied_component_ids(&root.path().join("runtime"))
            .unwrap()
            .contains("tilt")
    );
    assert!(TcpStream::connect(endpoint_b.strip_prefix("http://").unwrap()).is_err());
    assert!(body(endpoint_a).contains("attempt-a"));
    stop_resource_blocking(&a[0]).unwrap();
    assert!(TcpStream::connect(endpoint_a.strip_prefix("http://").unwrap()).is_err());
    assert!(SESSIONS.lock().unwrap().is_empty());
    assert!(
        !occupied_component_ids(&root.path().join("runtime"))
            .unwrap()
            .contains("tilt")
    );
    assert!(
        !tauri::async_runtime::block_on(owner.uninstall(bundles.service_guard(true).unwrap()))
            .unwrap()
            .installed
    );
    assert!(owner.entry().unwrap().is_none());
    eprintln!(
        "PASS signed ManagedComponent install/entry, real release worker two Attempts, port/log isolation, occupation, stop/cleanup/uninstall"
    );
}

#[test]
#[ignore = "requires built desktop worker, Tilt, Node and loopback access"]
fn live_tilt_failure_preserves_independent_branch_and_blocks_consumer() {
    let root = tempfile::tempdir().unwrap();
    let executable = PathBuf::from(
        std::env::var("SDABLE_TEST_WORKSPACE_WORKER").expect("set built worker path"),
    );
    let mut spec = live_fixture(root.path(), "failure-attempt");
    let mut failed = spec.services[0].clone();
    failed.id = ServiceId::parse("failed").unwrap();
    failed.configuration.configuration["start"] = serde_json::json!("exit 9");
    let mut consumer = spec.services[0].clone();
    consumer.id = ServiceId::parse("consumer").unwrap();
    consumer.depends_on_service_ids = vec![failed.id.clone()];
    for service in [&failed, &consumer] {
        let mut binding = spec.bindings[0].clone();
        binding.service_id = service.id.clone();
        binding.runtime_instance_name = format!("{}-{}", binding.runtime_instance_name, service.id);
        spec.bindings.push(binding);
    }
    fs::write(spec.preparation.workspace.join("fail-start"), "fail").unwrap();
    failed.configuration.configuration["start"] = serde_json::json!(format!(
        "if test -f fail-start; then exit 9; fi; {}",
        spec.services[0].configuration.configuration["start"]
            .as_str()
            .unwrap()
    ));
    spec.services.extend([failed, consumer]);
    let retry = spec.clone();
    let bindings = start_with_executable(spec, &executable).unwrap();
    assert_eq!(bindings[0].state, ServiceRuntimeState::Ready);
    assert_eq!(bindings[1].state, ServiceRuntimeState::Failed);
    assert_eq!(bindings[2].state, ServiceRuntimeState::Failed);
    assert!(body(bindings[0].endpoint.as_ref().unwrap()).contains("failure-attempt"));
    fs::remove_file(retry.preparation.workspace.join("fail-start")).unwrap();
    let restored = start_with_executable(retry, &executable).unwrap();
    assert!(
        restored
            .iter()
            .all(|binding| binding.state == ServiceRuntimeState::Ready),
        "{restored:?}"
    );
    for binding in restored.iter().rev() {
        stop_resource_blocking(binding).unwrap();
    }
    assert!(SESSIONS.lock().unwrap().is_empty());
}

fn isolated_service(bundle: ServiceBundleReference) -> ProjectServiceDefinition {
    // Serve the actual mounted project entry with the guest Node, without requiring
    // a package install or native dependencies from the host workspace.
    let start = r#"exec node -e 'const body = require("fs").readFileSync("index.html"); require("http").createServer((_,res)=>res.end(body)).listen(Number(process.env.PORT),"0.0.0.0")'"#;
    ProjectServiceDefinition::new(
        ServiceId::parse("web").unwrap(),
        ProjectServiceConfiguration {
            format_version: 1,
            name: "Web".into(),
            bundle,
            configuration: serde_json::json!({
                "kind":"web","workingDirectory":".","setup":"","start":start,"environment":"",
                "execution":{"kind":"appleContainer","imageReference":"docker.io/library/node:22-bookworm-slim","workspaceTarget":"/workspace"},
                "port":5173,"readiness":{"kind":"http","path":"/"},"timeoutSeconds":180
            }),
            depends_on_service_ids: vec![],
            presentation: Some(sdable_core::runtime_instance::RuntimePresentationKind::EmbeddedWeb),
            timeout_seconds: 180,
        },
    )
}

#[test]
fn isolated_fixture_freezes_the_selected_bundle_and_guest_command() {
    let web = ServiceBundleReference {
        id: "web".into(),
        version: "0.1.1".into(),
        digest: "b".repeat(64),
    };
    let service = isolated_service(web.clone());
    service.validate().unwrap();
    assert_eq!(service.bundle, web);
    assert_eq!(
        service.configuration.configuration["timeoutSeconds"],
        service.timeout_seconds
    );
    assert!(
        service.configuration.configuration["start"]
            .as_str()
            .unwrap()
            .starts_with("exec node ")
    );
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[ignore = "requires disposable prepared tricycle copies, signed Web and Kata installations and VM entitlements"]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root reads the Host component state"
)]
fn live_tilt_two_tricycle_containers_keep_workspaces_and_stop_isolated() {
    use crate::preview_bundle::{PreviewBundleId, PreviewBundleRegistry};
    let root = tempfile::tempdir().unwrap();
    let executable = PathBuf::from(std::env::var_os("SDABLE_TEST_WORKSPACE_WORKER").unwrap());
    let fixture_root = PathBuf::from(std::env::var_os("SDABLE_TEST_CONTAINER_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    let bundle_root = fixture_root.join("runtime/bundles");
    let config = crate::application_configuration::test_preview_configuration();
    let bundles = PreviewBundleRegistry::from_configuration(bundle_root.clone(), config.clone());
    let web = bundles.service_reference(PreviewBundleId::Web).unwrap();
    let kernel = crate::base_component::ManagedComponent::kata(&bundle_root, config).unwrap();
    assert!(
        kernel.acquire_kernel().unwrap().is_some(),
        "install the signed Kata kernel first"
    );
    let in_use = || {
        let status = tauri::async_runtime::block_on(
            kernel.shared_operation(crate::base_component::Action::Status),
        )
        .unwrap();
        assert!(status.ready);
        status.in_use
    };
    assert!(!in_use());
    let make = |label: &str| {
        let workspace = root.path().join(label);
        fs::create_dir(&workspace).unwrap();
        let html = fs::read_to_string(fixture_root.join(label).join("index.html")).unwrap();
        fs::write(
            workspace.join("index.html"),
            format!("<!-- mounted-{label} -->{html}"),
        )
        .unwrap();
        assert!(
            fs::read_to_string(workspace.join("index.html"))
                .unwrap()
                .contains("/src/main.ts")
        );
        let node = PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").unwrap());
        let mut spec = build_run(
            root.path(),
            &format!("container-{label}"),
            node,
            workspace,
            isolated_service(web.clone()),
        );
        spec.tilt_binary = live_tilt_entry();
        spec
    };
    let first = make("a");
    let second = make("b");
    let launch =
        |spec| start_with_executable_progress(spec, &bundle_root, &executable, &mut |_| {});
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| launch(first));
        let b = scope.spawn(|| launch(second));
        (a.join().unwrap().unwrap(), b.join().unwrap().unwrap())
    });
    let verify = || {
        assert_eq!(
            a[0].state,
            ServiceRuntimeState::Ready,
            "{:?}",
            a[0].last_error
        );
        assert_eq!(
            b[0].state,
            ServiceRuntimeState::Ready,
            "{:?}",
            b[0].last_error
        );
        assert_ne!(a[0].endpoint, b[0].endpoint);
        assert!(body(a[0].endpoint.as_ref().unwrap()).contains("<!-- mounted-a -->"));
        assert!(body(b[0].endpoint.as_ref().unwrap()).contains("<!-- mounted-b -->"));
        assert!(in_use());
    };
    let verification = std::panic::catch_unwind(std::panic::AssertUnwindSafe(verify));
    let stopped_b = b.iter().map(stop_resource_blocking).collect::<Vec<_>>();
    let after_b = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if verification.is_ok() {
            assert!(body(a[0].endpoint.as_ref().unwrap()).contains("<!-- mounted-a -->"));
            assert!(in_use());
        }
    }));
    let stopped_a = a.iter().map(stop_resource_blocking).collect::<Vec<_>>();
    for result in stopped_b.into_iter().chain(stopped_a) {
        result.unwrap();
    }
    assert!(!in_use());
    for result in [verification, after_b] {
        if let Err(error) = result {
            std::panic::resume_unwind(error);
        }
    }
}

#[test]
fn unknown_prior_owner_blocks_new_orchestration_without_replay() {
    use sha2::{Digest, Sha256};
    let root = tempfile::tempdir().unwrap();
    let spec = fixture(root.path(), "prior-owner");
    let binding = &spec.bindings[0];
    let scope = format!(
        "{:x}",
        Sha256::digest(format!(
            "{}::{}",
            binding.project_id.as_str(),
            binding.attempt_id.as_str()
        ))
    );
    let directory = spec.runtime_root.join("tilt").join(scope);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("owner.json"), "unknown owner").unwrap();
    let result = start_with_executable(spec, Path::new("/not-executed"));
    assert!(
        result
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Invalid Tilt ownership receipt")
    );
    assert_eq!(
        fs::read_to_string(directory.join("owner.json")).unwrap(),
        "unknown owner"
    );
    assert!(
        fs::read_dir(&directory).unwrap().all(|entry| !entry
            .unwrap()
            .file_type()
            .unwrap()
            .is_dir()),
        "a rejected owner must not publish a new generation"
    );
}

#[test]
fn cleanup_failure_cannot_release_session_ownership() {
    let root = tempfile::tempdir().unwrap();
    let spec = fixture(root.path(), "cleanup");
    let mut binding = spec.bindings[0].clone();
    binding.state = sdable_core::runtime::ServiceRuntimeState::Failed;
    binding.failure_kind = Some(sdable_core::runtime::ServiceFailureKind::CleanupFailed);
    binding.last_error = Some("still running".into());
    assert_eq!(
        super::cleanup_complete(&binding)
            .unwrap_err()
            .as_error()
            .to_string(),
        "still running"
    );
    binding.failure_kind = Some(sdable_core::runtime::ServiceFailureKind::ProcessExited);
    assert!(super::cleanup_complete(&binding).unwrap());
    binding.state = sdable_core::runtime::ServiceRuntimeState::Ready;
    assert!(!super::cleanup_complete(&binding).unwrap());
}

#[test]
fn startup_progress_orders_dependencies_and_preserves_failure() {
    let root = tempfile::tempdir().unwrap();
    let mut spec = fixture(root.path(), "progress");
    let mut consumer = spec.services[0].clone();
    consumer.id = ServiceId::parse("consumer").unwrap();
    consumer.depends_on_service_ids = vec![spec.services[0].id.clone()];
    let mut consumer_binding = spec.bindings[0].clone();
    consumer_binding.service_id = consumer.id.clone();
    consumer_binding.state = ServiceRuntimeState::Ready;
    spec.services.insert(0, consumer);
    spec.bindings[0].state = ServiceRuntimeState::Ready;
    spec.bindings.insert(0, consumer_binding);
    let mut seen = std::collections::BTreeSet::new();
    let mut events = vec![];
    progress::services(&spec.services, &spec.bindings, &mut seen, &mut |event| {
        events.push(event)
    });
    assert_eq!(
        events
            .iter()
            .map(|(key, _, _, _)| key.as_str())
            .collect::<Vec<_>>(),
        vec![
            "service:web",
            "service:web",
            "service:consumer",
            "service:consumer"
        ]
    );
    let count = events.len();
    progress::services(&spec.services, &spec.bindings, &mut seen, &mut |event| {
        events.push(event)
    });
    assert_eq!(count, events.len());
    seen.clear();
    events.clear();
    spec.bindings[1].state = ServiceRuntimeState::Failed;
    spec.bindings[1].last_error = Some("readiness refused".into());
    progress::services(&spec.services, &spec.bindings, &mut seen, &mut |event| {
        events.push(event)
    });
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].2.as_deref(), Some("readiness refused"));
}

#[test]
#[ignore = "requires built desktop worker, Tilt, Node and loopback access"]
#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root awaits the async production owner"
)]
fn live_preview_stop_start_reuses_workspace_and_releases_supervisor() {
    let root = tempfile::tempdir().unwrap();
    let executable = PathBuf::from(std::env::var("SDABLE_TEST_WORKSPACE_WORKER").unwrap());
    let mut spec = live_fixture(root.path(), "preview-stop-start");
    spec.services[0].configuration.timeout_seconds = 30;
    spec.services[0].configuration.configuration["timeoutSeconds"] = serde_json::json!(30);
    let bundle_root = root.path().join("shared-materials/bundles");
    let bundle = bundle_root.join("web/2.0.0");
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap();
    let staged = Command::new(&spec.node)
        .current_dir(repository)
        .args(["--input-type=module", "-e"])
        .arg(
            r#"import { copyFileSync } from 'node:fs';
import { join } from 'node:path';
import { stageWebService } from './previews/web/scripts/composition.ts';
import { buildWriterLock } from './tooling/build/src/writer-lock-helper.ts';
import { writePreviewMaterials } from './tooling/build/src/preview-materials.ts';
const destination = process.argv[1];
await stageWebService(destination);
copyFileSync(process.env.SDABLE_BUNDLE_WRITER_LOCK || buildWriterLock(process.cwd()),
  join(destination, 'service-bundle', process.platform === 'win32' ? 'bundle-writer-lock.exe' : 'bundle-writer-lock'));
await writePreviewMaterials(destination, 'web', 'service-bundle/entry.mjs');"#,
        )
        .arg(&bundle)
        .output()
        .unwrap();
    assert!(
        staged.status.success(),
        "Service Bundle fixture staging failed: {}",
        String::from_utf8_lossy(&staged.stderr)
    );
    fs::write(bundle.join("manifest.json"), serde_json::json!({"protocolVersion":1,"id":"web","version":"2.0.0","serviceProtocol":{"protocolVersion":1,"resourceProtocolVersion":1},"entry":"service-bundle/entry.mjs","sha256":"a".repeat(64)}).to_string()).unwrap();
    fs::write(
        bundle.join("preview-capabilities.json"),
        r#"{"expand":true}"#,
    )
    .unwrap();
    crate::preview_bundle::PreviewBundleRegistry::seed_test_installation(
        &bundle_root,
        crate::preview_bundle::PreviewBundleId::Web,
        "2.0.0",
        &[],
        &"a".repeat(64),
    );
    let marker = spec.preparation.workspace.join("retained-material.txt");
    fs::write(&marker, "retained").unwrap();
    let first =
        start_with_executable_progress(spec.clone(), &bundle_root, &executable, &mut |_| {})
            .unwrap();
    if first[0].state != ServiceRuntimeState::Ready {
        let cleanup = stop_resource_blocking(&first[0]);
        panic!(
            "Preview startup failed: {:?}; cleanup: {:?}",
            first[0], cleanup
        );
    }
    assert_eq!(
        observe(&first[0]).unwrap().unwrap().state,
        ServiceRuntimeState::Ready
    );
    stop_resource_blocking(&first[0]).unwrap();
    assert!(
        tauri::async_runtime::block_on(metrics(
            &root.path().join("runtime"),
            &first[0].project_id,
            &first[0].attempt_id,
            None,
        ))
        .unwrap()
        .is_none()
    );
    assert!(observe(&first[0]).unwrap().is_none());
    assert_eq!(fs::read_to_string(&marker).unwrap(), "retained");
    spec.services[0].revision += 1;
    spec.services[0].configuration.configuration["environment"] =
        serde_json::json!("MARKER=preview-updated");
    spec.bindings[0].runtime_revision += 1;
    spec.bindings[0].runtime_basis_digest = "preview-updated-basis".into();
    let restarted =
        start_with_executable_progress(spec, &bundle_root, &executable, &mut |_| {}).unwrap();
    if restarted[0].state != ServiceRuntimeState::Ready {
        let cleanup = stop_resource_blocking(&restarted[0]);
        panic!(
            "Preview restart failed: {:?}; cleanup: {:?}",
            restarted[0], cleanup
        );
    }
    assert!(!root.path().join("runtime/bundles").exists());
    assert!(bundle.join("service-bundle/entry.mjs").is_file());
    assert_eq!(restarted[0].worktree_path, first[0].worktree_path);
    assert!(body(restarted[0].endpoint.as_ref().unwrap()).contains("preview-updated"));
    stop_resource_blocking(&restarted[0]).unwrap();
    assert!(
        tauri::async_runtime::block_on(metrics(
            &root.path().join("runtime"),
            &restarted[0].project_id,
            &restarted[0].attempt_id,
            None,
        ))
        .unwrap()
        .is_none()
    );
}

#[test]
fn supervisor_output_is_incremental_and_preserves_source_identity() {
    let root = tempfile::tempdir().unwrap();
    let missing = supervisor_logs(root.path(), &BTreeMap::new());
    assert_eq!(missing.len(), 2);
    assert!(
        missing.iter().all(|batch| batch.error.is_some()
            && batch.cursor.is_none()
            && batch.content.is_empty())
    );
    fs::write(root.path().join("tilt.log"), "Starting Tilt\n").unwrap();
    fs::write(root.path().join("tilt-error.log"), "diagnostic\n").unwrap();
    let first = supervisor_logs(root.path(), &BTreeMap::new());
    assert_eq!(first[0].source, "Tilt");
    assert_eq!(first[0].content, "Starting Tilt\n");
    assert_eq!(first[1].source, "Tilt stderr");
    let cursors = first
        .into_iter()
        .map(|batch| (batch.source, batch.cursor.unwrap()))
        .collect();
    use std::io::Write;
    fs::OpenOptions::new()
        .append(true)
        .open(root.path().join("tilt.log"))
        .unwrap()
        .write_all(b"Build ready\n")
        .unwrap();
    let second = supervisor_logs(root.path(), &cursors);
    assert_eq!(second[0].content, "Build ready\n");
    assert!(second[1].content.is_empty());
}
