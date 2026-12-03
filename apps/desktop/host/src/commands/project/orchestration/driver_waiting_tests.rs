#![cfg(test)]
use super::*;
use sdable_core::authority::{ChangeId, Stage};
use sdable_core::work_round::WorkflowControl;

fn task(waiting: Option<&str>, continuations: usize) -> OrchestrationSubscription {
    OrchestrationSubscription {
        id: "task".into(),
        project_id: ProjectId::from("waiting-project".to_owned()),
        change_id: ChangeId::from("waiting-change".to_owned()),
        source: OrchestrationSource::prepared_marker("marker".into()),
        group: Group::Work,
        waiting_reason: waiting.map(str::to_owned),
        acceptance_wait: None,
        active_operation_id: None,
        last_operation_id: None,
        continue_intents: (0..continuations)
            .map(|index| ContinueIntent {
                id: format!("intent-{index}"),
                source_session_id: "original".into(),
                requested_at_ms: index as u64,
            })
            .collect(),
        handed_over: false,
        settled_reason: None,
        auto_advance: AutoAdvance::default(),
    }
}

#[test]
fn idle_running_does_not_invent_an_explicit_continuation_gate() {
    assert_eq!(
        observed_waiting_reason(&task(None, 0), Stage::Running, None, false, false, 0, None)
            .as_deref(),
        None,
        "the Coordinator owns automatic WorkRound advancement"
    );
    assert_eq!(
        observed_waiting_reason(
            &task(Some("explicitContinuationRequired"), 0),
            Stage::Running,
            None,
            false,
            false,
            0,
            None,
        )
        .as_deref(),
        None,
        "an idle observation is not an authoritative pause"
    );
    assert_eq!(
        observed_waiting_reason(&task(None, 1), Stage::Running, None, false, false, 0, None),
        None,
        "an explicit continuation owns the next step"
    );
}

#[test]
fn ready_clears_the_continuation_wait_even_after_restart() {
    assert_eq!(
        observed_waiting_reason(
            &task(Some("explicitContinuationRequired"), 0),
            Stage::Ready,
            None,
            false,
            false,
            0,
            None,
        ),
        None
    );
    assert_eq!(
        observed_waiting_reason(
            &task(Some("explicitContinuationRequired"), 0),
            Stage::Running,
            None,
            true,
            false,
            0,
            None,
        )
        .as_deref(),
        None
    );
}

#[test]
fn human_waits_and_failed_operations_follow_current_domain_facts() {
    let mut task = task(Some("operationFailed"), 0);
    let mut failed = OrchestrationOperation {
        id: "failed-start".into(),
        subscription_id: task.id.clone(),
        kind: OperationKind::Start,
        state: OperationState::Failed,
        source: OperationSource::Delegation {
            authorization: Delegation {
                id: "grant".into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        },
        basis: serde_json::json!({"revision": 1, "commit": "head"}),
        result: Some(serde_json::json!({"error": "startup failed"})),
    };
    assert_eq!(
        observed_waiting_reason(&task, Stage::Draft, None, false, false, 1, Some(&failed))
            .as_deref(),
        Some("operationFailed")
    );
    for stage in [Stage::Running, Stage::Ready, Stage::Done] {
        assert_eq!(
            observed_waiting_reason(&task, stage, None, false, false, 2, Some(&failed)),
            None
        );
    }
    assert_eq!(
        observed_waiting_reason(&task, Stage::Ready, None, false, true, 2, Some(&failed))
            .as_deref(),
        Some("humanDecision")
    );
    failed.kind = OperationKind::Accept;
    task.waiting_reason = None;
    assert_eq!(
        observed_waiting_reason(&task, Stage::Ready, None, false, false, 2, Some(&failed))
            .as_deref(),
        Some("operationFailed")
    );
    task.active_operation_id = Some("original-unsettled".into());
    assert_eq!(
        observed_waiting_reason(&task, Stage::Ready, None, false, false, 2, Some(&failed)),
        None
    );
}

#[test]
fn persisted_round_pauses_keep_their_gate_and_real_failures_keep_their_reason() {
    let task = task(None, 0);
    for reason in [
        "humanPaused",
        "humanStopped",
        "humanBlocker",
        "noProgress",
        "hostRestart",
        "managedControl",
    ] {
        let control = WorkflowControl::paused(task.change_id.clone(), reason, 2);
        assert_eq!(
            observed_waiting_reason(&task, Stage::Running, Some(&control), false, false, 0, None)
                .as_deref(),
            Some(reason),
            "persisted pause {reason} retains its real reason",
        );
        assert_eq!(
            observed_waiting_reason(&task, Stage::Running, Some(&control), false, true, 0, None)
                .as_deref(),
            Some("humanDecision"),
        );
        let mut failed = task.clone();
        failed.waiting_reason = Some("operationFailed".into());
        assert_eq!(
            observed_waiting_reason(
                &failed,
                Stage::Running,
                Some(&control),
                false,
                false,
                0,
                None
            )
            .as_deref(),
            Some(reason),
        );
    }
}

#[test]
fn historical_intents_do_not_hide_pause_or_retain_a_wait_after_ready() {
    for continuations in [0, 1] {
        let task = task(Some("humanPaused"), continuations);
        let paused = WorkflowControl::paused(task.change_id.clone(), "humanPaused", 2);
        assert_eq!(
            observed_waiting_reason(&task, Stage::Running, Some(&paused), false, false, 0, None)
                .as_deref(),
            Some("humanPaused"),
        );
        let playing = WorkflowControl::playing(task.change_id.clone(), 3);
        assert_eq!(
            observed_waiting_reason(&task, Stage::Running, Some(&playing), false, false, 0, None),
            None
        );
        assert_eq!(
            observed_waiting_reason(&task, Stage::Ready, Some(&paused), false, false, 0, None),
            None
        );
    }
}

#[test]
fn grouping_follows_persisted_round_control_across_gaps_and_reopen() {
    use sdable_core::{
        authority::{AttemptId, CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
        session::SessionId,
        work_round::WorkRoundOutcome,
    };

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("round-transition".to_owned());
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Round transition".into(),
                description: "Keep one work slot".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let change = repository
        .update_change(&project, &draft.id, &[], &[], |store| {
            store
                .begin_running_with_basis(
                    &project,
                    &draft.id,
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
        })
        .unwrap();
    repository
        .orchestration()
        .play_orchestration(
            &project,
            0,
            Delegation {
                id: "test-human-play".into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        )
        .unwrap();
    let subscription = repository
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt", 1)
        .unwrap();
    repository
        .save_workflow_control(&project, &WorkflowControl::playing(change.id.clone(), 1))
        .unwrap();

    fn observe(
        repository: &mut AuthorityRepository,
        project: &ProjectId,
        change: &ChangeId,
        task_id: &str,
    ) -> OrchestrationSnapshot {
        let snapshot = repository
            .orchestration_read()
            .orchestration_snapshot(project)
            .unwrap();
        let task = snapshot
            .subscriptions
            .iter()
            .find(|task| task.id == task_id)
            .unwrap();
        let (control, workflow_control) = repository
            .with_read_snapshot(|repository| {
                Ok((
                    repository.observe_change_lifecycle(project, change)?,
                    repository.read_workflow_control(project, change)?,
                ))
            })
            .unwrap();
        let waiting = observed_waiting_reason(
            task,
            control.stage,
            workflow_control.as_ref(),
            false,
            false,
            0,
            None,
        );
        repository
            .orchestration()
            .update_orchestration_subscription(project, task_id, waiting, None, false)
            .unwrap();
        repository
            .orchestration_read()
            .orchestration_snapshot(project)
            .unwrap()
    }

    assert_eq!(
        observe(&mut repository, &project, &change.id, &subscription.id).work_count(),
        1,
        "the initial Coordinator dispatch also keeps its work slot",
    );
    repository
        .save_workflow_control(
            &project,
            &WorkflowControl::paused(change.id.clone(), "humanPaused", 1),
        )
        .unwrap();
    assert_eq!(
        observe(&mut repository, &project, &change.id, &subscription.id).blocked_count(),
        1,
        "an explicit pause before the first round is still authoritative",
    );
    repository
        .save_workflow_control(&project, &WorkflowControl::playing(change.id.clone(), 2))
        .unwrap();
    let attempt = change.attempt_id.as_ref().unwrap();
    let worker = SessionId::from("worker".to_owned());
    let round = repository
        .ensure_work_round(&project, &change.id, attempt, &worker, 2)
        .unwrap();
    for phase in 0..3 {
        match phase {
            1 => {
                repository
                    .set_round_review_session(
                        &project,
                        &change.id,
                        &round.round_id,
                        &SessionId::from("reviewer".to_owned()),
                        3,
                    )
                    .unwrap();
            }
            2 => {
                repository
                    .close_work_round(
                        &project,
                        &change.id,
                        &round.round_id,
                        WorkRoundOutcome::Rejected,
                        4,
                    )
                    .unwrap();
            }
            _ => {}
        }
        let snapshot = observe(&mut repository, &project, &change.id, &subscription.id);
        assert_eq!(snapshot.work_count(), 1, "phase {phase}");
        assert_eq!(snapshot.blocked_count(), 0);
        assert_eq!(snapshot.subscriptions.len(), 1);
        assert_eq!(snapshot.subscriptions[0].waiting_reason, None);
        assert!(!snapshot.configuration.paused);
        assert!(!snapshot.subscriptions[0].handed_over);
    }
    repository
        .save_workflow_control(
            &project,
            &WorkflowControl::paused(change.id.clone(), "humanPaused", 5),
        )
        .unwrap();
    let paused = observe(&mut repository, &project, &change.id, &subscription.id);
    assert_eq!(paused.blocked_count(), 1);
    assert_eq!(paused.work_count(), 0);
    drop(repository);
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    assert!(
        !repository
            .read_workflow_control(&project, &change.id)
            .unwrap()
            .unwrap()
            .playing
    );
    assert_eq!(
        observe(&mut repository, &project, &change.id, &subscription.id).blocked_count(),
        1
    );
    repository
        .save_workflow_control(&project, &WorkflowControl::playing(change.id.clone(), 6))
        .unwrap();
    let resumed = observe(&mut repository, &project, &change.id, &subscription.id);
    assert_eq!(resumed.work_count(), 1);
    assert_eq!(resumed.blocked_count(), 0);
    assert_eq!(resumed.subscriptions[0].id, subscription.id);
}

#[test]
fn unchanged_blocked_ready_does_not_starve_later_work_or_repeat_observation() {
    let first = task(Some("operationFailed"), 0);
    let mut second = task(None, 0);
    second.id = "second".into();
    second.change_id = "second-change".to_owned().into();
    let snapshot = OrchestrationSnapshot {
        configuration: ProjectOrchestration::new(first.project_id.clone()),
        subscriptions: vec![first.clone(), second.clone()],
        operations: vec![],
        backpressure: false,
    };
    let mut ready = BTreeMap::from([
        (first.change_id.clone(), (Some(1), 1)),
        (second.change_id.clone(), (Some(2), 1)),
    ]);
    let mut observed = BTreeMap::new();
    for expected in [&first.id, &second.id] {
        assert_eq!(
            &observation::next_ready_observation(&snapshot, &ready, &mut observed, "writer-free")
                .unwrap()
                .unwrap()
                .id,
            expected
        );
    }
    assert!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "writer-free")
            .unwrap()
            .is_none()
    );
    ready.insert(first.change_id.clone(), (Some(1), 2));
    assert_eq!(
        observation::next_ready_observation(&snapshot, &ready, &mut observed, "writer-free")
            .unwrap()
            .unwrap()
            .id,
        first.id
    );
}
