#![cfg(test)]
use super::*;

#[test]
fn reconstruction_invalidates_old_success_and_failed_retry_uses_latest_command() {
    let mut store = RuntimeStore::default();
    let project = ProjectId::from("p".to_owned());
    let attempt = AttemptId::from("a".to_owned());
    let original = WorkspacePreparationBasis {
        workspace_id: "w".to_owned().into(),
        revision: 1,
    };
    let rebuilt = WorkspacePreparationBasis {
        revision: 2,
        ..original.clone()
    };
    let path = Path::new("/managed/w");
    store
        .begin_workspace_preparation(&project, &attempt, path, &original, "node".into(), 1)
        .unwrap();
    store
        .set_workspace_command(project.clone(), "latest".into())
        .unwrap();
    assert!(
        store
            .begin_workspace_preparation(&project, &attempt, path, &original, "node".into(), 2)
            .unwrap()
            .is_none()
    );
    let mut recovery = store
        .begin_workspace_preparation_with_command(
            &project,
            &attempt,
            path,
            &rebuilt,
            "node".into(),
            3,
            Some("approved setup".into()),
        )
        .unwrap()
        .unwrap();
    assert_eq!(recovery.command, "approved setup");
    recovery.status = WorkspacePreparationStatus::Failed;
    recovery.error = Some("setup failed".into());
    store
        .finish_workspace_preparation(recovery.clone())
        .unwrap();
    let mut retry = store
        .begin_workspace_preparation_with_command(
            &project,
            &attempt,
            path,
            &rebuilt,
            "node".into(),
            4,
            Some("approved setup".into()),
        )
        .unwrap()
        .unwrap();
    assert_eq!(retry.command, "latest");
    assert_eq!(retry.run_count, 3);
    assert!(store.finish_workspace_preparation(recovery).is_err());
    retry.status = WorkspacePreparationStatus::Succeeded;
    store.finish_workspace_preparation(retry).unwrap();
    let restored: RuntimeStore =
        serde_json::from_value(serde_json::to_value(store).unwrap()).unwrap();
    let runs = restored.workspace_preparations(&project);
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[2].status, WorkspacePreparationStatus::Skipped);
    assert_eq!(runs[2].workspace_basis, Some(original));
    assert_eq!(runs[0].workspace_basis, Some(rebuilt));
}
#[test]
fn preparation_is_attempt_scoped_and_recovery_is_explicit() {
    let mut store = RuntimeStore::default();
    let project = ProjectId::from("project:test".to_string());
    let attempt = AttemptId::from("attempt:one".to_string());
    let path = Path::new("/managed/one");
    store
        .set_workspace_command(project.clone(), "install original".into())
        .unwrap();
    let run = store
        .begin_workspace_preparation(
            &project,
            &attempt,
            path,
            &crate::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            "node".into(),
            1,
        )
        .unwrap()
        .unwrap();
    assert!(
        store
            .begin_workspace_preparation(
                &project,
                &attempt,
                path,
                &crate::runtime::WorkspacePreparationBasis {
                    workspace_id: "w".to_owned().into(),
                    revision: 1
                },
                "node".into(),
                2
            )
            .is_err()
    );
    assert_eq!(store.reconcile_interrupted_operations(), 1);
    store
        .set_workspace_command(project.clone(), "new command".into())
        .unwrap();
    let mut retry = store
        .begin_workspace_preparation(
            &project,
            &attempt,
            path,
            &crate::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            "node".into(),
            3,
        )
        .unwrap()
        .unwrap();
    assert_eq!(run.command, "install original");
    assert_eq!(retry.command, "new command");
    assert_eq!(retry.run_count, 2);
    retry.status = WorkspacePreparationStatus::Succeeded;
    retry.finished_at_ms = Some(4);
    store.finish_workspace_preparation(retry).unwrap();
    assert!(
        store
            .begin_workspace_preparation(
                &project,
                &attempt,
                path,
                &crate::runtime::WorkspacePreparationBasis {
                    workspace_id: "w".to_owned().into(),
                    revision: 1
                },
                "node2".into(),
                5
            )
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .begin_workspace_preparation(
                &project,
                &attempt,
                Path::new("/other"),
                &crate::runtime::WorkspacePreparationBasis {
                    workspace_id: "w".to_owned().into(),
                    revision: 1
                },
                "node".into(),
                6
            )
            .is_err()
    );
    let next = store
        .begin_workspace_preparation(
            &project,
            &AttemptId::from("attempt:two".to_string()),
            path,
            &crate::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            "node".into(),
            7,
        )
        .unwrap()
        .unwrap();
    assert_eq!(next.command, "new command");
}
#[test]
fn changed_command_invalidates_qualification() {
    let mut store = RuntimeStore::default();
    let project = ProjectId::from("project:test".to_string());
    let service = ServiceId::parse("web").unwrap();
    store.put_setup_qualification(ProjectSetupQualification {
        project_id: project.clone(),
        service_id: service.clone(),
        target_ref: "main".into(),
        service_digest: "service".into(),
        setup_basis: "setup".into(),
        node_runtime_basis: "node".into(),
        test_run_id: "test".into(),
        passed_at_ms: 1,
    });
    store
        .set_workspace_command(project.clone(), "prepare".into())
        .unwrap();
    assert!(store.setup_qualification(&project, &service).is_none());
    assert_eq!(store.workspace_command(&project), "prepare");
}

#[test]
fn empty_configuration_skips_and_receipts_survive_serialization() {
    let mut store = RuntimeStore::default();
    let project = ProjectId::from("project:test".to_string());
    store
        .set_workspace_command(project.clone(), "  \n".into())
        .unwrap();
    let run = store
        .begin_workspace_preparation(
            &project,
            &AttemptId::from("a".to_string()),
            Path::new("/w"),
            &crate::runtime::WorkspacePreparationBasis {
                workspace_id: "w".to_owned().into(),
                revision: 1,
            },
            String::new(),
            1,
        )
        .unwrap()
        .unwrap();
    assert_eq!(run.status, WorkspacePreparationStatus::Skipped);
    let restored: RuntimeStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    assert_eq!(restored.workspace_preparations(&project).len(), 1);
}
