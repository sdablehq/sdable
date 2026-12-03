#![cfg(test)]
use super::*;
use crate::commands::app_exit::shutdown::ShutdownBatch;
use crate::control_plane::exit::AppExitPhase;
use crate::control_plane::task_supervisor::TaskSupervisor;
use sdable_core::error::ErrorScope;
use std::time::Duration;
use tokio::sync::oneshot;

fn progress() -> ShutdownProgress {
    let coordinator = Arc::new(ExitCoordinator::default());
    let request = coordinator.review_exit().unwrap().0.unwrap();
    let round = coordinator
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    ShutdownProgress {
        coordinator,
        request_id: request.request_id,
        round,
        publish: Arc::new(|_| {}),
    }
}

#[test]
fn observation_timeout_keeps_original_owner_receipt_until_exit_settles() {
    use crate::control_plane::{exit::ExitDecision, shutdown::CloseObservation};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let wake = Arc::new(tokio::sync::Notify::new());
    let notified = Arc::clone(&wake);
    let supervisor = TaskSupervisor::new(
        runtime.handle().clone(),
        move || notified.notify_one(),
        |_| {},
    );
    let progress = progress();
    let (release, work) = oneshot::channel();
    let observation = CloseObservation::request_stop(
        &supervisor,
        "original Project",
        async move {
            work.await.unwrap();
            CloseReport::default()
        },
        |_| {},
    )
    .unwrap();
    runtime.block_on(async {
        let receipt = observation.wait_for_receipt(std::time::Instant::now(), |label| {
            progress.observe_timeout(label);
            let request = progress.coordinator.request().unwrap().unwrap();
            assert_eq!(request.phase, AppExitPhase::AwaitingDecision);
            assert_eq!(request.request_id, progress.request_id);
            assert!(!progress.coordinator.take_exit_permission());
            release.send(()).unwrap();
            true
        });
        tokio::pin!(receipt);
        let report = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                supervisor.poll();
                tokio::select! {
                    report = &mut receipt => break report,
                    _ = wake.notified() => {}
                }
            }
        })
        .await
        .unwrap();
        assert!(report.settled());
        let decision = progress
            .coordinator
            .settle_owner_round(
                &progress.request_id,
                progress.round,
                super::super::AppExitRequest::empty(AppExitPhase::Finishing),
            )
            .unwrap();
        assert_eq!(decision, ExitDecision::Allow);
        assert!(progress.coordinator.take_exit_permission());
        assert!(!progress.coordinator.take_exit_permission());
    });
}

#[test]
fn fast_owner_is_readable_while_first_owner_is_still_running() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (wake, updates) = std::sync::mpsc::channel();
    let supervisor = Arc::new(TaskSupervisor::new(
        runtime.handle().clone(),
        move || { let _ = wake.send(()); },
        |_| {},
    ));
    let progress = progress();
    let (release, wait) = oneshot::channel();
    let (slow_tx, slow_rx) = oneshot::channel();
    let (fast_tx, fast_rx) = oneshot::channel();
    let mut batch =
        ShutdownBatch::new(Arc::clone(&supervisor)).with_progress(Some(progress.clone()));
    batch.start_report("slow", "慢 owner", async {
        slow_tx.send(()).unwrap();
        wait.await.unwrap();
        CloseReport::default()
    });
    batch.start_report("fast", "快 owner", async {
        fast_tx.send(()).unwrap();
        CloseReport::default()
    });
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(1), slow_rx)
            .await
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(1), fast_rx)
            .await
            .unwrap()
            .unwrap();
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        supervisor.poll();
        let request = progress.coordinator.request().unwrap().unwrap();
        if request
            .steps
            .iter()
            .any(|step| step.key == "fast" && step.status == ActionStepStatus::Completed)
        {
            let slow = request
                .steps
                .iter()
                .find(|step| step.key == "slow")
                .unwrap();
            assert_eq!(slow.status, ActionStepStatus::Active);
            assert!(slow.finished_at_ms.is_none());
            assert!(
                request
                    .steps
                    .iter()
                    .all(|step| step.depends_on == Some(Vec::new()))
            );
            assert_eq!(request.phase, AppExitPhase::StoppingWork);
            break;
        }
        updates
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("fast owner result was hidden");
    }
    release.send(()).unwrap();
    runtime.block_on(async {
        loop {
            supervisor.poll();
            if progress
                .coordinator
                .request()
                .unwrap()
                .unwrap()
                .steps
                .iter()
                .all(|step| step.status == ActionStepStatus::Completed)
            {
                break;
            }
            updates
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                .expect("owner results must finish");
        }
        assert_eq!(batch.collect().await.len(), 2);
        supervisor
            .finish_work(Duration::from_secs(1))
            .await
            .unwrap();
    });
}

#[test]
fn failure_pending_and_running_owners_keep_independent_facts() {
    let progress = progress();
    let running = progress.owner("running".into(), "仍在执行".into());
    running.started();
    let pending = progress.owner("pending".into(), "连接".into());
    pending.started();
    pending.returned(&Ok(CloseReport::waiting(
        "Agent connection connection:a is still closing",
    )));
    let failed = progress.owner("failed".into(), "失败".into());
    failed.started();
    let source = ErrorScope::named("stop_project_execution").message("save refused");
    let error_id = source.error_id().unwrap().to_owned();
    let mut mixed = crate::control_plane::shutdown::CloseReport::failed(source.into());
    mixed.pending.push("original reader remains".into());
    failed.returned(&Ok(mixed));
    let snapshot = progress.coordinator.request().unwrap().unwrap();
    assert_eq!(snapshot.steps[0].status, ActionStepStatus::Active);
    assert_eq!(snapshot.steps[1].status, ActionStepStatus::Pending);
    assert!(
        snapshot.steps[1]
            .detail
            .as_ref()
            .unwrap()
            .contains("connection:a")
    );
    assert!(snapshot.steps[1].finished_at_ms.is_none());
    assert_eq!(snapshot.steps[2].status, ActionStepStatus::Failed);
    assert!(
        snapshot.steps[2]
            .detail
            .as_ref()
            .unwrap()
            .contains("original reader remains")
    );
    assert_eq!(
        snapshot.steps[2].diagnostic.as_ref().unwrap()["data"]["errorId"],
        error_id
    );
    assert!(snapshot.steps[2].finished_at_ms.is_some());
    assert_eq!(snapshot.phase, AppExitPhase::StoppingWork);
    assert!(!progress.coordinator.take_exit_permission());
}

#[test]
fn pending_readback_preserves_results_and_new_round_rejects_late_observers() {
    let progress = progress();
    let old = progress.owner("owner".into(), "旧轮".into());
    old.started();
    old.returned(&Ok(CloseReport::waiting("Agent discovery is still closing")));
    let before = progress.coordinator.request().unwrap().unwrap();
    progress
        .coordinator
        .await_decision(
            &progress.request_id,
            super::super::AppExitRequest::empty(AppExitPhase::AwaitingDecision),
            vec!["still closing".into()],
        )
        .unwrap();
    let pending = progress.coordinator.request().unwrap().unwrap();
    assert_eq!(pending.steps, before.steps);
    assert!(pending.revision > before.revision);
    progress.coordinator.retry(&progress.request_id).unwrap();
    let new_round = progress
        .coordinator
        .begin_owner_progress(&progress.request_id)
        .unwrap()
        .unwrap();
    assert!(new_round > progress.round);
    let current = progress.coordinator.request().unwrap().unwrap();
    old.returned(&Ok(CloseReport::default()));
    progress.phase(AppExitPhase::Finishing).unwrap();
    let after = progress.coordinator.request().unwrap().unwrap();
    assert_eq!(after.revision, current.revision);
    assert!(after.steps.is_empty());
    progress.coordinator.fail_with_report(&["test failure".into()], &[], &[]).unwrap();
    assert!(progress.coordinator.cancel(&progress.request_id));
    let next = progress.coordinator.review_exit().unwrap().0.unwrap();
    assert_ne!(next.request_id, progress.request_id);
    old.started();
    assert_eq!(
        progress.coordinator.request().unwrap().unwrap().request_id,
        next.request_id
    );
    assert!(
        progress
            .coordinator
            .request()
            .unwrap()
            .unwrap()
            .steps
            .is_empty()
    );
}

#[test]
fn project_phase_results_keep_identity_timing_and_original_diagnostic() {
    use crate::commands::project_execution_stop::progress::{ProjectProgress, project_label};
    let progress = progress();
    let parent = progress.owner_with_detail(
        "project:p".into(),
        project_label(Some("测试项目")),
        Some("项目 ID：p".into()),
    );
    parent.started();
    let independent = progress.owner("connections".into(), "应用连接 owner".into());
    independent.started();
    let mut producer = ProjectProgress::new(Some(progress.project_steps("p")));
    let first = producer.begin(
        "changes",
        "核查并暂停变更，保存停止结果",
        Some("Change c：测试变更".into()),
    );
    let active = progress.coordinator.request().unwrap().unwrap();
    let at = active
        .steps
        .iter()
        .find(|step| step.key == "project:p/changes")
        .unwrap()
        .started_at_ms;
    assert!(at.is_some());
    first.completed("停止结果已保存".into());
    let waiting = producer.begin(
        "turns",
        "核查 Agent 任务并等待回执收尾",
        Some("Session s".into()),
    );
    waiting.pending("Agent Turn or its receipt is still settling");
    let source = ErrorScope::named("stop_project_execution").message("save refused");
    let error_id = source.error_id().unwrap().to_owned();
    let failed = producer.begin(
        "references",
        "释放项目连接引用并保存会话结果",
        Some("Session s".into()),
    );
    let result: Result<(), ErrorInput> = Err(source.into());
    failed.returned(&result);
    let mut report = CloseReport::failed(result.unwrap_err());
    report
        .pending
        .push("Agent Turn or its receipt is still settling".into());
    parent.returned(&Ok(report));
    let snapshot = progress.coordinator.request().unwrap().unwrap();
    let parent = &snapshot.steps[0];
    assert_eq!(parent.label.as_deref(), Some("停止「测试项目」中的工作"));
    assert!(parent.detail.as_ref().unwrap().contains("项目 ID：p"));
    assert_eq!(parent.status, ActionStepStatus::Failed);
    let changes = snapshot
        .steps
        .iter()
        .find(|step| step.key == "project:p/changes")
        .unwrap();
    assert_eq!(changes.status, ActionStepStatus::Completed);
    assert_eq!(changes.parent_key.as_deref(), Some("project:p"));
    assert_eq!(changes.started_at_ms, at);
    assert!(changes.finished_at_ms >= at);
    let turns = snapshot
        .steps
        .iter()
        .find(|step| step.key == "project:p/turns")
        .unwrap();
    assert_eq!(turns.status, ActionStepStatus::Pending);
    assert!(turns.finished_at_ms.is_some());
    assert!(turns.detail.as_ref().unwrap().contains("Session s"));
    assert_eq!(turns.depends_on.as_ref().unwrap(), &["project:p/changes"]);
    let failed = snapshot
        .steps
        .iter()
        .find(|step| step.key == "project:p/references")
        .unwrap();
    assert_eq!(failed.status, ActionStepStatus::Failed);
    assert_eq!(
        failed.diagnostic.as_ref().unwrap()["data"]["errorId"],
        error_id
    );
    assert_eq!(
        parent.diagnostic.as_ref().unwrap()["data"]["errorId"],
        error_id
    );
    assert_eq!(snapshot.steps[1].status, ActionStepStatus::Active);
    assert_eq!(
        progress.coordinator.request().unwrap().unwrap().steps,
        snapshot.steps
    );
    assert!(!progress.coordinator.take_exit_permission());
}

#[test]
fn absent_project_name_and_empty_checks_do_not_invent_resource_steps() {
    use crate::commands::project_execution_stop::progress::{ProjectProgress, project_label};
    let progress = progress();
    assert_eq!(project_label(None), project_label(Some("  ")));
    let parent = progress.owner_with_detail(
        "project:p".into(),
        project_label(None),
        Some("项目 ID：p".into()),
    );
    parent.started();
    let mut producer = ProjectProgress::new(Some(progress.project_steps("p")));
    producer
        .begin("changes", "核查项目停止状态", None)
        .completed("核查完成，没有活动变更需要暂停".into());
    parent.returned(&Ok(CloseReport::default()));
    let snapshot = progress.coordinator.request().unwrap().unwrap();
    assert_eq!(snapshot.steps.len(), 2);
    assert_eq!(
        snapshot.steps[0].label.as_deref(),
        Some("停止项目中的工作（名称不可用）")
    );
    assert!(
        snapshot
            .steps
            .iter()
            .all(|step| step.status == ActionStepStatus::Completed)
    );
    progress
        .coordinator
        .await_decision(
            &progress.request_id,
            super::super::AppExitRequest::empty(AppExitPhase::AwaitingDecision),
            vec![],
        )
        .unwrap();
    progress.coordinator.retry(&progress.request_id).unwrap();
    progress
        .coordinator
        .begin_owner_progress(&progress.request_id)
        .unwrap();
    let current = progress.coordinator.request().unwrap().unwrap();
    producer
        .begin("late", "旧轮迟到阶段", None)
        .completed("旧结果".into());
    parent.returned(&Ok(CloseReport::default()));
    assert_eq!(
        progress.coordinator.request().unwrap().unwrap().revision,
        current.revision
    );
    assert!(
        progress
            .coordinator
            .request()
            .unwrap()
            .unwrap()
            .steps
            .is_empty()
    );
}
