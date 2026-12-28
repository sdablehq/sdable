#![cfg(test)]
use super::*;
#[test]
fn runtime_basis_commit_preserves_committed_preparation_updates() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("runtime.json");
    let project = ProjectId::from("project:test".to_string());
    crate::control_plane::project_files::create_test_project_file(
        &path,
        &project,
        RuntimeStore::default(),
    );
    let controller = PreviewController::new();
    controller.register(&project, path.clone()).unwrap();
    controller
        .update_store(&project, |store| {
            (store.set_workspace_command(project.clone(), "prepare".into()))
                .map_err(sdable_core::error::ErrorInput::message)
        })
        .unwrap();
    controller
        .update_store(&project, |store| {
            store.create_runtime_basis(
                &project,
                &sdable_core::authority::ChangeId::from("change".to_string()),
                AttemptId::from("attempt".to_string()),
                None,
                1,
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        controller
            .snapshot(&project)
            .unwrap()
            .workspace_command(&project),
        "prepare"
    );
    assert_eq!(
        crate::control_plane::project_files::read_test_project_file::<RuntimeStore>(
            &path, &project
        )
        .workspace_command(&project),
        "prepare"
    );
    assert!(
        controller
            .update_store(&project, |store| (store
                .set_workspace_command(project.clone(), "\0".into()))
            .map_err(sdable_core::error::ErrorInput::message))
            .is_err()
    );
    assert_eq!(
        controller
            .snapshot(&project)
            .unwrap()
            .workspace_command(&project),
        "prepare"
    );
}
#[test]
fn project_files_reject_foreign_objects_and_missing_storage_without_publishing() {
    let root = tempfile::tempdir().unwrap();
    let controller = PreviewController::new();
    let first = ProjectId::from("first".to_string());
    let second = ProjectId::from("second".to_string());
    for project in [&first, &second] {
        let path = root.path().join(format!("{}.json", project.as_str()));
        crate::control_plane::project_files::create_test_project_file(
            &path,
            project,
            RuntimeStore::default(),
        );
        controller.register(project, path).unwrap();
    }
    controller
        .update_store(&first, |store| {
            (store.set_workspace_command(first.clone(), "private first".into()))
                .map_err(sdable_core::error::ErrorInput::message)
        })
        .unwrap();
    assert_eq!(
        controller
            .snapshot(&second)
            .unwrap()
            .workspace_command(&second),
        ""
    );
    assert!(
        controller
            .update_store(&second, |store| (store
                .set_workspace_command(first.clone(), "wrong owner".into()))
            .map_err(sdable_core::error::ErrorInput::message))
            .is_err()
    );
    assert_eq!(
        controller
            .snapshot(&first)
            .unwrap()
            .workspace_command(&first),
        "private first"
    );
    assert_eq!(controller.all_snapshots().unwrap().len(), 2);
    let path = root.path().join("first.json");
    // Windows keeps the pooled SQLite writer open independently of the
    // controller. Close only that writer before simulating storage loss.
    #[cfg(windows)]
    sdable_core::project_storage::close_project_storage(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(controller.snapshot(&first).is_err());
    assert!(
        controller
            .update_store(&first, |store| (store
                .set_workspace_command(first.clone(), "lost".into()))
            .map_err(sdable_core::error::ErrorInput::message))
            .is_err()
    );
    assert!(!path.exists());
    assert!(controller.all_snapshots().is_err());
    controller.remove(&first).unwrap();
    assert!(controller.snapshot(&first).is_err());
    assert!(controller.snapshot(&second).is_ok());
}
