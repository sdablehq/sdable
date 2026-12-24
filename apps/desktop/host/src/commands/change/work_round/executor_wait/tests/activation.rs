#![cfg(test)]
use super::*;
use crate::control_plane::{behavior::BehaviorController, change::ChangeController};
use sdable_core::{
    authority::{AttemptId, CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    session::SessionStore,
};

fn running(repo: &mut AuthorityRepository, project: &ProjectId, name: &str) -> ChangeId {
    let draft = repo
        .create_change(
            project,
            CommandId::from(format!("create:{name}")),
            CreateChangeInput {
                title: name.to_owned(),
                description: "Activation recovery".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    repo.begin_running_with_basis(
        project,
        &draft.id,
        CommandId::from(format!("run:{name}")),
        draft.revision,
        AttemptId::from(format!("attempt:{name}")),
        draft.workspace.id.unwrap(),
        "main".into(),
        "head".into(),
        "catalog".into(),
        vec![],
    )
    .unwrap()
    .id
}

fn activate(
    root: &std::path::Path,
    project: &ProjectId,
    lifecycle: &std::sync::Arc<ProjectLifecycle>,
) -> ChangeController {
    let principles = root.join("principles.json");
    let controller = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&principles),
        principles,
        None,
    ));
    let resources = root.join("resources");
    std::fs::create_dir_all(&resources).unwrap();
    let repository =
        AuthorityRepository::open_project(&root.join("project.sqlite3"), project).unwrap();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(project.clone(), repository, resources, lifecycle.clone())
        .unwrap();
    controller
}

#[test]
fn empty_project_reopens_only_with_the_current_recovery_owner() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("empty-restart".to_owned());
    drop(
        AuthorityRepository::create_project(&root.path().join("project.sqlite3"), &project)
            .unwrap(),
    );
    let host = FakeHost::default();
    let mut stale = ProjectLifecycle::preparing();
    stale.set("Activating");
    for _ in 0..2 {
        let lifecycle = ProjectLifecycle::preparing();
        let controller = activate(root.path(), &project, &lifecycle);
        let authority = &controller.authority;
        assert!(authority.read_owned(&project, |_| Ok(())).is_err());
        assert!(rebuild_executor_waits(&host, authority, &project, &stale).is_err());
        rebuild_executor_waits(&host, authority, &project, &lifecycle).unwrap();
        forget_paused_waits(&host, authority, &project, &lifecycle).unwrap();
        lifecycle.set("Active");
        authority.read_owned(&project, |_| Ok(())).unwrap();
        rebuild_executor_waits(&host, authority, &project, &lifecycle).unwrap();
        controller.remove(&project).unwrap();
        stale = lifecycle;
    }
}

#[test]
fn restart_rebuilds_only_persisted_waits_and_rereads_availability() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project.sqlite3");
    let project = ProjectId::from("restart-waits".to_owned());
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    let waiting = running(&mut repo, &project, "worker");
    let paused = running(&mut repo, &project, "paused");
    let reviewing = running(&mut repo, &project, "review");
    for id in [&waiting, &reviewing] {
        repo.save_workflow_control(
            &project,
            &WorkflowControl::waiting(id.clone(), "executorWaiting", 1),
        )
        .unwrap();
    }
    repo.save_workflow_control(
        &project,
        &WorkflowControl::paused(paused.clone(), "humanPaused", 1),
    )
    .unwrap();
    let attempt = AttemptId::from("attempt:review".to_owned());
    let mut sessions = SessionStore::default();
    let mut open = |adapter: &str| {
        sessions
            .open_change_session(
                &project,
                reviewing.clone(),
                vec![],
                Stage::Running,
                Some(attempt.clone()),
                adapter.into(),
                format!("open:{adapter}"),
            )
            .unwrap()
            .id
    };
    let worker = open("claude");
    let reviewer = open("codex");
    sessions
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let round = repo
        .ensure_work_round(&project, &reviewing, &attempt, &worker, 1)
        .unwrap();
    repo.set_round_review_session(&project, &reviewing, &round.round_id, &reviewer, 2)
        .unwrap();
    drop(repo);
    let lifecycle = ProjectLifecycle::preparing();
    let controller = activate(root.path(), &project, &lifecycle);
    let authority = &controller.authority;
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    rebuild_executor_waits(&host, authority, &project, &lifecycle).unwrap();
    assert!(host.registered(&project, &waiting));
    assert!(!host.registered(&project, &paused));
    assert!(host.waits.lock().unwrap()["codex"].contains(&(project.clone(), reviewing.clone())));
    let available = FakeHost {
        execution: Mutex::new(Some("claude".to_owned())),
        ..FakeHost::default()
    };
    rebuild_executor_waits(&available, authority, &project, &lifecycle).unwrap();
    assert!(available.waits.lock().unwrap().is_empty());

    host.register_wait(&project, &paused, "claude");
    let stale = ProjectLifecycle::preparing();
    stale.set("Activating");
    assert!(forget_paused_waits(&host, authority, &project, &stale).is_err());
    assert!(host.registered(&project, &paused));
    forget_paused_waits(&host, authority, &project, &lifecycle).unwrap();
    assert!(!host.registered(&project, &paused));
    assert!(host.registered(&project, &waiting));
    assert!(host.registered(&project, &reviewing));
    crate::commands::work_round::pause_project_on_activation(authority, &project, &lifecycle)
        .unwrap();
    forget_paused_waits(&host, authority, &project, &lifecycle).unwrap();
    assert!(
        host.waits
            .lock()
            .unwrap()
            .values()
            .all(|waits| waits.is_empty())
    );
    assert!(authority.read_owned(&project, |_| Ok(())).is_err());
}
