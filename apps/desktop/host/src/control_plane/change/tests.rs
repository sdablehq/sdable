#![cfg(test)]
use super::*;

pub(crate) fn make_controller(store: AuthorityStore, path: PathBuf) -> ChangeController {
    let projects: std::collections::BTreeSet<_> = store
        .changes()
        .map(|change| change.project_id.clone())
        .collect();
    assert_eq!(projects.len(), 1);
    let project = projects.into_iter().next().unwrap();
    let path = path.with_extension("sqlite3");
    sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let mut database =
        sdable_core::project_storage::ProjectDatabase::open(&path, &project).unwrap();
    AuthorityRepository::import_project_records(&mut database, &project, &store).unwrap();
    drop(database);
    drop(AuthorityRepository::open_project(&path, &project).unwrap());
    reopen_controller(path)
}

pub(super) fn database_path(controller: &ChangeController, project: &ProjectId) -> PathBuf {
    controller
        .image_resources(project)
        .unwrap()
        .with_extension("sqlite3")
}

pub(crate) fn reopen_controller(path: PathBuf) -> ChangeController {
    let database = rusqlite::Connection::open(&path).unwrap();
    let project: String = database
        .query_row(
            "SELECT owner_project_id FROM project_storage_owner WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    drop(database);
    let project = ProjectId::from(project);
    std::fs::create_dir_all(path.with_extension("resources")).unwrap();
    let controller = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&path.with_extension("principles")),
        path.with_extension("principles"),
        None,
    ));
    controller
        .register(
            project.clone(),
            AuthorityRepository::open_project(&path, &project).unwrap(),
            path.with_extension("resources"),
        )
        .unwrap();
    controller
}

#[test]
fn locked_project_database_does_not_block_another_project_commit_or_reopen() {
    use sdable_core::authority::{CommandId, CreateChangeInput};
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    let directory = tempfile::tempdir().unwrap();
    let controller = Arc::new(ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&directory.path().join("global-principles.json")),
        directory.path().join("global-principles.json"),
        None,
    )));
    let mut projects = Vec::new();
    for name in ["a", "b"] {
        let project = ProjectId::from(name.to_string());
        let path = directory.path().join(format!("{name}.sqlite3"));
        let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
        let change = repo
            .create_change(
                &project,
                CommandId::from(format!("create-{name}")),
                CreateChangeInput {
                    title: format!("{name} Draft"),
                    description: "Original".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let resources = directory.path().join(format!("{name}-resources"));
        std::fs::create_dir(&resources).unwrap();
        controller
            .register(project.clone(), repo, resources)
            .unwrap();
        projects.push((project, path, change));
    }
    let (a, a_path, a_change) = projects.remove(0);
    let (b, b_path, b_change) = projects.remove(0);
    let a_id = a_change.id.clone();
    let locked = rusqlite::Connection::open(&a_path).unwrap();
    locked.execute_batch("BEGIN IMMEDIATE").unwrap();
    let other = Arc::clone(&controller);
    let (started, entered) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        started.send(()).unwrap();
        other.update_authority(
            &a,
            &a_change.id,
            &[CommandId::from("edit-a".to_string())],
            &[],
            |store| {
                store
                    .update_change_draft(
                        &a,
                        &a_change.id,
                        CommandId::from("edit-a".to_string()),
                        a_change.revision,
                        "A edited".into(),
                        "A changed".into(),
                        vec![],
                        vec![],
                        vec![],
                        Some("main".into()),
                    )
                    .map_err(sdable_core::error::ErrorInput::source)
            },
        )
    });
    entered.recv_timeout(Duration::from_secs(2)).unwrap();
    let started_at = Instant::now();
    let updated_b = controller
        .update_authority(
            &b,
            &b_change.id,
            &[CommandId::from("edit-b".to_string())],
            &[],
            |store| {
                store
                    .update_change_draft(
                        &b,
                        &b_change.id,
                        CommandId::from("edit-b".to_string()),
                        b_change.revision,
                        "B edited".into(),
                        "B changed".into(),
                        vec![],
                        vec![],
                        vec![],
                        Some("main".into()),
                    )
                    .map_err(sdable_core::error::ErrorInput::source)
            },
        )
        .unwrap();
    assert!(
        started_at.elapsed() < Duration::from_secs(2),
        "B waited on A's database"
    );
    assert!(worker.join().unwrap().is_err());
    locked.execute_batch("ROLLBACK").unwrap();
    let reopened_b = AuthorityRepository::open_project(&b_path, &b).unwrap();
    assert_eq!(reopened_b.change(&b, &b_change.id).unwrap(), updated_b);
    let history = reopened_b
        .change_history(&b, &b_change.id, &Default::default())
        .unwrap();
    assert_eq!(
        history
            .items
            .iter()
            .filter(|event| event.kind == "draftUpdated")
            .count(),
        1
    );
    let a = ProjectId::from("a".to_string());
    let reopened_a = AuthorityRepository::open_project(&a_path, &a).unwrap();
    assert_eq!(reopened_a.change(&a, &a_id).unwrap().title, "a Draft");
    assert_eq!(
        reopened_a
            .change_history(&a, &a_id, &Default::default())
            .unwrap()
            .items
            .len(),
        1
    );
}

impl ChangeController {
    #[expect(
        clippy::disallowed_methods,
        reason = "Test-only seed creates historical Action receipts without production admission"
    )]
    pub(crate) fn fixture_put_action(
        &self,
        action: sdable_core::action::ActionExecution,
    ) -> Result<sdable_core::action::ActionExecution, ErrorInput> {
        self.update_actions(
            &action.project_id.clone(),
            &ActionReadScope::Execution(action.id.clone()),
            |store| store.put(action).map_err(ErrorInput::source),
        )
    }
    pub(crate) fn fixture_update_actions<T>(
        &self,
        project: &ProjectId,
        scope: &ActionReadScope,
        update: impl FnOnce(&mut ActionStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.update_actions(project, scope, update)
    }
}
