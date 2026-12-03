#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots drive production async workspace preparation on the shared runtime."
)]
use super::*;
use std::{os::unix::fs::PermissionsExt, time::Duration};

#[test]
fn preparation_command_uses_workspace_and_selected_node_and_records_failures() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let node = bin.join("node");
    std::fs::write(&node, "#!/bin/sh\necho SELECTED_NODE\n").unwrap();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let node = sdable_core::node_runtime::NodeExecutionBasis {
        command: node,
        version: "test".into(),
        digest: "node:test".into(),
    };
    let project = ProjectId::from("project:test".to_string());
    let attempt = sdable_core::authority::AttemptId::from("attempt:test".to_string());
    let mut store = sdable_core::runtime::RuntimeStore::default();
    store
        .set_workspace_command(
            project.clone(),
            "node > prepared.txt; echo dependency-error >&2; exit 7".into(),
        )
        .unwrap();
    let mut run = store
        .begin_workspace_preparation(
            &project,
            &attempt,
            root.path(),
            &sdable_core::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            node.digest.clone(),
            1,
        )
        .unwrap()
        .unwrap();
    let output = tauri::async_runtime::block_on(run_workspace_command(
        root.path(),
        &run.command,
        Some(&node),
        Duration::from_secs(5),
    ));
    settle_preparation(&mut run, output, 2);
    assert_eq!(run.status, WorkspacePreparationStatus::Failed);
    assert_eq!(run.exit_code, Some(7));
    assert!(run.output.contains("dependency-error"));
    assert!(
        run.diagnostic.as_ref().unwrap()["data"]["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("Command exited")
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("prepared.txt"))
            .unwrap()
            .trim(),
        "SELECTED_NODE"
    );
    store.finish_workspace_preparation(run).unwrap();
    let mut retry = store
        .begin_workspace_preparation(
            &project,
            &attempt,
            root.path(),
            &sdable_core::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            node.digest.clone(),
            3,
        )
        .unwrap()
        .unwrap();
    settle_preparation(
        &mut retry,
        tauri::async_runtime::block_on(run_workspace_command(
            root.path(),
            "echo done",
            Some(&node),
            Duration::from_secs(5),
        )),
        4,
    );
    assert_eq!(retry.status, WorkspacePreparationStatus::Succeeded);
    assert!(retry.diagnostic.is_none());
    store.finish_workspace_preparation(retry).unwrap();
}

#[test]
fn preparation_timeout_is_a_failure_and_output_is_bounded() {
    let root = tempfile::tempdir().unwrap();
    let node = sdable_core::node_runtime::NodeExecutionBasis {
        command: "/usr/bin/node".into(),
        version: "test".into(),
        digest: "test".into(),
    };
    let error = tauri::async_runtime::block_on(run_workspace_command(
        root.path(),
        "sleep 5",
        Some(&node),
        Duration::from_millis(20),
    ))
    .unwrap_err();
    assert!(error.as_error().to_string().contains("timed out"));
    let mut store = sdable_core::runtime::RuntimeStore::default();
    let project = ProjectId::from("p".to_string());
    store
        .set_workspace_command(project.clone(), "test".into())
        .unwrap();
    let mut run = store
        .begin_workspace_preparation(
            &project,
            &sdable_core::authority::AttemptId::from("a".to_string()),
            root.path(),
            &sdable_core::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            "node".into(),
            1,
        )
        .unwrap()
        .unwrap();
    settle_preparation(&mut run, Err(error), 2);
    assert_eq!(run.status, WorkspacePreparationStatus::Failed);
    let output = tauri::async_runtime::block_on(run_workspace_command(
        root.path(),
        "echo end",
        Some(&node),
        Duration::from_secs(5),
    ))
    .unwrap();
    let output = std::process::Output {
        stdout: "正文🙂".repeat(20_000).into_bytes(),
        ..output
    };
    settle_preparation(&mut run, Ok(output), 3);
    assert!(run.output_truncated);
    assert_eq!(run.output.chars().count(), 16_000);
}

#[test]
fn preparation_primary_survives_persistence_and_ownership_failures() {
    use sdable_core::error::ErrorScope;
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:preparation-errors".to_string());
    let attempt = sdable_core::authority::AttemptId::from("attempt:errors".to_string());
    let mut store = sdable_core::runtime::RuntimeStore::default();
    store
        .set_workspace_command(project.clone(), "test".into())
        .unwrap();
    let run = store
        .begin_workspace_preparation(
            &project,
            &attempt,
            root.path(),
            &sdable_core::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            "node".into(),
            1,
        )
        .unwrap()
        .unwrap();
    let primary = ErrorScope::named("previewServiceStartupFailed").source(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "worker denied",
    ));
    let handling = ErrorScope::named("projectPreparation").message("persistence denied");
    let mut failed = run.clone();
    settle_preparation(&mut failed, Err(primary.clone().into()), 2);
    let error = finish_preparation(
        failed.clone(),
        |_| Err(handling.clone().into()),
        || panic!("ownership must not be rechecked after persistence fails"),
    )
    .unwrap_err();
    let projected = ErrorScope::named("previewServiceStartupFailed").capture(error);
    assert_eq!(projected.code, primary.code);
    assert_eq!(
        projected.diagnostic_data()["handlingErrors"][0]["code"],
        handling.code.get()
    );
    assert!(
        projected
            .diagnostic_data()
            .to_string()
            .contains("worker denied")
    );

    let error =
        finish_preparation(failed, |_| Ok(()), || Err(handling.clone().into())).unwrap_err();
    let projected = ErrorScope::named("previewServiceStartupFailed").capture(error);
    assert_eq!(projected.code, primary.code);
    assert_eq!(
        projected.diagnostic_data()["handlingErrors"][0]["code"],
        handling.code.get()
    );

    let error =
        finish_preparation(run.clone(), |_| Err(handling.clone().into()), || Ok(())).unwrap_err();
    assert_eq!(
        ErrorScope::named("previewServiceStartupFailed")
            .capture(error)
            .code,
        handling.code
    );
    assert!(finish_preparation(run, |_| Ok(()), || Ok(())).is_ok());
}
