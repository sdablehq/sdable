#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous Rust test entry points drive the actual selected-npm operation"
)]
use super::super::test_registry::Registry;
use super::*;
use crate::application_http::test_support::{Response, Server};

#[test]
fn shared_registry_operation_rejects_direct_dependencies_before_resolution_and_allows_explicit_retry()
 {
    tauri::async_runtime::block_on(async {
        let registry = Registry::new().await;
        let root = tempfile::tempdir().unwrap();
        let stage_owner = Arc::new(
            tempfile::Builder::new()
                .prefix("private-stage-")
                .tempdir_in(root.path())
                .unwrap(),
        );
        let stage = stage_owner.path().to_path_buf();
        let prior = root.path().join("prior-entry");
        fs::write(&prior, b"committed material").unwrap();
        let selected = registry.probe(root.path(), "codex").await.unwrap().unwrap();
        let definition = super::super::tests::fixture_definition("codex").unwrap();
        registry.metadata("codex", &definition.version, |metadata| {
            metadata["dependencies"] =
                serde_json::json!({"direct":"https://outside.invalid/dependency.tgz"})
        });
        let error = install(
            &stage_owner,
            &definition,
            &selected.definition.integrity,
            &registry.npm,
            &registry.node,
            &registry.configuration,
        )
        .await
        .unwrap_err();
        assert!(!stage.join("package-lock.json").exists());
        assert!(!stage.join("node_modules").exists());
        assert_eq!(fs::read(&prior).unwrap(), b"committed material");
        let scope = sdable_core::error::ErrorScope::named("install_agent_connector");
        let response = crate::response::transport_error(scope, error.clone());
        assert_eq!(
            response.context["sourceCode"],
            "connector_registry_metadata_invalid"
        );
        assert_eq!(
            crate::response::diagnostic("install_agent_connector", error)["data"]["errorId"],
            response.diagnostic_data()["errorId"]
        );
        registry.metadata("codex", &definition.version, |metadata| {
            metadata.as_object_mut().unwrap().remove("dependencies");
        });
        install(
            &stage_owner,
            &definition,
            &selected.definition.integrity,
            &registry.npm,
            &registry.node,
            &registry.configuration,
        )
        .await
        .unwrap();
        super::super::candidates::verify_installed_integrity(
            &stage,
            &super::super::historical_candidate(&selected),
        )
        .unwrap();
        assert_eq!(fs::read(&prior).unwrap(), b"committed material");
    });
}

#[test]
fn distribution_probe_stays_in_exact_registry_origin_and_directory_and_refuses_redirects() {
    tauri::async_runtime::block_on(async {
        let registry = Registry::new().await;
        let definition = super::super::tests::fixture_definition("codex").unwrap();
        let forbidden = Server::new(false, |_| Response::body(b"forbidden".to_vec()));
        for tarball in [
            forbidden.url("/npm/main.tgz"),
            registry
                .configuration
                .npm_registry
                .replace("/npm/", "/npm-other/main.tgz"),
        ] {
            registry.metadata("codex", &definition.version, |metadata| {
                metadata["dist"]["tarball"] = tarball.into()
            });
            assert!(
                integrity(
                    &registry.npm,
                    &registry.node,
                    &definition,
                    &registry.configuration
                )
                .await
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("configured Registry")
            );
        }
        let nested = format!("{}@scope/main.tgz", registry.configuration.npm_registry);
        registry.metadata("codex", &definition.version, |metadata| {
            metadata["dist"]["tarball"] = nested.into()
        });
        assert!(
            integrity(
                &registry.npm,
                &registry.node,
                &definition,
                &registry.configuration
            )
            .await
            .is_ok()
        );
        registry.redirect_metadata(Some(forbidden.url("/forbidden")));
        assert!(
            integrity(
                &registry.npm,
                &registry.node,
                &definition,
                &registry.configuration
            )
            .await
            .is_err()
        );
        assert!(forbidden.requests().is_empty());
        registry.redirect_metadata(None);
        assert!(
            integrity(
                &registry.npm,
                &registry.node,
                &definition,
                &registry.configuration
            )
            .await
            .is_ok()
        );
        assert!(
            registry
                .requests()
                .iter()
                .any(|path| path.starts_with("/npm/"))
        );
    });
}

#[test]
fn shared_directory_install_keeps_prior_material_on_failure_and_rechecks_only_selected_entry() {
    tauri::async_runtime::block_on(async {
        let registry = Registry::new().await;
        let root = tempfile::tempdir().unwrap();
        let legacy = root.path().join("sources-v1.json");
        fs::write(&legacy, b"historical source bytes").unwrap();
        let initial = registry.probe(root.path(), "codex").await.unwrap().unwrap();
        let installed = registry
            .install(root.path(), &initial, |publish| publish())
            .await
            .unwrap();
        assert_eq!(installed.state, "ready");
        let prior = fs::read(
            super::super::entry_path(root.path(), "codex")
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        registry.publish("codex", "1.12.1", None);
        registry.publish_catalog();
        let candidate = registry.probe(root.path(), "codex").await.unwrap().unwrap();
        registry.metadata("codex", &candidate.definition.version, |metadata| {
            metadata["dependencies"] =
                serde_json::json!({"direct":"https://outside.invalid/dependency.tgz"});
        });
        assert!(
            registry
                .install(root.path(), &candidate, |publish| publish())
                .await
                .is_err()
        );
        assert_eq!(
            fs::read(
                super::super::entry_path(root.path(), "codex")
                    .unwrap()
                    .unwrap()
            )
            .unwrap(),
            prior
        );
        assert_eq!(
            super::super::status(root.path(), "codex").version,
            installed.version
        );
        registry.metadata("codex", &candidate.definition.version, |metadata| {
            metadata.as_object_mut().unwrap().remove("dependencies");
        });
        registry.publish("claude", "1.12.2", None);
        registry.publish_catalog();
        let updated = registry
            .install(root.path(), &candidate, |publish| publish())
            .await
            .unwrap();
        assert_eq!(updated.version.as_deref(), Some("1.12.1"));
        assert_eq!(fs::read(&legacy).unwrap(), b"historical source bytes");
        assert_eq!(super::super::status(root.path(), "claude").state, "missing");
        let forbidden = Server::new(false, |_| Response::body(b"forbidden".to_vec()));
        registry.redirect_archive(Some(forbidden.url("/catalog.tgz")));
        assert!(registry.probe(root.path(), "codex").await.is_err());
        assert!(forbidden.requests().is_empty());
        registry.redirect_archive(None);
        assert!(
            registry
                .probe(root.path(), "codex")
                .await
                .unwrap()
                .is_none()
        );
    });
}

#[test]
#[cfg(unix)]
fn registry_operation_keeps_protocol_and_staging_until_owned_child_is_reaped() {
    const NAME: &str = "agent_connectors::npm::tests::registry_operation_keeps_protocol_and_staging_until_owned_child_is_reaped";
    const ISOLATED: &str = "SDABLE_ISOLATED_NPM_LEASE_TEST";
    if std::env::var_os(ISOLATED).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([NAME, "--exact", "--test-threads=1", "--nocapture"])
            .env(ISOLATED, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    tauri::async_runtime::block_on(async {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let started = root.path().join("started.json");
        let inspect = root.path().join("inspect");
        let retained = root.path().join("retained.json");
        let release = root.path().join("release");
        let exited = root.path().join("exiting");
        let real_node = crate::agents::resolve_from_login_shell("node")
            .await
            .unwrap()
            .expect("selected test Node");
        let controller = root.path().join("control-node.mjs");
        fs::write(&controller, format!(r#"
import {{readFileSync,writeFileSync,existsSync,statSync,watch}} from 'node:fs';
import {{once}} from 'node:events';
import {{dirname}} from 'node:path';
const [script,input]=process.argv.slice(2);
const request=JSON.parse(readFileSync(input,'utf8'));
const workspace=request.workingDirectory;
function observe() {{
  if(readFileSync(script).length===0 || readFileSync(input).length===0 || !statSync(workspace).isDirectory() || process.cwd()!==workspace) throw new Error('owned protocol material disappeared');
  return {{pid:process.pid,script,input,workspace}};
}}
writeFileSync({started},JSON.stringify(observe()));
let inspected=false;
const changes=watch(dirname({release}));
try {{
while(!existsSync({release})) {{
  if(!inspected && existsSync({inspect})) {{
    writeFileSync({retained},JSON.stringify(observe()));
    inspected=true;
  }}
  await once(changes,'change');
}}
}} finally {{ changes.close(); }}
observe();
writeFileSync({exited},'actual Node child reached normal exit');
console.log(JSON.stringify({{status:'verified',integrity:null,archive:null}}));
"#,
            started=serde_json::json!(started), release=serde_json::json!(release),
            inspect=serde_json::json!(inspect), retained=serde_json::json!(retained), exited=serde_json::json!(exited))).unwrap();
        fn shell_path(path: &Path) -> String {
            format!("'{}'", path.to_str().unwrap().replace('\'', "'\"'\"'"))
        }
        let selected_node = root.path().join("selected-node");
        fs::write(
            &selected_node,
            format!(
                "#!/bin/sh\nexec {} {} \"$@\"\n",
                shell_path(&real_node),
                shell_path(&controller)
            ),
        )
        .unwrap();
        fs::set_permissions(&selected_node, fs::Permissions::from_mode(0o755)).unwrap();
        let staging = Arc::new(
            tempfile::Builder::new()
                .prefix("staging-")
                .tempdir_in(root.path())
                .unwrap(),
        );
        let weak = Arc::downgrade(&staging);
        let stage_path = fs::canonicalize(staging.path()).unwrap();
        let configuration = ConnectorConfiguration {
            catalog_package: "@sdable/connector-catalog".into(),
            catalog_tag: "stable".into(),
            check_interval_seconds: 21600,
            npm_registry: "http://127.0.0.1:1/npm/".into(),
        };
        let caller = tauri::async_runtime::spawn(async move {
            operation(
                staging,
                "contract-fixture@1",
                Path::new("/unused-npm"),
                &selected_node,
                &configuration,
                "probe",
                None,
            )
            .await
        });
        async fn observed(path: &Path) -> serde_json::Value {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                if let Ok(bytes) = fs::read(path) {
                    if let Ok(value) = serde_json::from_slice(&bytes) {
                        return value;
                    }
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "controlled child did not write {}",
                    path.display()
                );
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        }
        let original = observed(&started).await;
        let pid = original["pid"].as_i64().unwrap() as i32;
        caller.abort();
        assert!(caller.await.is_err());
        assert!(weak.upgrade().is_some());
        fs::write(&inspect, b"read after consumer and outer owner leave").unwrap();
        assert_eq!(observed(&retained).await, original);
        for field in ["script", "input", "workspace"] {
            assert!(Path::new(original[field].as_str().unwrap()).exists());
        }
        assert_eq!(
            Path::new(original["workspace"].as_str().unwrap()),
            stage_path
        );
        fs::write(&release, b"allow actual child completion").unwrap();
        crate::control_plane::process::finish_tasks(std::time::Duration::from_secs(10))
            .await
            .unwrap();
        assert!(exited.exists());
        assert_ne!(
            unsafe { libc::kill(pid, 0) },
            0,
            "the actual child must be reaped"
        );
        assert_eq!(crate::control_plane::process::active_process_count(), 0);
        assert!(weak.upgrade().is_none());
        assert!(!stage_path.exists());
        for field in ["script", "input", "workspace"] {
            assert!(
                !Path::new(original[field].as_str().unwrap()).exists(),
                "lease material must retire after reap"
            );
        }
    });
}

#[test]
fn recheck_selected_candidate_rejects_a_changed_entry_after_the_maintenance_wait() {
    let registry = tauri::async_runtime::block_on(Registry::new());
    let root = tempfile::tempdir().unwrap();
    let candidate = tauri::async_runtime::block_on(registry.probe(root.path(), "codex"))
        .unwrap()
        .unwrap();
    super::super::recheck_selected_candidate_blocking(
        &candidate,
        &registry.configuration,
        &registry.npm,
        &registry.node,
        &candidate.basis,
    )
    .unwrap();

    registry.publish("codex", "1.12.1", None);
    registry.publish_catalog();
    let error = super::super::recheck_selected_candidate_blocking(
        &candidate,
        &registry.configuration,
        &registry.npm,
        &registry.node,
        &candidate.basis,
    )
    .unwrap_err();
    assert!(error.as_error().to_string().contains("changed"));
}
