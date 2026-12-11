#![cfg(test)]
use super::*;

#[cfg(unix)]
fn executable(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, body).unwrap();
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[cfg(unix)]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous Connector fixture construction enters the async directory owner before the test runtime starts"
)]
fn directory_fixture(
    root: &Path,
    version: &str,
) -> (
    super::super::test_registry::Registry,
    updates::ConnectorUpdateCandidate,
) {
    let registry = tauri::async_runtime::block_on(super::super::test_registry::Registry::new());
    registry.publish("codex", version, None);
    registry.publish_catalog();
    let candidate = tauri::async_runtime::block_on(registry.probe(root, "codex"))
        .unwrap()
        .unwrap();
    (registry, candidate)
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root exercises the public async directory and installation owners; all publication work stays on their blocking worker"
)]
fn async_directory_and_install_preserve_publication_failure_and_explicit_retry() {
    use sdable_core::error::ErrorScope;
    let root = tempfile::tempdir().unwrap();
    let (registry, selected) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = &registry.npm;
    let config = &registry.configuration;
    let node = registry.node.as_path();
    tauri::async_runtime::block_on(async {
        let directory = npm_directory::read_directory(&config, &npm, node)
            .await
            .unwrap();
        assert_eq!(directory.identity, selected.directory);

        let source = ErrorScope::named("install_agent_connector")
            .source(std::io::Error::other("publication lease refused"));
        let retained = source.clone();
        let basis = selected.basis.clone();
        let error = install_selected(
            root.path(),
            &selected,
            &config,
            &npm,
            node,
            move || Ok(basis.clone()),
            move |_| Err(retained.into()),
        )
        .await
        .unwrap_err();
        let projected = ErrorScope::named("get_agent_catalog").capture(error);
        assert_eq!(projected.code, source.code);
        let mut expected = source.diagnostic_data();
        expected["scopes"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"module":"session","scenario":"get_agent_catalog"}));
        assert_eq!(projected.diagnostic_data(), expected);
        assert_eq!(status(root.path(), "codex").state, "missing");

        let basis = selected.basis.clone();
        let installed = install_selected(
            root.path(),
            &selected,
            &config,
            &npm,
            node,
            move || Ok(basis.clone()),
            |publish| publish(),
        )
        .await
        .unwrap();
        assert_eq!(installed.state, "ready");
        recover_installed_material(root.path()).unwrap();
        let entry = entry_path(root.path(), "codex").unwrap().unwrap();
        assert_eq!(
            support::launch_material(&entry, "codex")
                .unwrap()
                .and_then(|material| material.support),
            Some(historical_candidate(&selected))
        );
    });
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root exercises the real async directory owner, install owner and settings projection"
)]
fn missing_catalog_tag_reports_catalog_package_tag_and_reason_and_retries_same_channel() {
    let root = tempfile::tempdir().unwrap();
    let (registry, selected) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = &registry.npm;
    let config = &registry.configuration;
    let node = registry.node.as_path();
    let basis = selected.basis.clone();
    tauri::async_runtime::block_on(async {
        let installed = install_selected(
            root.path(),
            &selected,
            &config,
            &npm,
            node,
            move || Ok(basis.clone()),
            |publish| publish(),
        )
        .await
        .unwrap();
        assert_eq!(installed.state, "ready");

        registry.set_catalog_tag(None);
        let error = npm_directory::read_directory(&config, &npm, node)
            .await
            .unwrap_err();
        let message = error.as_error().to_string();
        println!("missing tag diagnostic: {message}");
        assert!(message.contains("@sdable/connector-catalog@test"), "{message}");
        assert!(message.contains("test"), "{message}");
        assert!(
            message.contains("E404")
                || message.contains("ETARGET")
                || message.contains("404")
                || message.contains("No matching")
                || message.contains("not found"),
            "{message}"
        );

        let mut owner = updates::ConnectorUpdateOwner::default();
        owner.begin(
            1,
            std::collections::BTreeMap::from([(
                "codex".into(),
                updates::ConnectorUpdateBasis {
                    node_digest: "fixture Node".into(),
                    selected_client: None,
                },
            )]),
        );
        owner.finish(1, 1, root.path(), Err(error), 100);
        let detail = owner
            .snapshot()
            .into_iter()
            .find(|state| state.adapter == "codex")
            .unwrap()
            .detail
            .unwrap();
        println!("missing tag settings detail: {detail}");
        assert!(detail.contains("@sdable/connector-catalog@test"), "{detail}");
        assert!(detail.contains("test"), "{detail}");
        assert!(
            detail.contains("E404")
                || detail.contains("ETARGET")
                || detail.contains("404")
                || detail.contains("No matching")
                || detail.contains("not found"),
            "{detail}"
        );

        let retained = status(root.path(), "codex");
        assert_eq!(retained.state, "ready");
        assert_eq!(retained.version, installed.version);

        registry.set_catalog_tag(Some("test"));
        assert!(
            registry.probe(root.path(), "codex").await.unwrap().is_none(),
            "the same version after repair is not an update candidate"
        );
    });
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root exercises the real async directory owner, install owner and settings projection"
)]
fn missing_dependency_failure_reports_catalog_package_tag_and_reason_and_keeps_prior_install() {
    let root = tempfile::tempdir().unwrap();
    let (registry, base) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = &registry.npm;
    let config = &registry.configuration;
    let node = registry.node.as_path();
    let base_basis = base.basis.clone();
    tauri::async_runtime::block_on(async {
        let installed = install_selected(
            root.path(),
            &base,
            &config,
            &npm,
            node,
            move || Ok(base_basis.clone()),
            |publish| publish(),
        )
        .await
        .unwrap();
        assert_eq!(installed.state, "ready");

        registry.publish(
            "codex",
            "1.12.0-sdable.2",
            Some(r#"{"name":"@agentclientprotocol/codex-acp","version":"1.12.0-sdable.2","main":"dist/index.js","dependencies":{"@agentclientprotocol/codex-acp":"9.9.9"}}"#),
        );
        registry.publish_catalog();
        let candidate = registry
            .probe(root.path(), "codex")
            .await
            .unwrap()
            .expect("newer catalog entry is a candidate");
        let error = registry
            .install(root.path(), &candidate, |publish| publish())
            .await
            .unwrap_err();
        let message = error.as_error().to_string();
        println!("missing dependency diagnostic: {message}");
        assert!(message.contains("@sdable/connector-catalog@test"), "{message}");
        assert!(message.contains("test"), "{message}");
        assert!(message.contains("9.9.9") || message.contains("ETARGET") || message.contains("No matching") || message.contains("not found") || message.contains("unavailable"), "{message}");
        let retained = status(root.path(), "codex");
        assert_eq!(retained.state, "ready");
        assert_eq!(retained.version, installed.version);
    });
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root cancels only the async caller's wait while the real directory owner retains its finite child and scratch material"
)]
fn dropping_directory_wait_keeps_scratch_material_until_the_child_finishes() {
    let root = tempfile::tempdir().unwrap();
    let (registry, _) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = registry.npm.clone();
    let config = registry.configuration.clone();
    let node = root.path().join("delayed-node");
    let body = format!(
        r#"#!/usr/bin/python3
import pathlib,subprocess,sys,time
root=pathlib.Path(__file__).parent
(root/'started.tmp').write_text(str(pathlib.Path.cwd()))
(root/'started.tmp').replace(root/'started')
deadline=time.monotonic()+10
while not (root/'release').exists() and time.monotonic()<deadline: time.sleep(.01)
(root/'scratch-existed').write_text(str(pathlib.Path.cwd().exists()))
result=subprocess.run([{real_node},*sys.argv[1:]])
(root/'finished').write_text('finished')
sys.exit(result.returncode)
"#,
        real_node = serde_json::to_string(&registry.node).unwrap()
    );
    executable(&node, &body);
    tauri::async_runtime::block_on(async {
        let waiter = tauri::async_runtime::spawn(async move {
            npm_directory::read_directory(&config, &npm, &node).await
        });
        let wait_for = |file: PathBuf| async move {
            tokio::time::timeout(std::time::Duration::from_secs(10), async {
                while !file.exists() {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
        };
        wait_for(root.path().join("started")).await;
        let scratch = PathBuf::from(fs::read_to_string(root.path().join("started")).unwrap());
        waiter.abort();
        assert!(waiter.await.is_err());
        assert!(scratch.is_dir());
        fs::write(root.path().join("release"), b"release").unwrap();
        wait_for(root.path().join("finished")).await;
        assert_eq!(
            fs::read_to_string(root.path().join("scratch-existed")).unwrap(),
            "True"
        );
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while scratch.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    });
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root awaits the real directory owner"
)]
fn exact_candidate_recheck_and_busy_publish_keep_prior_material() {
    let root = tempfile::tempdir().unwrap();
    let (registry, selected) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = &registry.npm;
    let config = &registry.configuration;
    let node = registry.node.as_path();
    let mut changed = selected.clone();
    changed.definition.release_notes = "tampered notes".into();
    assert!(
        install_selected_blocking(
            root.path(),
            &changed,
            &config,
            &npm,
            node,
            || Ok(selected.basis.clone()),
            |publish| publish()
        )
        .is_err()
    );
    assert_eq!(status(root.path(), "codex").state, "missing");
    let busy = install_selected_blocking(
        root.path(),
        &selected,
        &config,
        &npm,
        node,
        || Ok(selected.basis.clone()),
        |_| Err("Codex has an active Turn".into()),
    )
    .unwrap_err();
    assert!(busy.as_error().to_string().contains("active Turn"));
    assert_eq!(status(root.path(), "codex").state, "missing");
    assert_eq!(
        install_selected_blocking(
            root.path(),
            &selected,
            &config,
            &npm,
            node,
            || Ok(selected.basis.clone()),
            |publish| publish()
        )
        .unwrap()
        .state,
        "ready"
    );
    let prior_entry = entry_path(root.path(), "codex").unwrap().unwrap();
    let prior_bytes = fs::read(&prior_entry).unwrap();
    assert_eq!(
        support::launch_material(&prior_entry, "codex")
            .unwrap()
            .and_then(|material| material.support),
        Some(historical_candidate(&selected))
    );
    registry.publish("codex", "1.12.0-sdable.2", None);
    registry.publish_catalog();
    let upgrade = tauri::async_runtime::block_on(registry.probe(root.path(), "codex"))
        .unwrap()
        .unwrap();
    registry.metadata("codex", "1.12.0-sdable.2", |metadata| {
        metadata["dist"]["integrity"] = "sha512-changed".into();
    });
    assert!(
        install_selected_blocking(
            root.path(),
            &upgrade,
            &config,
            &npm,
            node,
            || Ok(upgrade.basis.clone()),
            |publish| publish()
        )
        .is_err()
    );
    assert_eq!(fs::read(&prior_entry).unwrap(), prior_bytes);
    registry.publish("codex", "1.12.0-sdable.2", None);
    assert!(
        install_selected_blocking(
            root.path(),
            &upgrade,
            &config,
            &npm,
            node,
            || Ok(upgrade.basis.clone()),
            |_| Err("active Turn".into())
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("active Turn")
    );
    assert_eq!(fs::read(&prior_entry).unwrap(), prior_bytes);
    registry.publish("codex", "1.12.0-sdable.3", None);
    registry.publish_catalog();
    assert!(
        install_selected_blocking(
            root.path(),
            &upgrade,
            &config,
            &npm,
            node,
            || Ok(upgrade.basis.clone()),
            |publish| publish()
        )
        .unwrap_err()
        .as_error()
        .to_string()
        .contains("changed")
    );
    assert_eq!(fs::read(&prior_entry).unwrap(), prior_bytes);
    let prior_record = fs::read(artifact_record_path(&root.path().join("codex"))).unwrap();
    fs::rename(
        root.path().join("codex"),
        root.path().join(".codex.previous"),
    )
    .unwrap();
    fs::create_dir(root.path().join("codex")).unwrap();
    let incomplete_entry = root
        .path()
        .join("codex/node_modules/@agentclientprotocol/codex-acp/dist/index.js");
    fs::create_dir_all(incomplete_entry.parent().unwrap()).unwrap();
    fs::write(&incomplete_entry, &prior_bytes).unwrap();
    fs::write(
        artifact_record_path(&root.path().join("codex")),
        &prior_record,
    )
    .unwrap();
    let future_support = serde_json::to_vec(&serde_json::json!({
        "schemaVersion": 2,
        "candidate": historical_candidate(&selected),
    }))
    .unwrap();
    let support_path = root.path().join("codex/support.json");
    fs::write(&support_path, &future_support).unwrap();
    let unknown = recover_installed_material(root.path()).unwrap_err();
    assert!(
        unknown.as_error().to_string().contains("unsupported"),
        "{unknown}",
        unknown = unknown.as_error()
    );
    assert_eq!(fs::read(&support_path).unwrap(), future_support);
    assert_eq!(fs::read(&incomplete_entry).unwrap(), prior_bytes);
    fs::remove_file(artifact_record_path(&root.path().join("codex"))).unwrap();
    assert!(recover_installed_material(root.path()).is_err());
    assert_eq!(fs::read(&support_path).unwrap(), future_support);
    fs::write(
        artifact_record_path(&root.path().join("codex")),
        &prior_record,
    )
    .unwrap();
    assert_eq!(
        fs::read(root.path().join(".codex.previous/artifact.json")).unwrap(),
        prior_record
    );
    fs::remove_file(&support_path).unwrap();
    fs::remove_file(&incomplete_entry).unwrap();
    assert!(!complete_material(&root.path().join("codex"), "codex").unwrap());
    recover_installed_material(root.path()).unwrap();
    assert_eq!(
        support::launch_material(&prior_entry, "codex")
            .unwrap()
            .and_then(|material| material.support),
        Some(historical_candidate(&selected))
    );
    assert_eq!(
        fs::read(artifact_record_path(&root.path().join("codex"))).unwrap(),
        prior_record
    );
}

#[test]
fn interrupted_publish_restores_last_complete_material() {
    let root = tempfile::tempdir().unwrap();
    let previous = root.path().join(".codex.previous");
    let entry = previous.join("node_modules/@agentclientprotocol/codex-acp/dist/index.js");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, "complete prior entry").unwrap();
    fs::write(
        artifact_record_path(&previous),
        serde_json::to_vec(&ArtifactRecord {
            package: "@agentclientprotocol/codex-acp".to_string(),
            version: "1.12.0-sdable.1".to_string(),
            entry: "node_modules/@agentclientprotocol/codex-acp/dist/index.js".to_string(),
            sha256: artifact_digest(&entry).unwrap(),
        })
        .unwrap(),
    )
    .unwrap();
    recover_interrupted_publish(root.path(), "codex").unwrap();
    assert_eq!(status(root.path(), "codex").state, "ready");
    assert!(complete_material(&root.path().join("codex"), "codex").unwrap());
    assert!(!previous.exists());
    let entry = entry_path(root.path(), "codex").unwrap().unwrap();
    assert!(
        support::launch_material(&entry, "codex")
            .unwrap()
            .and_then(|material| material.support)
            .is_none(),
        "Historical verification coverage must remain unknown"
    );
}

#[cfg(unix)]
#[test]
fn historical_support_and_source_snapshot_keep_original_values_and_bytes() {
    let root = tempfile::tempdir().unwrap();
    let (registry, candidate) = directory_fixture(root.path(), "1.12.0-sdable.1");
    let npm = &registry.npm;
    let config = &registry.configuration;
    install_selected_blocking(
        root.path(),
        &candidate,
        &config,
        &npm,
        &registry.node,
        || Ok(candidate.basis.clone()),
        |publish| publish(),
    )
    .unwrap();
    let historical=r#"{"schemaVersion":1,"candidate":{"adapter":"codex","package":"@sdable/codex-acp","version":"1.12.0-sdable.1","source":"packaged","catalogSha256":"original catalog digest","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==","upstreamVersion":null,"verifiedAgainst":null,"selectedClient":null}}"#.replace("sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==", &candidate.definition.integrity);
    let snapshot=br#"{"schemaVersion":1,"source":"https://fixture.invalid/support.json","body":"historical directory bytes"}"#;
    let path = root.path().join("codex/support.json");
    fs::write(&path, &historical).unwrap();
    let sources = root.path().join("support-sources");
    fs::create_dir(&sources).unwrap();
    fs::write(sources.join("codex.json"), snapshot).unwrap();
    recover_installed_material(root.path()).unwrap();
    let entry = entry_path(root.path(), "codex").unwrap().unwrap();
    let error = support::launch_material(&entry, "codex").unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("different material identity")
    );
    assert_eq!(status(root.path(), "codex").state, "repairRequired");
    assert_eq!(fs::read(&path).unwrap(), historical.as_bytes());
    assert_eq!(fs::read(sources.join("codex.json")).unwrap(), snapshot);
    let mut owner = updates::ConnectorUpdateOwner::default();
    assert!(owner.confirmed("codex", "packaged").is_err());
    owner.unavailable("Node is not ready");
    assert!(owner.snapshot()[0].candidate.is_none());
}

#[allow(
    clippy::disallowed_methods,
    reason = "Explicitly opted-in synchronous live test root awaits the directory owner outside any async task"
)]
fn live_install_and_reopen(adapter: &str) {
    let tool = |name| PathBuf::from(std::env::var(name).expect("explicit runtime tool path"));
    let node = tool("SDABLE_NODE");
    let npm = tool("SDABLE_NPM");
    let root = tempfile::tempdir().unwrap();
    let retained = std::env::var_os("SDABLE_CONNECTOR_MATERIAL_OUTPUT").map(PathBuf::from);
    let installation_root = retained.as_deref().unwrap_or(root.path());
    if retained.is_some() {
        assert!(installation_root.is_absolute());
        fs::create_dir_all(installation_root).unwrap();
    }
    let config = crate::application_configuration::ConnectorConfiguration {
        catalog_package: "@sdable/connector-catalog".into(),
        catalog_tag: std::env::var("SDABLE_CONNECTOR_CATALOG_TAG").unwrap_or_else(|_| "test".into()),
        npm_registry: std::env::var("SDABLE_CONNECTOR_REGISTRY").unwrap(),
        check_interval_seconds: 21600,
    };
    println!("catalog channel under test: {}", config.catalog_tag);
    let selected_client = std::env::var_os(format!("SDABLE_{}_EXECUTABLE", adapter.to_uppercase()))
        .map(|path| {
            let executable_path = PathBuf::from(path);
            let output = std::process::Command::new(&executable_path)
                .arg("--version")
                .output()
                .unwrap();
            assert!(output.status.success());
            ConnectorClientIdentity {
                executable_path,
                version: String::from_utf8(output.stdout).unwrap().trim().into(),
            }
        });
    let basis = updates::ConnectorUpdateBasis {
        node_digest: "live isolated Node".into(),
        selected_client,
    };
    let mut owner = updates::ConnectorUpdateOwner::default();
    owner.begin(
        1,
        std::collections::BTreeMap::from([(adapter.into(), basis.clone())]),
    );
    owner.finish(
        1,
        1,
        installation_root,
        tauri::async_runtime::block_on(npm_directory::read_directory(&config, &npm, &node)),
        100,
    );
    let candidate = owner
        .snapshot()
        .into_iter()
        .find(|state| state.adapter == adapter)
        .unwrap()
        .candidate
        .clone()
        .expect("prepared Registry offers Claude");
    let installed = install_selected_blocking(
        installation_root,
        &candidate,
        &config,
        &npm,
        &node,
        || Ok(basis.clone()),
        |publish| publish(),
    )
    .unwrap();
    assert_eq!(installed.state, "ready");
    assert_eq!(
        installed.version.as_deref(),
        Some(candidate.definition.version.as_str())
    );
    verify_installed_integrity(
        &installation_root.join(adapter),
        &historical_candidate(&candidate),
    )
    .unwrap();
    let entry = entry_path(installation_root, adapter).unwrap().unwrap();
    assert!(entry.is_file());
    recover_installed_material(installation_root).unwrap();
    assert_eq!(status(installation_root, adapter).state, "ready");
    assert_eq!(
        support::launch_material(&entry, adapter)
            .unwrap()
            .and_then(|material| material.support),
        Some(historical_candidate(&candidate))
    );
    if retained.is_some() {
        fs::write(
            installation_root.join(format!("{adapter}-material.json")),
            serde_json::to_vec_pretty(&candidate).unwrap(),
        )
        .unwrap();
        println!("retained {adapter} entry: {}", entry.display());
    }
    owner.begin(
        2,
        std::collections::BTreeMap::from([(adapter.into(), basis)]),
    );
    owner.finish(
        2,
        2,
        installation_root,
        tauri::async_runtime::block_on(npm_directory::read_directory(&config, &npm, &node)),
        101,
    );
    assert!(
        owner
            .snapshot()
            .into_iter()
            .find(|state| state.adapter == adapter)
            .unwrap()
            .candidate
            .is_none()
    );
}

#[test]
#[ignore = "requires prepared same-environment Registry and explicit runtime tools"]
fn live_claude_candidate_install_and_reopen() {
    live_install_and_reopen("claude");
}
#[test]
#[ignore = "requires prepared same-environment Registry and explicit runtime tools"]
fn live_codex_candidate_install_and_reopen() {
    live_install_and_reopen("codex");
}
