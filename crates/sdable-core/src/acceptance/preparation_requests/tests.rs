#![cfg(test)]
use super::*;
#[test]
fn original_request_is_fenced_and_results_survive_reopen_and_failed_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("preparation-journal".to_owned());
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    repo.db = crate::project_storage::ProjectDatabase::open_read(&path, &project).unwrap();
    let request = PreparationRequest {
        command_id: "before-call".into(),
        project_id: project.clone(),
        change_id: ChangeId::from("change".to_owned()),
        revision: 7,
        acceptance_basis: "exact".into(),
    };
    assert!(matches!(
        repo.accept_preparation_requests()
            .reconcile(&request)
            .unwrap(),
        PreparationReceipt::NotAdmitted
    ));
    assert!(repo.accept_preparation_requests().begin(&request).is_err());
    let request = PreparationRequest {
        command_id: "executed".into(),
        ..request
    };
    repo.accept_preparation_requests().begin(&request).unwrap();
    assert!(matches!(
        repo.accept_preparation_requests()
            .reconcile(&request)
            .unwrap(),
        PreparationReceipt::Running
    ));
    let done = PreparationReceipt::Finished {
        result: Err(serde_json::json!({"ownerFailure":"actual preparation failure"})),
        resources: serde_json::json!({"prepared": null, "cleanup": null}),
    };
    crate::project_storage::service::configure_test_writer(&repo.db, "CREATE TEMP TRIGGER fail_preparation_result BEFORE UPDATE ON accept_preparation_requests BEGIN SELECT RAISE(ABORT,'injected owner write failure'); END").unwrap();
    assert!(
        repo.accept_preparation_requests()
            .finish(&request, &done)
            .is_err()
    );
    assert!(matches!(
        repo.accept_preparation_requests()
            .reconcile(&request)
            .unwrap(),
        PreparationReceipt::Running
    ));
    crate::project_storage::service::configure_test_writer(
        &repo.db,
        "DROP TRIGGER fail_preparation_result",
    )
    .unwrap();
    repo.accept_preparation_requests()
        .finish(&request, &done)
        .unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    repo.db = crate::project_storage::ProjectDatabase::open_read(&path, &project).unwrap();
    assert!(matches!(
        repo.accept_preparation_requests()
            .reconcile(&request)
            .unwrap(),
        PreparationReceipt::Finished { result: Err(_), .. }
    ));
    assert!(repo.accept_preparation_requests().begin(&request).is_err());
    let changed = PreparationRequest {
        revision: 8,
        ..request.clone()
    };
    assert!(
        repo.accept_preparation_requests()
            .reconcile(&changed)
            .is_err()
    );
    repo.accept_preparation_requests()
        .finish(&request, &done)
        .unwrap();
}

#[test]
fn readonly_journal_queues_and_preserves_close_and_reopen_fences() {
    use crate::project_storage::{BeginWritePolicy, ProjectDatabase};
    use std::{sync::mpsc, time::Duration};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("project:preparation-write-admission".to_owned());
    ProjectDatabase::create(&path, &project).unwrap();
    let mut writer = ProjectDatabase::open(&path, &project).unwrap();
    let active =
        crate::project_storage::begin_write(&mut writer, BeginWritePolicy::ORDINARY).unwrap();
    let request = PreparationRequest {
        command_id: "queued-preparation".into(),
        project_id: project.clone(),
        change_id: ChangeId::from("change".to_owned()),
        revision: 1,
        acceptance_basis: "original".into(),
    };
    let done = PreparationReceipt::Finished {
        result: Err(serde_json::json!({"failure":"original"})),
        resources: serde_json::json!({}),
    };
    let (started, entered) = mpsc::channel();
    let (sent, received) = mpsc::channel();
    let worker_path = path.clone();
    let worker_project = project.clone();
    let worker_request = request.clone();
    let thread = std::thread::spawn(move || {
        let mut repo = AuthorityRepository::open_project(&worker_path, &worker_project).unwrap();
        repo.db = ProjectDatabase::open_read(&worker_path, &worker_project).unwrap();
        started.send(()).unwrap();
        let result = (|| {
            repo.accept_preparation_requests().begin(&worker_request)?;
            repo.accept_preparation_requests()
                .finish(&worker_request, &done)?;
            repo.accept_preparation_requests()
                .finish(&worker_request, &done)?;
            repo.accept_preparation_requests()
                .reconcile(&worker_request)
        })();
        sent.send(result).unwrap();
    });
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(received.recv_timeout(Duration::from_millis(50)).is_err());
    let read = ProjectDatabase::open_read(&path, &project).unwrap();
    assert_eq!(
        read.query_row(
            "SELECT count(*) FROM accept_preparation_requests",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    active.commit().unwrap();
    assert!(matches!(
        received
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap(),
        PreparationReceipt::Finished { result: Err(_), .. }
    ));
    thread.join().unwrap();
    assert_eq!(
        read.query_row(
            "SELECT count(*) FROM accept_preparation_requests",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    crate::project_storage::close_project_storage(&path).unwrap();
    let late = PreparationRequest {
        command_id: "late-preparation".into(),
        ..request
    };
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    repo.db = crate::project_storage::ProjectDatabase::open_read(&path, &project).unwrap();
    assert!(repo.accept_preparation_requests().reconcile(&late).is_err());
    assert_eq!(
        read.query_row(
            "SELECT count(*) FROM accept_preparation_requests",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    crate::project_storage::activate_project_storage(&path).unwrap();
    assert!(matches!(
        repo.accept_preparation_requests().reconcile(&late).unwrap(),
        PreparationReceipt::NotAdmitted
    ));
    assert!(repo.accept_preparation_requests().begin(&late).is_err());
}
