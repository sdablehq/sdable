#![cfg(test)]
use super::*;
use crate::control_plane::exit::ExitCoordinator;
use crate::control_plane::task_supervisor::TaskSupervisor;
use std::sync::Arc;
use std::time::Duration;

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous scheduler test root owns a paused-time runtime to verify real periodic checks across temporary exit admission refusal"
)]
fn periodic_checks_resume_after_cancelled_or_failed_exit_and_update() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let exit = Arc::new(ExitCoordinator::default());
            let (checks, mut observed) = tokio::sync::mpsc::unbounded_channel();
            let scheduler_exit = exit.clone();
            let scheduler = tokio::spawn(async move {
                run_periodic_checks(&scheduler_exit, || false, || checks.send(()).unwrap()).await;
            });
            assert_eq!(observed.recv().await, Some(()));

            for failed in [false, true] {
                exit.review_exit().unwrap();
                let request = exit.request().unwrap().unwrap();
                if failed {
                    exit.fail_with_report(&["fixture cleanup failed".to_owned()], &[], &[]).unwrap();
                } else {
                    exit.await_decision(&request.request_id, request.clone(), vec![])
                        .unwrap();
                }
                tokio::time::sleep(Duration::from_secs(121)).await;
                assert!(observed.try_recv().is_err());
                assert!(!scheduler.is_finished());
                assert!(exit.cancel(&request.request_id));
                assert_eq!(observed.recv().await, Some(()));
            }

            exit.begin_update().unwrap();
            tokio::time::sleep(Duration::from_secs(121)).await;
            assert!(observed.try_recv().is_err());
            assert!(!scheduler.is_finished());
            exit.finish_update();
            assert_eq!(observed.recv().await, Some(()));
            scheduler.abort();
            assert!(scheduler.await.unwrap_err().is_cancelled());
        });
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root owns the paused-time runtime and the App-style Maintenance result receiver"
)]
fn explicit_maintenance_stop_then_cancel_restarts_one_periodic_loop() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(async {
            let owner = Arc::new(TaskSupervisor::new(
                tokio::runtime::Handle::current(),
                || {},
                |_| {},
            ));
            let exit = Arc::new(ExitCoordinator::default());
            let (checks, mut observed) = tokio::sync::mpsc::unbounded_channel();
            let start = || {
                let stopping = Arc::clone(&owner);
                let loop_exit = Arc::clone(&exit);
                let checks = checks.clone();
                owner
                    .submit_reported(
                        "agentConnectorPeriodicChecks",
                        TaskLifetime::Maintenance,
                        async move {
                            run_periodic_checks(
                                &loop_exit,
                                || stopping.maintenance_stopping(),
                                || checks.send(()).unwrap(),
                            )
                            .await;
                            Ok(())
                        },
                    )
                    .map_err(ErrorInput::from)
            };
            start().unwrap();
            assert_eq!(observed.recv().await, Some(()));
            exit.review_exit().unwrap();
            let request = exit.request().unwrap().unwrap();
            exit.await_decision(&request.request_id, request.clone(), vec![])
                .unwrap();
            owner.stop_maintenance();
            assert!(exit.cancel(&request.request_id));
            assert!(
                owner
                    .resume_maintenance(&exit, Duration::from_secs(2), start)
                    .await
                    .unwrap()
            );
            assert!(
                !owner
                    .resume_maintenance(&exit, Duration::from_secs(2), || panic!(
                        "duplicate restart"
                    ))
                    .await
                    .unwrap()
            );
            assert_eq!(observed.recv().await, Some(()));
            assert!(observed.try_recv().is_err());
            owner.stop_maintenance();
            owner.finish_work(Duration::from_secs(2)).await.unwrap();
        });
}

#[test]
fn connector_npm_fails_closed_and_publishes_the_missing_runtime_reason() {
    let mut runtime = sdable_core::openspec::OpenSpecRuntimeStatus {
        node: sdable_core::node_runtime::NodeRuntimeStatus {
            available: true,
            supported: true,
            command: Some("/managed/node".into()),
            version: Some("v24.15.0".into()),
            minimum_version: "20.19.0".into(),
            source: Some("selected".into()),
            npm: None,
        },
        execution_basis: None,
        node_candidates: Vec::new(),
        node_selection: "selected".into(),
        cli_available: false,
        cli_path: None,
        cli_version: None,
    };
    let error = connector_npm(&runtime).unwrap_err();
    assert_eq!(
        error.as_error().to_string(),
        "The selected Node runtime does not provide npm"
    );
    let mut owner = ConnectorUpdateOwner::default();
    owner.unavailable(&error.as_error().to_string());
    assert!(owner.snapshot().iter().all(|state| {
        state.detail.as_deref() == Some("The selected Node runtime does not provide npm")
    }));
    runtime.node.npm = Some(sdable_core::node_runtime::NodeNpmRuntime {
        command: "/managed/npm".into(),
        version: "11.0.0".into(),
    });
    assert_eq!(
        connector_npm(&runtime).unwrap(),
        std::path::PathBuf::from("/managed/npm")
    );
}

fn bases() -> BTreeMap<String, ConnectorUpdateBasis> {    ["codex", "claude"]
        .into_iter()
        .map(|adapter| {
            (
                adapter.into(),
                ConnectorUpdateBasis {
                    node_digest: "original-node".into(),
                    selected_client: None,
                },
            )
        })
        .collect()
}

#[cfg(unix)]
async fn empty_directory_fixture(
    root: &std::path::Path,
) -> crate::agent_connectors::npm_directory::DirectorySnapshot {
    use base64::Engine;
    use sha2::Digest;
    use std::os::unix::fs::PermissionsExt;
    let compressed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut archive = tar::Builder::new(compressed);
    for (path, body) in [
        (
            "package/package.json",
            r#"{"name":"@sdable/connector-catalog","version":"1.0.0"}"#,
        ),
        (
            "package/catalog.json",
            r#"{"schemaVersion":1,"connectors":[]}"#,
        ),
        ("package/catalog.schema.json", "{}"),
        ("package/LICENSE", "fixture license"),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive
            .append_data(&mut header, path, body.as_bytes())
            .unwrap();
    }
    let bytes = archive.into_inner().unwrap().finish().unwrap();
    let integrity = format!(
        "sha512-{}",
        base64::engine::general_purpose::STANDARD.encode(sha2::Sha512::digest(&bytes))
    );
    std::fs::write(
        root.join("registry-result.json"),
        serde_json::json!({
            "status":"verified", "integrity":null,
            "archive": {
                "name":"@sdable/connector-catalog", "version":"1.0.0",
                "integrity":integrity, "url":"http://127.0.0.1:4873/catalog.tgz",
                "bytes":base64::engine::general_purpose::STANDARD.encode(&bytes),
            },
        })
        .to_string(),
    )
    .unwrap();
    let node = root.join("fixture-node");
    std::fs::write(
        &node,
        r#"#!/bin/sh
exec /bin/cat "$(/usr/bin/dirname "$0")/registry-result.json"
"#,
    )
    .unwrap();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = crate::application_configuration::ConnectorConfiguration {
        catalog_package: "@sdable/connector-catalog".into(),
        catalog_tag: "stable".into(),
        npm_registry: "http://127.0.0.1:4873/".into(),
        check_interval_seconds: 21600,
    };
    crate::agent_connectors::npm_directory::read_directory(
        &config,
        std::path::Path::new("/unused-npm"),
        &node,
    )
    .await
    .unwrap()
}

#[cfg(unix)]
#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root owns the runtime and the original Connector check guard/state"
)]
fn successful_check_and_late_projection_unwind_preserve_the_completed_owner_snapshot() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let checking = AtomicBool::new(true);
            let revision = AtomicU64::new(7);
            let owner = Mutex::new(ConnectorUpdateOwner::default());
            let root = tempfile::tempdir().unwrap();
            let snapshot = receive_check(&checking, &owner, 7, &revision, async {
                assert!(checking.load(Ordering::SeqCst));
                let directory = empty_directory_fixture(root.path()).await;
                let mut owner = owner.lock().unwrap();
                owner.begin(7, bases());
                assert!(owner.finish(7, 7, root.path(), Ok(directory), 100));
                Ok(owner.snapshot())
            })
            .await
            .unwrap();
            assert!(!checking.load(Ordering::SeqCst));
            assert!(
                snapshot
                    .iter()
                    .all(|state| state.state == "checked" && state.checked_at == Some(100))
            );
            let error =
                project_check(Ok(snapshot), || panic!("completed check event failed")).unwrap_err();
            assert_eq!(
                error.code,
                ErrorScope::named("hostTaskPanicked").descriptor().code
            );
            let current = owner.lock().unwrap().snapshot();
            assert!(
                current
                    .iter()
                    .all(|state| state.state == "checked" && state.checked_at == Some(100))
            );
        });
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root awaits both ordinary failure and unwind through the original Connector check owner"
)]
fn check_err_and_unwind_end_checking_and_keep_source_identity_through_projection_failure() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            for panic_work in [false, true] {
                let checking = AtomicBool::new(true);
                let revision = AtomicU64::new(7);
                let owner = Mutex::new(ConnectorUpdateOwner::default());
                let producer = SCOPE.message("directory failed at its producer");
                let error = receive_check(&checking, &owner, 7, &revision, async {
                    owner.lock().unwrap().begin(7, bases());
                    assert!(checking.load(Ordering::SeqCst));
                    if panic_work {
                        panic!("directory check unwound");
                    }
                    Err::<(), _>(producer.clone().into())
                })
                .await
                .unwrap_err();
                assert!(!checking.load(Ordering::SeqCst));
                if !panic_work {
                    assert_eq!(error.error_id(), producer.error_id());
                    assert_eq!(error.code, producer.code);
                }
                let states = owner.lock().unwrap().snapshot();
                for state in states {
                    assert_eq!(state.state, "failed");
                    let stored = crate::response::error_from_response(
                        &serde_json::to_value(state.diagnostic.unwrap()).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(stored.error_id(), error.error_id());
                    assert_eq!(stored.code, error.code);
                }
                let projected = project_check::<()>(Err(error.clone()), || {
                    panic!("failure event also unwound")
                })
                .unwrap_err();
                assert_eq!(projected.error_id(), error.error_id());
                assert_eq!(projected.code, error.code);
                assert_eq!(
                    projected.diagnostic_data()["handlingErrors"]
                        .as_array()
                        .unwrap()
                        .len(),
                    1
                );
            }
        });
}

#[test]
#[allow(
    clippy::disallowed_methods,
    reason = "Synchronous test root injects a poisoned owner solely to verify primary-error preservation without production lock repair"
)]
fn failed_owner_save_keeps_primary_and_old_basis_failure_does_not_publish_stale_error() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let checking = AtomicBool::new(true);
            let revision = AtomicU64::new(8);
            let owner = Mutex::new(ConnectorUpdateOwner::default());
            owner.lock().unwrap().begin(7, bases());
            let producer = SCOPE.message("old check failed");
            let error = receive_check(&checking, &owner, 7, &revision, async {
                Err::<(), _>(producer.clone().into())
            })
            .await
            .unwrap_err();
            assert_eq!(error.error_id(), producer.error_id());
            assert!(!checking.load(Ordering::SeqCst));
            assert!(
                owner
                    .lock()
                    .unwrap()
                    .snapshot()
                    .iter()
                    .all(|state| state.state == "unchecked" && state.diagnostic.is_none())
            );
            owner.lock().unwrap().begin(8, bases());
            let _ = crate::response::unwind::sync(
                "injectConnectorOwnerPoison",
                AssertUnwindSafe(|| {
                    let _locked = owner.lock().unwrap();
                    panic!("inject unavailable failure-save owner");
                }),
            );
            checking.store(true, Ordering::SeqCst);
            let error = receive_check(&checking, &owner, 8, &revision, async {
                Err::<(), _>(producer.clone().into())
            })
            .await
            .unwrap_err();
            assert_eq!(error.error_id(), producer.error_id());
            assert_eq!(error.code, producer.code);
            assert_eq!(
                error.diagnostic_data()["handlingErrors"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            assert!(!checking.load(Ordering::SeqCst));
            assert!(
                owner.is_poisoned(),
                "production does not silently repair the failed owner"
            );
        });
}
