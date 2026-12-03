#![cfg(test)]
use super::*;
pub(in crate::commands) struct ReadyFixture {
    _directory: tempfile::TempDir,
    pub(in crate::commands) path: std::path::PathBuf,
    pub(in crate::commands) change: ChangeController,
    pub(in crate::commands) project: ProjectId,
    pub(in crate::commands) id: ActionExecutionId,
    pub(in crate::commands) change_id: sdable_core::authority::ChangeId,
}
impl ReadyFixture {
    #[expect(
        clippy::disallowed_methods,
        reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
    )]
    pub(in crate::commands) fn new() -> Self {
        let (directory, path, change, record) = running_project();
        let project = record.project_id.clone();
        let id = ActionExecutionId::from("implementation".to_owned());
        let execution = serde_json::from_value(serde_json::json!({
            "id":id,"projectId":project,"changeId":record.id,"attemptId":record.attempt_id,"domain":"change",
            "actor":{"kind":"human"},"kind":"implementChange","title":"Implement",
            "presentation":"inline","status":"active","startedAtMs":1,"updatedAtMs":1,
            "deadlineAtMs":100,"revision":0,"resultSourceTurnId":null,
            "steps":[{"key":"implement","status":"active"}]
        }))
        .unwrap();
        change.fixture_put_action(execution).unwrap();
        change
            .fixture_update_actions(&project, &ActionReadScope::Execution(id.clone()), |store| {
                store
                    .submit_ready_request(
                        &id,
                        "one",
                        &format!("requester:{}", project.as_str()).into(),
                        &format!("turn:requester:{}", project.as_str()).into(),
                        "test: fixture",
                        2,
                    )
                    .map(|_| ())
                    .map_err(ErrorInput::message)
            })
            .unwrap();
        Self {
            _directory: directory,
            path,
            change,
            project,
            id,
            change_id: record.id,
        }
    }
    pub(in crate::commands) fn reopened(&self) -> ReadyRequest {
        sdable_core::authority_storage::AuthorityRepository::open_project(&self.path, &self.project)
            .unwrap()
            .action_receipts(&self.project, &self.id)
            .unwrap()
            .submission(&self.id, "one")
            .unwrap()
    }
}

pub(in crate::commands) fn running_project() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    ChangeController,
    sdable_core::authority::ChangeRecord,
) {
    use sdable_core::authority::{CommandId, CreateChangeInput};
    use sdable_core::authority_storage::AuthorityRepository;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from(format!("ready-task-owner-{}", uuid::Uuid::new_v4()));
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let record = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Ready owner".into(),
                description: "Ready receipt settlement".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let record = repository
        .begin_running_with_basis(
            &project,
            &record.id,
            "run".to_owned().into(),
            record.revision,
            "attempt".to_owned().into(),
            record.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let principles = directory.path().join("principles.json");
    let change = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&principles),
        principles,
        None,
    ));
    let resources = directory.path().join("resources");
    std::fs::create_dir(&resources).unwrap();
    change
        .register(project.clone(), repository, resources)
        .unwrap();
    (directory, path, change, record)
}
