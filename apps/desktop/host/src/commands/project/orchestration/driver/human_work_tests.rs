#![cfg(test)]
use super::*;
use crate::commands::candidate_gate::read_tests::Fixture;
use sdable_core::authority::{AttemptId, ChangeLifecycleObservation, CommandId};
use std::sync::{Arc, mpsc};
use std::time::Duration;

fn blocked() -> (Fixture, ChangeLifecycleObservation) {
    let fixture = Fixture::new();
    let change = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            let draft = repo.change(&fixture.project, &fixture.change)?;
            let change =
                repo.update_change(&fixture.project, &fixture.change, &[], &[], |store| {
                    store
                        .begin_running_with_basis(
                            &fixture.project,
                            &fixture.change,
                            CommandId::from("run".to_owned()),
                            draft.revision,
                            AttemptId::from("attempt".to_owned()),
                            draft.workspace.id.clone().unwrap(),
                            "main".into(),
                            "basis".into(),
                            "catalog".into(),
                            vec![],
                        )
                        .map_err(ErrorInput::from)
                })?;
            repo.orchestration().play_orchestration(
                &fixture.project,
                0,
                Delegation {
                    id: "authorization".into(),
                    policy: POLICY.into(),
                    granted_at_ms: 1,
                },
            )?;
            repo.orchestration().adopt_orchestration_change(
                &fixture.project,
                &change.id,
                "adopt",
                1,
            )?;
            repo.orchestration().update_orchestration_subscription(
                &fixture.project,
                "adopt",
                Some("humanPaused".into()),
                None,
                false,
            )?;
            repo.save_workflow_control(
                &fixture.project,
                &WorkflowControl::paused(change.id.clone(), "humanPaused", 1),
            )?;
            repo.observe_change_lifecycle(&fixture.project, &change.id)
        })
        .unwrap();
    (fixture, change)
}

#[test]
fn live_play_hands_off_after_receipt_and_stale_observation_cannot_end_the_loop() {
    let (fixture, change) = blocked();
    let slots = Arc::new(Mutex::new(BTreeMap::new()));
    let authority = fixture.controller.clone();
    let project = fixture.project.clone();
    let change_id = change.id.clone();
    let worker_slots = slots.clone();
    let (entered, observed) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _owner = super::super::super::human_play::claim(&worker_slots, &project, &change_id)
            .unwrap()
            .expect("first play owns effects");
        let operation = authority
            .authority
            .write_owned(&project, |repo| {
                Ok(repo
                    .orchestration()
                    .begin_human_start(&project, &change_id, "play", 10, "humanWorkRoundPlay")?
                    .unwrap())
            })
            .unwrap();
        entered.send(operation.clone()).unwrap();
        resume.recv_timeout(Duration::from_secs(10)).unwrap();
        authority
            .authority
            .write_owned(&project, |repo| {
                repo.orchestration().settle_orchestration_operation(
                    &project,
                    &operation.id,
                    OperationState::Unknown,
                    Some(serde_json::json!({"pendingCommand":"play",
                    "controlBefore":WorkflowControl::paused(change_id.clone(), "humanPaused", 1)})),
                )?;
                repo.save_workflow_control(
                    &project,
                    &WorkflowControl::playing(change_id.clone(), 11),
                )?;
                repo.orchestration().settle_orchestration_operation(
                    &project,
                    &operation.id,
                    OperationState::Accepted,
                    Some(serde_json::json!({"completedCommands":["play"]})),
                )?;
                Ok(())
            })
            .unwrap();
    });
    let recorded = observed.recv_timeout(Duration::from_secs(10)).unwrap();
    let old_pause = WorkflowControl::paused(change.id.clone(), "humanPaused", 1);
    let early = reconcile(
        &fixture.controller.authority,
        &slots,
        &fixture.project,
        &recorded,
        &change,
        Some(&old_pause),
        false,
    )
    .unwrap();
    let duplicate = super::super::super::human_play::claim(&slots, &fixture.project, &change.id);
    release.send(()).unwrap();
    worker.join().unwrap();
    assert!(
        !early,
        "Recorded admission under the old pause must remain active"
    );
    assert!(
        duplicate.unwrap().is_none(),
        "a concurrent command must not start a second effect"
    );
    assert!(
        !reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &recorded,
            &change,
            Some(&old_pause),
            false
        )
        .unwrap()
    );
    let operation = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            let operation = repo
                .orchestration()
                .begin_human_start(
                    &fixture.project,
                    &change.id,
                    "play",
                    20,
                    "humanWorkRoundPlay",
                )?
                .unwrap();
            assert_eq!(operation.state, OperationState::Accepted);
            repo.save_workflow_control(
                &fixture.project,
                &WorkflowControl::paused(change.id.clone(), "humanPaused", 12),
            )?;
            Ok(operation)
        })
        .unwrap();
    assert!(
        !reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &operation,
            &change,
            Some(&old_pause),
            false
        )
        .unwrap(),
        "stale control cannot settle"
    );
    let ended = WorkflowControl::paused(change.id.clone(), "humanPaused", 12);
    assert!(
        reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &operation,
            &change,
            Some(&ended),
            false
        )
        .unwrap()
    );
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            let retry = repo
                .orchestration()
                .begin_human_start(
                    &fixture.project,
                    &change.id,
                    "play",
                    30,
                    "humanWorkRoundPlay",
                )?
                .unwrap();
            assert_eq!(retry.id, recorded.id);
            assert_eq!(retry.state, OperationState::Succeeded);
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?;
            assert_eq!(snapshot.human_start_count(), 0);
            assert_eq!(
                snapshot.subscriptions[0].waiting_reason.as_deref(),
                Some("humanPaused")
            );
            assert_eq!(snapshot.subscriptions[0].group, Group::Blocked);
            Ok(())
        })
        .unwrap();
}

#[test]
fn interrupted_admission_keeps_original_capacity_until_explicit_play_or_real_end() {
    let (fixture, change) = blocked();
    let slots = Mutex::new(BTreeMap::new());
    let recorded = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            Ok(repo
                .orchestration()
                .begin_human_start(
                    &fixture.project,
                    &change.id,
                    "play",
                    10,
                    "humanWorkRoundPlay",
                )?
                .unwrap())
        })
        .unwrap();
    let pause = WorkflowControl::paused(change.id.clone(), "humanPaused", 1);
    assert!(
        !reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &recorded,
            &change,
            Some(&pause),
            false
        )
        .unwrap()
    );
    let pending = fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            repo.orchestration().settle_orchestration_operation(
                &fixture.project,
                &recorded.id,
                OperationState::Unknown,
                Some(serde_json::json!({"pendingCommand":"play", "controlBefore":pause})),
            )?;
            Ok(repo
                .orchestration_read()
                .orchestration_operation(&recorded.id)?
                .unwrap())
        })
        .unwrap();
    assert!(
        !reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &pending,
            &change,
            Some(&pause),
            false
        )
        .unwrap()
    );
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            repo.save_workflow_control(
                &fixture.project,
                &WorkflowControl::paused(change.id.clone(), "workerUnavailable", 11),
            )
        })
        .unwrap();
    let failure = WorkflowControl::paused(change.id.clone(), "workerUnavailable", 11);
    assert!(
        reconcile(
            &fixture.controller.authority,
            &slots,
            &fixture.project,
            &pending,
            &change,
            Some(&failure),
            false
        )
        .unwrap()
    );
    let mut preflight =
        crate::commands::acceptance_preflight::tests::QualificationFixture::new().read();
    preflight.project_id = fixture.project.clone();
    preflight.change_id = change.id.clone();
    preflight.revision = change.revision;
    fixture
        .controller
        .authority
        .write_owned(&fixture.project, |repo| {
            assert!(repo.orchestration().record_orchestration_preflight(
                &fixture.project,
                "adopt",
                preflight.clone(),
            )?);
            let mut wrong_change = preflight.clone();
            wrong_change.change_id = "another-change".to_owned().into();
            assert!(
                repo.orchestration()
                    .record_orchestration_preflight(&fixture.project, "adopt", wrong_change,)
                    .is_err()
            );
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&fixture.project)?;
            assert_eq!(snapshot.human_start_count(), 0);
            assert_eq!(snapshot.subscriptions[0].group, Group::Work);
            assert!(snapshot.subscriptions[0].waiting_reason.is_none());
            assert!(repo.orchestration().update_orchestration_subscription(
                &fixture.project,
                "adopt",
                Some("workerUnavailable".into()),
                None,
                false,
            )?);
            let ready = BTreeMap::from([(change.id.clone(), (Some(12), change.revision))]);
            assert!(
                super::super::observation::next_ready_observation(
                    &snapshot,
                    &ready,
                    &mut BTreeMap::new(),
                    "free",
                )?
                .is_some()
            );
            Ok(())
        })
        .unwrap();
    let reopened = sdable_core::authority_storage::AuthorityRepository::open_project(
        &fixture.directory.path().join("project.sqlite3"),
        &fixture.project,
    )
    .unwrap();
    let snapshot = reopened
        .orchestration_read()
        .orchestration_snapshot(&fixture.project)
        .unwrap();
    assert_eq!(snapshot.human_start_count(), 0);
    assert_eq!(snapshot.subscriptions[0].group, Group::Blocked);
    assert_eq!(
        snapshot.subscriptions[0].waiting_reason.as_deref(),
        Some("workerUnavailable")
    );
    assert!(!snapshot.has_active_human_start("adopt"));
}

#[test]
fn managed_and_detail_read_committed_round_status_without_session_sql() {
    use crate::commands::work_round::CoordinatorRead;
    use sdable_core::session::{InteractionKind, InteractionResult, SessionAnchorKind};
    use std::sync::atomic::{AtomicU64, Ordering};

    let (fixture, change) = blocked();
    let project = &fixture.project;
    let id = &change.id;
    fixture
        .controller
        .authority
        .write_owned(project, |repo| {
            let record = repo.change(project, id)?;
            repo.bind_work_round(
                project,
                id,
                &record.attempt_id.unwrap(),
                &fixture.session,
                2,
            )
        })
        .unwrap();

    let edges = Arc::new(AtomicU64::new(0));
    let observed = edges.clone();
    let expected_id = id.clone();
    fixture.sessions.observe_human_gates(move |_, changed| {
        assert_eq!(changed, &expected_id);
        observed.fetch_add(1, Ordering::Relaxed);
    });
    let mut owner = fixture.sessions.lock(project).unwrap();
    let mut next = owner.clone();
    let turn = crate::commands::definition_recovery::test_support::human_turn(
        &mut next,
        &fixture.session,
        "worker-active",
        SessionAnchorKind::UserMessage,
    );
    next.submit_interaction(
        "ordinary",
        &fixture.session,
        Some(&turn.id),
        InteractionKind::Questions,
        serde_json::json!({}),
        false,
    )
    .unwrap();
    owner.persist(next).unwrap();
    assert_eq!(edges.load(Ordering::Relaxed), 0);

    let observe = || {
        fixture
            .controller
            .authority
            .read_owned(project, |repo| {
                let (work, managed_sql) = repo.observe_selects_for_test(|| {
                    CoordinatorRead::from_test_sessions(&fixture.sessions).current_work(
                        repo,
                        project,
                        id,
                        change.stage,
                    )
                });
                let (detail, detail_sql) = repo.observe_selects_for_test(|| {
                    let (authority, _) = repo.change_detail_snapshot(project, id)?;
                    let record = authority.changes().find(|record| &record.id == id).unwrap();
                    CoordinatorRead::from_test_sessions(&fixture.sessions)
                        .change_presentation(repo, record)
                });
                detail?;
                for (label, queries) in [
                    ("managed WorkRound", managed_sql),
                    ("Change detail", detail_sql),
                ] {
                    let reads = queries
                        .iter()
                        .filter(|sql| {
                            [
                                "FROM sessions ",
                                "FROM turns ",
                                "FROM session_interactions",
                                "FROM session_queues",
                            ]
                            .iter()
                            .any(|table| sql.contains(table))
                        })
                        .count();
                    eprintln!("{label}: {} SELECT, {reads} Session SELECT", queries.len());
                    assert!(!queries.is_empty());
                    assert_eq!(reads, 0, "{queries:?}");
                }
                work
            })
            .unwrap()
    };
    let before = observe();
    assert!(before.live);
    assert!(!before.human_wait);
    let (detail, ..) = fixture
        .controller
        .change_detail_ordered(
            CoordinatorRead::from_test_sessions(&fixture.sessions),
            project,
            id,
            &AtomicU64::default(),
        )
        .unwrap();
    assert_eq!(
        serde_json::to_value(detail.state).unwrap()["activity"],
        serde_json::json!({"kind":"executing"})
    );
    assert!(detail.sessions.is_empty());

    let mut next = owner.clone();
    next.submit_interaction(
        "deferred",
        &fixture.session,
        Some(&turn.id),
        InteractionKind::Questions,
        serde_json::json!({}),
        true,
    )
    .unwrap();
    assert!(!fixture.sessions.has_committed_human_gate(project, id));
    owner.persist(next).unwrap();
    assert!(observe().human_wait);
    assert_eq!(edges.load(Ordering::Relaxed), 1);

    let mut next = owner.clone();
    next.process_interaction(
        "deferred",
        0,
        InteractionResult::Answered {
            response: serde_json::json!({"answer": "resolved"}),
        },
    )
    .unwrap();
    owner.persist(next).unwrap();
    assert!(!observe().human_wait);
    assert_eq!(edges.load(Ordering::Relaxed), 2);
}
