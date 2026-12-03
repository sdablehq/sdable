#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the Host runtime"
)]
use super::*;
use crate::native_preview::acceptance_resources::{
    repository_root, repository_source, staged_driver,
};
use std::os::unix::fs::PermissionsExt;
use std::{path::PathBuf, process::Command, time::Duration};

fn report_evidence(output: &str) {
    for line in output.lines() {
        for marker in [
            "SDABLE_NATIVE_TEMPORARY=",
            "SDABLE_NATIVE_PHASE=",
            "SDABLE_NATIVE_EVIDENCE=",
            "SDABLE_NATIVE_REASON=",
        ] {
            if let Some(start) = line.find(marker) {
                let value = &line[start + marker.len()..];
                let observed = if marker == "SDABLE_NATIVE_REASON=" {
                    value.trim()
                } else {
                    value.split_whitespace().next().unwrap_or("")
                };
                if !observed.is_empty() {
                    println!("{marker}{observed}");
                    if marker == "SDABLE_NATIVE_TEMPORARY=" {
                        let phase_path = PathBuf::from(observed).join("current-phase.txt");
                        if let Ok(phase) = std::fs::read_to_string(phase_path) {
                            println!("SDABLE_NATIVE_LAST_PHASE={}", phase.trim());
                        }
                    }
                }
            }
        }
    }
}

fn process_started(pid: u32) -> Result<String, String> {
    let observed = Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .output()
        .map_err(|error| error.to_string())?;
    if !observed.status.success() {
        return Err(format!(
            "Could not inspect native process identity: {}",
            observed.status
        ));
    }
    let started = String::from_utf8_lossy(&observed.stdout)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if started.is_empty() {
        return Err("Native process identity is unavailable".into());
    }
    Ok(started)
}

fn register_cua(runtime: &Runtime, resource_dir: &std::path::Path) -> Result<(), String> {
    let pid = runtime.supervisor_pid();
    crate::file_publication::publish_cache(
        &resource_dir.join("native.json"),
        &serde_json::json!({
            "schemaVersion": 1,
            "groups": [{
                "role": "cua",
                "supervisorPid": pid,
                "supervisorStartedAt": process_started(pid)?,
            }],
        }),
    )
    .map_err(|error| error.as_error().to_string())
}

fn register_node(resource_dir: &std::path::Path, pid: u32) -> Result<(), String> {
    let receipt_path = resource_dir.join("native.json");
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&receipt_path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?;
    let groups = receipt["groups"]
        .as_array()
        .filter(|groups| groups.len() == 1 && groups[0]["role"] == "cua")
        .ok_or("Host Cua registration is missing before Node launch")?;
    crate::file_publication::publish_cache(
        &receipt_path,
        &serde_json::json!({
            "schemaVersion": 1,
            "groups": [groups[0].clone(), serde_json::json!({
                "role": "node",
                "supervisorPid": pid,
                "supervisorStartedAt": process_started(pid)?,
            })],
        }),
    )
    .map_err(|error| error.as_error().to_string())
}

fn report_receipt_phase() {
    let Some(directory) = std::env::var_os("SDABLE_TEST_RESOURCE_DIR") else {
        return;
    };
    let Ok(bytes) = std::fs::read(PathBuf::from(directory).join("native.json")) else {
        return;
    };
    let Ok(receipt) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(root) = receipt["runtimeRoot"].as_str() else {
        return;
    };
    report_evidence(&format!("SDABLE_NATIVE_TEMPORARY={root}"));
    let evidence = PathBuf::from(root).join("failure.json");
    if evidence.is_file() {
        println!("SDABLE_NATIVE_EVIDENCE={}", evidence.display());
    }
}

fn with_registered_runtime<T>(
    driver: &std::path::Path,
    operation: impl FnOnce(&std::path::Path, &std::path::Path) -> Result<T, String>,
) -> Result<T, String> {
    let resource_dir = std::env::var_os("SDABLE_TEST_RESOURCE_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or("SDABLE_TEST_RESOURCE_DIR must be an absolute existing directory")?;
    with_runtime_instance(driver, None, |runtime| {
        register_cua(runtime, &resource_dir).map_err(sdable_core::error::ErrorInput::message)?;
        operation(&runtime.socket(), &resource_dir).map_err(sdable_core::error::ErrorInput::message)
    })
    .map_err(|error| error.as_error().to_string())
}

fn run_native_script(script: &str, opt_in: &str) {
    let root = repository_root();
    let node = std::env::var_os("SDABLE_NATIVE_ACCEPTANCE_NODE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .expect("set SDABLE_NATIVE_ACCEPTANCE_NODE to an absolute Node executable");
    let driver = staged_driver();
    let output = match with_registered_runtime(&driver, |socket, resource_dir| {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                crate::control_plane::process::REGISTERED_START_GATE,
                "sdable-native-gate",
            ])
            .arg(&node)
            .arg(root.join(script))
            .current_dir(&root)
            .env_remove("SDABLE_NATIVE_ACCEPTANCE")
            .env(opt_in, "1")
            .env("SDABLE_NATIVE_CUA_SOCKET", socket);
        let resource_dir = resource_dir.to_path_buf();
        tauri::async_runtime::block_on(
            crate::control_plane::process::output_with_registered_start_async(
                command,
                move |pid| {
                    register_node(&resource_dir, pid)
                        .map_err(sdable_core::error::ErrorInput::message)
                },
                Duration::from_secs(2400),
                "isolated native acceptance",
            ),
        )
        .map_err(|error| error.as_error().to_string())
    }) {
        Ok(output) => output,
        Err(error) => {
            report_evidence(&error);
            report_receipt_phase();
            let reason = if error.contains("timed out after") {
                "acceptance process timed out after 2400 seconds"
            } else if error.contains("Host Cua runtime startup timed out") {
                "Host Cua runtime startup timed out"
            } else {
                "Host-owned driver or acceptance process failed"
            };
            panic!("{script}: {reason}");
        }
    };
    report_evidence(&String::from_utf8_lossy(&output.stdout));
    report_evidence(&String::from_utf8_lossy(&output.stderr));
    if !output.status.success() {
        panic!(
            "{script} exited {}; inspect SDABLE_NATIVE_EVIDENCE",
            output.status
        );
    }
    println!("{script} passed in a Host-owned native driver lifecycle");
}

#[test]
#[ignore = "requires isolated Codex connector installation, credentials, and desktop focus"]
fn change_history_native() {
    run_native_script(
        repository_source!("quality/checks/verify-change-history-native.ts"),
        "SDABLE_CHANGE_HISTORY_NATIVE",
    );
}

#[test]
#[ignore = "requires isolated installed Codex connector, credentials, and desktop focus"]
fn permissions_native() {
    run_native_script(
        repository_source!("quality/checks/verify-permissions-native.ts"),
        "SDABLE_PERMISSIONS_NATIVE",
    );
}
#[test]
fn host_runtime_closes_liveness_and_reaps_after_success_and_failure() {
    let root = tempfile::tempdir().unwrap();
    let driver = root.path().join("driver");
    let receipt = root.path().join("closed");
    std::fs::write(
        &driver,
        format!(
            r#"#!/usr/bin/env python3
import sys,socket,os
s=socket.socket(socket.AF_UNIX)
s.bind(sys.argv[sys.argv.index('--socket')+1]);s.listen()
open({:?},'w').write(str(os.getpid()))
sys.stdin.buffer.read()
open({:?},'w').write('closed')
"#,
            root.path().join("pid").to_str().unwrap(),
            receipt.to_str().unwrap()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755)).unwrap();
    for fail in [false, true] {
        let result = with_runtime(&driver, None, |socket| {
            assert!(socket.exists());
            if fail {
                Err("operation refused".into())
            } else {
                Ok(42)
            }
        });
        assert_eq!(result.is_err(), fail);
        assert_eq!(std::fs::read_to_string(&receipt).unwrap(), "closed");
        let pid: i32 = std::fs::read_to_string(root.path().join("pid"))
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(
            unsafe { libc::kill(pid, 0) },
            -1,
            "owned child must be reaped"
        );
        std::fs::remove_file(&receipt).unwrap();
    }
    let invalid_resource_directory = root.path().join("resource-parent-is-a-file");
    std::fs::write(&invalid_resource_directory, b"not a directory").unwrap();
    let result = with_runtime_instance(&driver, None, |runtime| {
        register_cua(runtime, &invalid_resource_directory)
            .map_err(sdable_core::error::ErrorInput::message)
    });
    assert!(
        result.is_err(),
        "registration must fail without a resource directory"
    );
    assert_eq!(std::fs::read_to_string(&receipt).unwrap(), "closed");
    let pid: i32 = std::fs::read_to_string(root.path().join("pid"))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        -1,
        "failed registration must reap Cua"
    );
}

#[test]
#[ignore = "requires isolated macOS packaged App and desktop focus"]
fn lifecycle_guide_native() {
    run_native_script(
        repository_source!("quality/checks/verify-lifecycle-guide-native.ts"),
        "SDABLE_LIFECYCLE_GUIDE_NATIVE",
    );
}

#[test]
#[ignore = "requires current local Connector registry, isolated Codex authentication and native desktop"]
fn agent_native_facts() {
    run_native_script(
        repository_source!("quality/checks/verify-change-history-native.ts"),
        "SDABLE_AGENT_NATIVE_FACTS",
    );
}
