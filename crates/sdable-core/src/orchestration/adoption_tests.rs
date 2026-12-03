#![cfg(test)]
use super::{
    tests::{draft, enable, repository},
    *,
};
use crate::authority::{ChangeId, Stage};
use crate::authority_storage::AuthorityRepository;

fn set_stage(repo: &AuthorityRepository, project: &ProjectId, change: &ChangeId, stage: Stage) {
    let name = serde_json::to_value(stage).unwrap();
    let changed = repo
        .db
        .execute(
            "UPDATE changes SET stage=?1 WHERE (SELECT owner_project_id FROM project_storage_owner WHERE singleton=1)=?2 AND id=?3",
            (name.as_str().unwrap(), project.as_str(), change.as_str()),
        )
        .unwrap();
    assert_eq!(changed, 1);
}

fn running(
    repo: &mut AuthorityRepository,
    project: &ProjectId,
    id: &str,
) -> crate::authority::ChangeRecord {
    let change = draft(repo, project, id);
    set_stage(repo, project, &change.id, Stage::Running);
    repo.change(project, &change.id).unwrap()
}

fn manual_source(subscription: &OrchestrationSubscription) -> (&str, u64, Option<&str>) {
    match &subscription.source {
        OrchestrationSource::ManualAdoption {
            command_id,
            adopted_at_ms,
            previous_subscription_id,
        } => (
            command_id.as_str(),
            *adopted_at_ms,
            previous_subscription_id.as_deref(),
        ),
        OrchestrationSource::PreparedMarker { .. } => {
            panic!("adopted subscription must record a manual source")
        }
    }
}

#[test]
fn adopting_running_and_ready_changes_reserves_work_without_starting_operations() {
    let (_dir, mut repo, project) = repository();
    let running = running(&mut repo, &project, "running");
    let ready = draft(&mut repo, &project, "ready");
    set_stage(&repo, &project, &ready.id, Stage::Ready);
    let ready = repo.change(&project, &ready.id).unwrap();
    enable(&mut repo, &project);

    let first = repo
        .orchestration()
        .adopt_orchestration_change(&project, &running.id, "adopt-running", 100)
        .unwrap();
    assert_eq!(first.change_id, running.id);
    assert_eq!(first.group, Group::Work);
    assert!(first.active_operation_id.is_none());
    assert!(!first.handed_over);
    assert_eq!(
        manual_source(&first),
        ("adopt-running", 100, None),
        "adoption records its command, time and no predecessor"
    );

    let second = repo
        .orchestration()
        .adopt_orchestration_change(&project, &ready.id, "adopt-ready", 200)
        .unwrap();
    assert_eq!(second.change_id, ready.id);
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(snapshot.work_count(), 2);
    assert!(
        snapshot.operations.is_empty(),
        "adoption must not record a Start, Continue or Accept operation"
    );
}

#[test]
fn duplicate_adoption_returns_the_existing_subscription() {
    let (_dir, mut repo, project) = repository();
    let change = running(&mut repo, &project, "duplicate");
    enable(&mut repo, &project);
    let first = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-one", 100)
        .unwrap();
    let repeated = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-two", 200)
        .unwrap();
    assert_eq!(repeated.id, first.id);
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .subscriptions
            .len(),
        1
    );
    assert_eq!(
        repo.orchestration()
            .adopt_orchestration_change(&project, &change.id, "adopt-again", 300)
            .unwrap()
            .id,
        first.id
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .subscriptions
            .len(),
        1
    );
}

#[test]
fn draft_done_and_cancelled_targets_are_not_adoptable() {
    let (_dir, mut repo, project) = repository();
    let draft = draft(&mut repo, &project, "draft");
    let done = running(&mut repo, &project, "done");
    set_stage(&repo, &project, &done.id, Stage::Done);
    let done = repo.change(&project, &done.id).unwrap();
    let cancelled = running(&mut repo, &project, "cancelled");
    set_stage(&repo, &project, &cancelled.id, Stage::Cancelled);
    let cancelled = repo.change(&project, &cancelled.id).unwrap();
    enable(&mut repo, &project);
    for change in [draft.id, done.id, cancelled.id] {
        assert!(
            repo.orchestration()
                .adopt_orchestration_change(&project, &change, "rejected", 1)
                .is_err()
        );
    }
    assert!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .subscriptions
            .is_empty()
    );
}

#[test]
fn manual_adoption_while_paused_does_not_grant_or_start_automatic_execution() {
    let (_dir, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "paused-ready");
    set_stage(&repo, &project, &change.id, Stage::Ready);
    let change = repo.change(&project, &change.id).unwrap();

    let subscription = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "queued", 1)
        .unwrap();
    let read = |repo: &AuthorityRepository| {
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
    };
    let snapshot = read(&repo);
    assert!(snapshot.configuration.paused);
    assert!(snapshot.configuration.authorization.is_none());
    assert_eq!(snapshot.work_count(), 1);
    assert_eq!(snapshot.subscriptions, [subscription.clone()]);

    let admit = |repo: &mut AuthorityRepository| {
        repo.orchestration()
            .admit_orchestration_operation(
                &project,
                &subscription.id,
                "prepare-ready",
                OperationKind::PrepareAccept,
                serde_json::Value::Null,
            )
            .unwrap()
    };
    assert!(admit(&mut repo).is_none());
    assert!(read(&repo).operations.is_empty());

    enable(&mut repo, &project);
    assert!(admit(&mut repo).is_some());
    assert_eq!(read(&repo).work_count(), 1);
}

#[test]
fn backpressure_and_full_capacity_reject_adoption() {
    let (_dir, mut repo, project) = repository();
    let a = running(&mut repo, &project, "a");
    let b = running(&mut repo, &project, "b");
    enable(&mut repo, &project);
    let revision = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .configuration
        .revision;
    repo.orchestration()
        .configure_orchestration(&project, revision, 2, 0)
        .unwrap();
    repo.orchestration()
        .adopt_orchestration_change(&project, &a.id, "adopt-a", 1)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&project, "adopt-a", Some("human".into()), None, false)
        .unwrap();
    assert!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .backpressure
    );
    assert!(
        repo.orchestration()
            .adopt_orchestration_change(&project, &b.id, "blocked-by-pressure", 2)
            .is_err()
    );

    let (_dir, mut repo, project) = repository();
    let a = running(&mut repo, &project, "capacity-a");
    let b = running(&mut repo, &project, "capacity-b");
    let c = running(&mut repo, &project, "capacity-c");
    enable(&mut repo, &project);
    for (change, id) in [(&a, "capacity-one"), (&b, "capacity-two")] {
        repo.orchestration()
            .adopt_orchestration_change(&project, &change.id, id, 1)
            .unwrap();
    }
    assert!(
        repo.orchestration()
            .adopt_orchestration_change(&project, &c.id, "capacity-three", 1)
            .is_err()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .work_count(),
        2
    );
}

#[test]
fn re_adoption_creates_a_new_subscription_and_retains_the_settled_predecessor() {
    let (_dir, mut repo, project) = repository();
    let change = running(&mut repo, &project, "taken-over");
    enable(&mut repo, &project);
    let first = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-first", 100)
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&project, &change.id)
        .unwrap();
    let handed_over = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(handed_over.subscriptions.len(), 1);
    assert!(handed_over.subscriptions[0].handed_over);
    assert_eq!(handed_over.work_count(), 0);
    let second = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-second", 200)
        .unwrap();
    assert_eq!(
        manual_source(&second),
        ("adopt-second", 200, Some("adopt-first"))
    );
    assert!(second.source.is_re_adoption());
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(snapshot.subscriptions.len(), 2);
    assert_eq!(
        snapshot
            .subscriptions
            .iter()
            .filter(|subscription| subscription.current())
            .map(|subscription| subscription.id.as_str())
            .collect::<Vec<_>>(),
        ["adopt-second"]
    );
    assert_eq!(snapshot.work_count(), 1);
    let history = repo
        .orchestration()
        .orchestration_subscription_history(&project, &change.id)
        .unwrap();
    assert_eq!(
        history
            .iter()
            .map(|subscription| subscription.id.as_str())
            .collect::<Vec<_>>(),
        ["adopt-first", "adopt-second"]
    );
    repo.orchestration()
        .update_orchestration_subscription(&project, &first.id, None, None, false)
        .unwrap();
    let settled = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(settled.subscriptions.len(), 1);
    assert_eq!(settled.subscriptions[0].id, "adopt-second");
}

#[test]
fn takeover_after_re_adoption_targets_the_current_subscription() {
    let (_dir, mut repo, project) = repository();
    let change = running(&mut repo, &project, "takeover-current");
    enable(&mut repo, &project);
    let first = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-old", 1)
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&project, &change.id)
        .unwrap();
    let second = repo
        .orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-current", 2)
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&project, &change.id)
        .unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    let old = snapshot
        .subscriptions
        .iter()
        .find(|subscription| subscription.id == first.id)
        .unwrap();
    let current = snapshot
        .subscriptions
        .iter()
        .find(|subscription| subscription.id == second.id)
        .unwrap();
    assert!(old.handed_over);
    assert!(
        current.handed_over,
        "takeover must target the current subscription, not retained history"
    );
    assert_eq!(snapshot.work_count(), 0);
    assert!(
        repo.orchestration()
            .handover_orchestration(&project, &change.id)
            .is_err(),
        "a handover without a current subscription must report the real state"
    );
}

#[test]
fn handed_over_subscription_releases_its_work_slot_before_settlement() {
    let (_dir, mut repo, project) = repository();
    let first = running(&mut repo, &project, "handed-over-slot");
    let second = running(&mut repo, &project, "new-slot");
    let third = running(&mut repo, &project, "after-new-slot");
    enable(&mut repo, &project);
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
        .adopt_orchestration_change(&project, &first.id, "adopt-handover", 1)
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&project, &first.id)
        .unwrap();
    let second_adoption = repo
        .orchestration()
        .adopt_orchestration_change(&project, &second.id, "adopt-new", 2)
        .unwrap();
    assert_eq!(
        manual_source(&second_adoption).2,
        None,
        "a different Change has no predecessor"
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .work_count(),
        1,
        "the handed-over subscription no longer occupies the work slot"
    );
    assert!(
        repo.orchestration()
            .adopt_orchestration_change(&project, &third.id, "adopt-third", 3)
            .is_err(),
        "the new current subscription owns the only slot"
    );
}

#[test]
fn adoption_survives_reopen_with_source_command_time_and_predecessor() {
    let (dir, mut repo, project) = repository();
    let change = running(&mut repo, &project, "restart");
    enable(&mut repo, &project);
    repo.orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopt-restart", 777)
        .unwrap();
    drop(repo);
    let repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &project).unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(
        manual_source(&snapshot.subscriptions[0]),
        ("adopt-restart", 777, None)
    );
}

#[test]
fn concurrent_adoption_competes_for_one_work_slot_without_overcommit() {
    let (dir, mut repo, project) = repository();
    let first = running(&mut repo, &project, "concurrent-first");
    let second = running(&mut repo, &project, "concurrent-second");
    enable(&mut repo, &project);
    let revision = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .configuration
        .revision;
    repo.orchestration()
        .configure_orchestration(&project, revision, 1, 2)
        .unwrap();
    drop(repo);
    let path = dir.path().join("project.sqlite");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut workers = Vec::new();
    for (change, command) in [
        (first.id.clone(), "concurrent-adopt-first"),
        (second.id.clone(), "concurrent-adopt-second"),
    ] {
        let path = path.clone();
        let project = project.clone();
        let barrier = barrier.clone();
        workers.push(std::thread::spawn(move || {
            let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
            barrier.wait();
            repo.orchestration()
                .adopt_orchestration_change(&project, &change, command, 1)
                .map(|_| ())
                .map_err(|error| error.to_string())
        }));
    }
    let results = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        results.iter().filter(|result| result.is_ok()).count(),
        1,
        "one free slot admits at most one adoption: {results:?}"
    );
    let repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &project).unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(snapshot.subscriptions.len(), 1);
    assert_eq!(snapshot.work_count(), 1);
    assert_eq!(snapshot.configuration.work_limit, 1);
}
