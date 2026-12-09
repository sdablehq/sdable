#![cfg(test)]
use super::{
    tests::{draft, enable, repository},
    *,
};
use crate::authority_storage::AuthorityRepository;
fn blocked(repo: &mut AuthorityRepository, p: &ProjectId) -> ChangeId {
    let c = draft(repo, p, "blocked");
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id=?1",
            [c.id.as_str()],
        )
        .unwrap();
    enable(repo, p);
    let c = repo.change(p, &c.id).unwrap();
    repo.orchestration()
        .adopt_orchestration_change(p, &c.id, "subscription", 1)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(
            p,
            "subscription",
            Some("humanBlocker".into()),
            None,
            false,
        )
        .unwrap();
    c.id
}
fn stored_configuration(repo: &AuthorityRepository, project: &ProjectId) -> serde_json::Value {
    let raw: String = repo
        .db
        .query_row(
            "SELECT record_json FROM orchestration_projects WHERE project_id=?1",
            [project.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn assert_no_instance_pause(record: &serde_json::Value) {
    assert!(record.get("paused").is_none());
    assert!(record.get("pauseReason").is_none());
}

#[test]
fn persisted_configuration_never_contains_instance_pause_fields() {
    let (directory, mut repo, project) = repository();
    let change = blocked(&mut repo, &project);
    assert_no_instance_pause(&stored_configuration(&repo, &project));

    let operation = repo
        .orchestration()
        .begin_human_start(&project, &change, "human-play", 1, "explicit play")
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&project, &operation.id, OperationState::Succeeded, None)
        .unwrap();
    assert_no_instance_pause(&stored_configuration(&repo, &project));

    let revision = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .configuration
        .revision;
    repo.orchestration()
        .configure_orchestration(&project, revision, 1, 2)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&project, "subscription", None, None, false)
        .unwrap();
    assert_no_instance_pause(&stored_configuration(&repo, &project));

    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    repo.orchestration()
        .prepare_after_restart(&project)
        .unwrap();
    assert_no_instance_pause(&stored_configuration(&repo, &project));
}

#[test]
fn human_start_is_idempotent_independent_capacity_and_preserves_wait() {
    let (_dir, mut repo, p) = repository();
    let c = blocked(&mut repo, &p);
    let authorization_id = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap()
        .configuration
        .authorization
        .unwrap()
        .id;
    let op = repo
        .orchestration()
        .begin_human_start(&p, &c, "play", 10, "explicit play")
        .unwrap()
        .unwrap();
    assert_eq!(op.kind, OperationKind::HumanStart);
    assert!(op.source.delegation().is_none());
    assert_eq!(op.basis["authorizationId"], authorization_id);
    assert!(matches!(
        &op.source,
        OperationSource::Human {
            started_at_ms: 10,
            ..
        }
    ));
    assert_eq!(
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 99, "explicit play")
            .unwrap(),
        Some(op.clone())
    );
    assert_eq!(
        repo.orchestration()
            .begin_human_start(&p, &c, "other-play", 11, "explicit play")
            .unwrap()
            .unwrap()
            .id,
        op.id
    );
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 10, "changed")
            .is_err()
    );
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &c, "other-play", 100, "changed")
            .is_err()
    );
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(
        (s.work_count(), s.blocked_count(), s.human_start_count()),
        (0, 1, 1)
    );
    assert_eq!(s.projection().human_start_count, 1);
    assert_eq!(
        s.projection().tasks[0].human_start.as_ref().unwrap().id,
        "play"
    );
    assert_eq!(
        s.subscriptions[0].waiting_reason.as_deref(),
        Some("humanBlocker")
    );
    assert!(s.subscriptions[0].active_operation_id.is_none());
    repo.orchestration()
        .update_orchestration_subscription(&p, "subscription", None, None, true)
        .unwrap();
    repo.orchestration().handover_orchestration(&p, &c).unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "subscription", None, None, false)
        .unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(s.human_start_count(), 1);
    assert_eq!(s.temporary_count(), 1);
    assert_eq!(s.projection().human_start_count, 1);
    assert_eq!(s.subscriptions[0].group, Group::Blocked);
    assert_eq!(
        s.subscriptions[0].waiting_reason.as_deref(),
        Some("humanBlocker")
    );
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "play",
            OperationState::Failed,
            Some(serde_json::json!({"reason":"turnFailed"})),
        )
        .unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(s.human_start_count(), 0);
    assert_eq!(s.temporary_count(), 0);
    assert_eq!(s.projection().human_start_count, 0);
    assert_eq!(s.subscriptions[0].group, Group::Blocked);
    assert_eq!(
        s.subscriptions[0].waiting_reason.as_deref(),
        Some("humanBlocker")
    );
    assert_eq!(
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 101, "explicit play")
            .unwrap()
            .unwrap()
            .state,
        OperationState::Failed
    );
    assert_eq!(
        repo.orchestration()
            .begin_human_start(&p, &c, "other-play", 102, "explicit play")
            .unwrap()
            .unwrap()
            .state,
        OperationState::Failed
    );
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "play",
            OperationState::Failed,
            Some(serde_json::json!({"reason":"turnFailed"})),
        )
        .unwrap();
}
#[test]
fn human_start_survives_reopen_and_does_not_reserve_an_automatic_slot() {
    let (dir, mut repo, p) = repository();
    let c = blocked(&mut repo, &p);
    for id in ["work-a", "work-b"] {
        let c = draft(&mut repo, &p, id);
        repo.set_change_prepared(&p, &c.id, 0, true, &format!("mark-{id}"))
            .unwrap();
        repo.orchestration()
            .admit_next_prepared(&p, id, |_| Ok(serde_json::json!({})))
            .unwrap()
            .unwrap();
    }
    repo.orchestration()
        .begin_human_start(&p, &c, "play", 10, "explicit play")
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "play",
            OperationState::Unknown,
            Some(serde_json::json!({"reason":"responseLost"})),
        )
        .unwrap();
    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p).unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(
        (s.work_count(), s.blocked_count(), s.human_start_count()),
        (2, 1, 1)
    );
    assert_eq!(
        repo.orchestration()
            .begin_human_start(&p, &c, "resume", 20, "resume")
            .unwrap()
            .unwrap()
            .id,
        "play"
    );
    let draft = draft(&mut repo, &p, "another");
    repo.set_change_prepared(&p, &draft.id, 0, true, "mark-another")
        .unwrap();
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "extra", |_| Ok(serde_json::json!({})))
            .unwrap()
            .is_none()
    );
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "play",
            OperationState::Succeeded,
            Some(serde_json::json!({"reason":"ready"})),
        )
        .unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(
        (s.work_count(), s.blocked_count(), s.human_start_count()),
        (2, 1, 0)
    );
    assert_eq!(
        s.subscriptions
            .iter()
            .find(|s| s.change_id == c)
            .unwrap()
            .waiting_reason
            .as_deref(),
        Some("humanBlocker")
    );
}
#[test]
fn unmanaged_and_work_group_changes_do_not_get_temporary_capacity() {
    let (_dir, mut repo, p) = repository();
    let c = blocked(&mut repo, &p);
    repo.db.execute("UPDATE orchestration_subscriptions SET record_json=json_set(record_json,'$.group','work','$.waitingReason',NULL) WHERE id='subscription'",[]).unwrap();
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 10, "explicit play")
            .unwrap()
            .is_none()
    );
    for kind in [
        OperationKind::Continue,
        OperationKind::Advance,
        OperationKind::HumanStart,
    ] {
        assert!(
            repo.orchestration()
                .admit_orchestration_operation(
                    &p,
                    "subscription",
                    "retired",
                    kind,
                    serde_json::json!({})
                )
                .is_err()
        );
    }
    let other = draft(&mut repo, &p, "unmanaged");
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id=?1",
            [other.id.as_str()],
        )
        .unwrap();
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &other.id, "unmanaged-play", 11, "explicit play")
            .unwrap()
            .is_none()
    );
}
#[test]
fn persistence_failure_rolls_back_creation_and_settlement() {
    let (_dir, mut repo, p) = repository();
    let c = blocked(&mut repo, &p);
    crate::project_storage::service::configure_test_writer(&repo.db,"CREATE TEMP TRIGGER fail_human_start BEFORE INSERT ON orchestration_operations BEGIN SELECT RAISE(ABORT,'injected'); END;").unwrap();
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 1, "human")
            .is_err()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .human_start_count(),
        0
    );
    crate::project_storage::service::configure_test_writer(
        &repo.db,
        "DROP TRIGGER fail_human_start;",
    )
    .unwrap();
    repo.orchestration()
        .begin_human_start(&p, &c, "play", 1, "human")
        .unwrap()
        .unwrap();
    crate::project_storage::service::configure_test_writer(&repo.db,"CREATE TEMP TRIGGER fail_human_settlement BEFORE UPDATE ON orchestration_operations BEGIN SELECT RAISE(ABORT,'injected'); END;").unwrap();
    assert!(
        repo.orchestration()
            .settle_orchestration_operation(
                &p,
                "play",
                OperationState::Succeeded,
                Some(serde_json::json!({"reason":"humanStop"}))
            )
            .is_err()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .human_start_count(),
        1
    );
    crate::project_storage::service::configure_test_writer(
        &repo.db,
        "DROP TRIGGER fail_human_settlement;",
    )
    .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "play",
            OperationState::Succeeded,
            Some(serde_json::json!({"reason":"humanStop"})),
        )
        .unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .human_start_count(),
        0
    );
}
#[test]
fn concurrent_play_records_one_operation_per_change() {
    let (dir, mut repo, p) = repository();
    let c = blocked(&mut repo, &p);
    drop(repo);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers: Vec<_> = (0..2)
        .map(|i| {
            let (path, p, c, barrier) = (
                dir.path().join("project.sqlite"),
                p.clone(),
                c.clone(),
                barrier.clone(),
            );
            std::thread::spawn(move || {
                let mut repo = AuthorityRepository::open_project(&path, &p).unwrap();
                barrier.wait();
                repo.orchestration()
                    .begin_human_start(&p, &c, &format!("play-{i}"), i, "human")
                    .unwrap()
                    .unwrap()
                    .id
            })
        })
        .collect();
    let ids: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(ids[0], ids[1]);
    let repo = AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p).unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .human_start_count(),
        1
    );
}

#[test]
fn ended_human_work_reconciles_current_wait_without_new_managed_play() {
    for (reason, outcome) in [
        ("ready", OperationState::Succeeded),
        ("humanBlocker", OperationState::Succeeded),
        ("workerUnavailable", OperationState::Failed),
        ("humanStopped", OperationState::Succeeded),
    ] {
        let (dir, mut repo, p) = repository();
        let c = blocked(&mut repo, &p);
        repo.orchestration()
            .begin_human_start(&p, &c, "play", 10, "human")
            .unwrap();
        repo.orchestration()
            .settle_orchestration_operation(
                &p,
                "play",
                outcome,
                Some(serde_json::json!({"reason":reason})),
            )
            .unwrap();
        for reopen in [false, true] {
            if reopen {
                drop(repo);
                repo = AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p)
                    .unwrap();
                repo.orchestration().prepare_after_restart(&p).unwrap();
            }
            for (waiting, group, live) in [
                (None, Group::Work, true),
                (Some(reason.to_owned()), Group::Blocked, false),
            ] {
                repo.orchestration()
                    .update_orchestration_subscription(
                        &p,
                        "subscription",
                        waiting.clone(),
                        None,
                        live,
                    )
                    .unwrap();
                let snapshot = repo
                    .orchestration_read()
                    .orchestration_snapshot(&p)
                    .unwrap();
                assert_eq!(snapshot.subscriptions[0].waiting_reason, waiting);
                assert_eq!(snapshot.subscriptions[0].group, group);
            }
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&p)
                .unwrap();
            assert_eq!(snapshot.human_start_count(), 0);
            assert_eq!(
                repo.orchestration_read()
                    .orchestration_operation("play")
                    .unwrap()
                    .unwrap()
                    .state,
                outcome
            );
        }
        enable(&mut repo, &p);
        assert!(
            repo.orchestration()
                .update_orchestration_subscription(&p, "subscription", None, None, false)
                .unwrap()
        );
        let snapshot = repo
            .orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap();
        assert_eq!(snapshot.subscriptions[0].group, Group::Work);
        assert!(snapshot.subscriptions[0].waiting_reason.is_none());
        assert!(
            repo.orchestration()
                .admit_orchestration_operation(
                    &p,
                    "subscription",
                    "accept",
                    OperationKind::Accept,
                    serde_json::json!({})
                )
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn unrelated_broken_policy_does_not_disable_unmanaged_human_work() {
    let (_dir, mut repo, p) = repository();
    let c = draft(&mut repo, &p, "manual");
    enable(&mut repo, &p);
    repo.db
        .execute(
            "UPDATE orchestration_projects SET record_json='{}' WHERE project_id=?1",
            [p.as_str()],
        )
        .unwrap();
    assert!(
        repo.orchestration()
            .begin_human_start(&p, &c.id, "manual-play", 1, "human")
            .unwrap()
            .is_none()
    );
}

#[test]
fn terminal_human_start_retains_history_without_queue_or_capacity() {
    for (stage, reason) in [("Done", "done"), ("Cancelled", "cancelled")] {
        let (dir, mut repo, p) = repository();
        let c = blocked(&mut repo, &p);
        repo.orchestration()
            .begin_human_start(&p, &c, "terminal-play", 10, "human")
            .unwrap();
        repo.orchestration()
            .settle_orchestration_operation(
                &p,
                "terminal-play",
                OperationState::Succeeded,
                Some(serde_json::json!({"reason":reason})),
            )
            .unwrap();
        repo.db
            .execute(
                "UPDATE changes SET stage=?1 WHERE id=?2",
                (stage, c.as_str()),
            )
            .unwrap();
        assert!(
            repo.orchestration()
                .update_orchestration_subscription(
                    &p,
                    "subscription",
                    None,
                    Some(reason.into()),
                    false,
                )
                .unwrap()
        );
        for reopen in [false, true] {
            if reopen {
                drop(repo);
                repo = AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p)
                    .unwrap();
                repo.orchestration().prepare_after_restart(&p).unwrap();
            }
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&p)
                .unwrap();
            assert!(snapshot.current_subscription(&c).is_none());
            assert_eq!(
                (
                    snapshot.work_count(),
                    snapshot.blocked_count(),
                    snapshot.human_start_count()
                ),
                (0, 0, 0)
            );
            let summary = repo.orchestration_read().orchestration_summary(&p).unwrap();
            assert!(summary.tasks.is_empty());
            assert!(!summary.backpressure);
            assert_eq!(summary.human_start_count, 0);
            let history = repo
                .orchestration_read()
                .retained_terminal_subscriptions(&p)
                .unwrap();
            assert_eq!(history.len(), 1);
            assert_eq!(history[0].group, Group::Blocked);
            assert_eq!(history[0].waiting_reason.as_deref(), Some("humanBlocker"));
            assert_eq!(history[0].settled_reason.as_deref(), Some(reason));
            assert!(!history[0].current());
            let mut displayed = snapshot;
            displayed.subscriptions = history;
            displayed.subscriptions[0].waiting_reason = None;
            displayed.configuration.authorization = None;
            displayed.rebalance();
            assert_eq!(displayed.subscriptions[0].group, Group::Blocked);
            assert_eq!((displayed.work_count(), displayed.blocked_count()), (0, 0));
        }
        enable(&mut repo, &p);
        let revision = repo
            .orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .configuration
            .revision;
        repo.orchestration()
            .configure_orchestration(&p, revision, 1, 0)
            .unwrap();
        assert!(
            repo.orchestration()
                .admit_orchestration_operation(
                    &p,
                    "subscription",
                    "terminal-accept",
                    OperationKind::Accept,
                    serde_json::json!({}),
                )
                .unwrap()
                .is_none()
        );
        assert!(
            repo.orchestration()
                .begin_human_start(&p, &c, "new-play", 20, "human")
                .unwrap()
                .is_none()
        );
        assert_eq!(
            repo.orchestration()
                .begin_human_start(&p, &c, "terminal-play", 20, "human")
                .unwrap()
                .unwrap()
                .state,
            OperationState::Succeeded
        );
        assert!(
            repo.orchestration()
                .adopt_orchestration_change(&p, &c, "re-adopt", 30)
                .is_err()
        );
        assert!(repo.orchestration().handover_orchestration(&p, &c).is_err());
        let active: bool = repo
            .db
            .query_row(
                "SELECT active FROM orchestration_subscriptions WHERE id='subscription'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!active);
    }
}
