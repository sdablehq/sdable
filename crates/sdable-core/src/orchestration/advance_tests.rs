#![cfg(test)]
use super::{
    tests::{draft, enable, repository, unqualified_draft},
    *,
};
use crate::authority::ChangeId;
use crate::authority_storage::AuthorityRepository;

fn mark(repo: &mut AuthorityRepository, project: &ProjectId, change: &ChangeId) {
    repo.set_change_prepared(
        project,
        change,
        0,
        true,
        &format!("mark:{}", change.as_str()),
    )
    .unwrap();
}

fn outside(repo: &mut AuthorityRepository, project: &ProjectId, change: &ChangeId) {
    repo.orchestration()
        .move_prepared_queue_object(
            project,
            QueueObjectKind::Change,
            change.as_str(),
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
}

fn queue(repo: &AuthorityRepository, project: &ProjectId) -> Vec<ProjectQueueObject> {
    repo.orchestration_read().project_queue(project).unwrap()
}

fn read_snapshot(
    repo: &AuthorityRepository,
    project: &ProjectId,
) -> crate::orchestration::OrchestrationSnapshot {
    repo.orchestration_read()
        .orchestration_snapshot(project)
        .unwrap()
}

fn reason(receipt: &AdvanceReceipt) -> Option<&OrchestrationOperation> {
    receipt.operation.as_ref().map(AdmittedOperation::operation)
}

fn attach(
    repo: &mut AuthorityRepository,
    project: &ProjectId,
    initiative: &str,
    members: &[&ChangeId],
) {
    let sequence: i64 = repo
        .db
        .query_row(
            "SELECT COALESCE(MAX(creation_sequence),0)+1 FROM initiatives",
            [],
            |row| row.get(0),
        )
        .unwrap();
    repo.db
        .execute(
            "INSERT INTO initiatives(initiative_id,creation_sequence,title,description,status,source_json)
             VALUES(?1,?2,?3,'','Active','{\"initiativePlanId\":\"plan\",\"versionId\":\"version\",\"fingerprint\":\"fingerprint\"}')",
            (initiative, sequence, initiative),
        )
        .unwrap();
    for change in members {
        repo.db
            .execute(
                "INSERT INTO initiative_membership(change_id,initiative_id) VALUES(?1,?2)",
                (change.as_str(), initiative),
            )
            .unwrap();
        repo.db
            .execute(
                "INSERT INTO initiative_members(initiative_id,change_id,depends_json)
                 VALUES(?1,?2,'[]')",
                (initiative, change.as_str()),
            )
            .unwrap();
    }
    repo.orchestration()
        .observe_prepared_queue(project)
        .unwrap();
}

#[test]
fn outside_prepared_draft_is_included_and_started_under_one_receipt() {
    let (_directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "outside-start");
    mark(&mut repo, &project, &change.id);
    outside(&mut repo, &project, &change.id);
    assert_eq!(
        queue(&repo, &project)
            .iter()
            .find(|object| object.id == change.id.as_str())
            .unwrap()
            .zone,
        QueueZone::Outside
    );

    let AdvanceObservation::Start(candidate) = repo
        .orchestration_read()
        .observe_advance(&project, QueueObjectKind::Change, change.id.as_str())
        .unwrap()
    else {
        panic!("a qualified outside Draft is startable");
    };
    let receipt = repo
        .orchestration()
        .commit_advance(
            &project,
            "advance-outside",
            QueueObjectKind::Change,
            change.id.as_str(),
            Some(&candidate),
            serde_json::json!({"revision":1,"commit":"head"}),
            10,
        )
        .unwrap();
    assert!(receipt.admitted);
    assert!(!receipt.attached);
    let operation = reason(&receipt).unwrap();
    assert_eq!(operation.kind, OperationKind::Start);
    assert!(matches!(operation.source, OperationSource::Human { .. }));
    assert_eq!(operation.basis["manualAdvance"], true);
    assert_eq!(operation.basis["temporary"], false);

    let read = queue(&repo, &project);
    let object = read
        .iter()
        .find(|object| object.id == change.id.as_str())
        .unwrap();
    assert_eq!(object.zone, QueueZone::Work);
    assert_eq!(object.waiting_position, None);
    assert!(!object.manually_removed);
    assert!(object.advancing);
    let snapshot = read_snapshot(&repo, &project);
    assert_eq!((snapshot.work_count(), snapshot.temporary_count()), (1, 0));

    let repeated = repo
        .orchestration()
        .commit_advance(
            &project,
            "advance-outside",
            QueueObjectKind::Change,
            change.id.as_str(),
            None,
            serde_json::json!({}),
            10,
        )
        .unwrap();
    assert!(repeated.admitted && repeated.attached);
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .operations
            .iter()
            .filter(|operation| operation.kind == OperationKind::Start)
            .count(),
        1
    );
}

fn full_capacity_temporary_advance(
    repo: &mut AuthorityRepository,
    project: &ProjectId,
) -> (ChangeId, String) {
    repo.orchestration()
        .configure_orchestration(project, 0, 3, 2)
        .unwrap();
    enable(repo, project);
    for id in ["normal-a", "normal-b", "normal-c"] {
        let change = draft(repo, project, id);
        mark(repo, project, &change.id);
        repo.orchestration()
            .admit_next_prepared(project, id, |_| Ok(serde_json::json!({})))
            .unwrap()
            .unwrap();
    }
    let temporary = draft(repo, project, "temporary-advance");
    mark(repo, project, &temporary.id);
    let AdvanceObservation::Start(candidate) = repo
        .orchestration_read()
        .observe_advance(project, QueueObjectKind::Change, temporary.id.as_str())
        .unwrap()
    else {
        panic!("the fourth qualified Draft is startable");
    };
    let receipt = repo
        .orchestration()
        .commit_advance(
            project,
            "temporary-start",
            QueueObjectKind::Change,
            temporary.id.as_str(),
            Some(&candidate),
            serde_json::json!({"revision":1,"commit":"head"}),
            11,
        )
        .unwrap();
    let operation = reason(&receipt).unwrap();
    assert_eq!(operation.basis["temporary"], true);
    (temporary.id, operation.id.clone())
}

#[test]
fn a_full_work_limit_allocates_exactly_one_temporary_slot_and_releases_it_once() {
    let (_directory, mut repo, project) = repository();
    let (temporary, operation_id) = full_capacity_temporary_advance(&mut repo, &project);
    let snapshot = read_snapshot(&repo, &project);
    assert_eq!((snapshot.work_count(), snapshot.temporary_count()), (3, 1));
    assert_eq!(snapshot.projection().human_start_count, 1);
    assert_eq!(
        repo.orchestration_read()
            .observe_advance(&project, QueueObjectKind::Change, temporary.as_str())
            .unwrap(),
        AdvanceObservation::Attached,
        "an unsettled advance attaches instead of starting again"
    );

    repo.orchestration()
        .settle_orchestration_operation(
            &project,
            &operation_id,
            OperationState::Unknown,
            Some(serde_json::json!({"reason":"responseLost"})),
        )
        .unwrap();
    assert_eq!(read_snapshot(&repo, &project).temporary_count(), 1);
    repo.orchestration()
        .settle_orchestration_operation(
            &project,
            &operation_id,
            OperationState::Succeeded,
            Some(serde_json::json!({"reason":"started"})),
        )
        .unwrap();
    let settled = read_snapshot(&repo, &project);
    assert_eq!(settled.temporary_count(), 0);
    repo.orchestration()
        .settle_orchestration_operation(
            &project,
            &operation_id,
            OperationState::Succeeded,
            Some(serde_json::json!({"reason":"started"})),
        )
        .unwrap();
    assert_eq!(read_snapshot(&repo, &project).temporary_count(), 0);
}

#[test]
fn handover_keeps_the_temporary_slot_until_the_original_execution_settles() {
    let (_directory, mut repo, project) = repository();
    let (temporary, operation_id) = full_capacity_temporary_advance(&mut repo, &project);
    repo.orchestration()
        .handover_orchestration(&project, &temporary)
        .unwrap();
    let handed_over = read_snapshot(&repo, &project);
    assert_eq!(handed_over.temporary_count(), 1);
    assert_eq!(handed_over.projection().human_start_count, 1);
    assert!(
        handed_over
            .subscriptions
            .iter()
            .any(|task| task.change_id == temporary && task.handed_over)
    );

    repo.orchestration()
        .settle_orchestration_operation(
            &project,
            &operation_id,
            OperationState::Succeeded,
            Some(serde_json::json!({"reason":"started"})),
        )
        .unwrap();
    assert_eq!(read_snapshot(&repo, &project).temporary_count(), 0);
}

#[test]
fn an_ineligible_outside_object_waits_at_the_tail_without_being_admitted() {
    let (_directory, mut repo, project) = repository();
    let waiting = draft(&mut repo, &project, "kept-head");
    mark(&mut repo, &project, &waiting.id);
    let ineligible = unqualified_draft(&mut repo, &project, "no-plan");
    mark(&mut repo, &project, &ineligible.id);
    outside(&mut repo, &project, &ineligible.id);

    let receipt = repo
        .orchestration()
        .commit_advance(
            &project,
            "advance-ineligible",
            QueueObjectKind::Change,
            ineligible.id.as_str(),
            None,
            serde_json::json!({}),
            12,
        )
        .unwrap();
    assert!(!receipt.admitted);
    let read = queue(&repo, &project);
    let object = read
        .iter()
        .find(|object| object.id == ineligible.id.as_str())
        .unwrap();
    assert_eq!(object.zone, QueueZone::Waiting);
    assert_eq!(object.waiting_position, Some(2));
    assert!(!object.manually_removed);
    assert_eq!(
        read.iter()
            .find(|object| object.id == waiting.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
    assert!(read_snapshot(&repo, &project).subscriptions.is_empty());
}

#[test]
fn initiative_advance_selects_one_member_and_keeps_its_waiting_position() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "initiative-advance-first");
    let second = draft(&mut repo, &project, "initiative-advance-second");
    attach(
        &mut repo,
        &project,
        "initiative:advance",
        &[&first.id, &second.id],
    );
    mark(&mut repo, &project, &first.id);
    mark(&mut repo, &project, &second.id);
    enable(&mut repo, &project);

    let AdvanceObservation::Start(candidate) = repo
        .orchestration_read()
        .observe_advance(&project, QueueObjectKind::Initiative, "initiative:advance")
        .unwrap()
    else {
        panic!("an Initiative with a prepared member is startable");
    };
    assert_eq!(candidate.id, first.id);
    let receipt = repo
        .orchestration()
        .commit_advance(
            &project,
            "advance-initiative",
            QueueObjectKind::Initiative,
            "initiative:advance",
            Some(&candidate),
            serde_json::json!({"revision":1,"commit":"head"}),
            13,
        )
        .unwrap();
    assert!(receipt.admitted);
    let read = queue(&repo, &project);
    let initiative = read
        .iter()
        .find(|object| object.id == "initiative:advance")
        .unwrap();
    assert_eq!(initiative.zone, QueueZone::Work);
    assert_eq!(initiative.waiting_position, Some(1));
    assert_eq!(
        read.iter()
            .filter(|object| object.id == "initiative:advance")
            .count(),
        1
    );
    assert_eq!(
        repo.orchestration_read()
            .observe_advance(&project, QueueObjectKind::Initiative, "initiative:advance")
            .unwrap(),
        AdvanceObservation::Attached
    );
}

#[test]
fn adopting_a_running_object_consumes_its_waiting_intent() {
    let (_directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "adopt-running");
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id=?1",
            [change.id.as_str()],
        )
        .unwrap();
    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            change.id.as_str(),
            QueueMoveTarget::Waiting,
            None,
        )
        .unwrap();
    enable(&mut repo, &project);

    let receipt = repo
        .orchestration()
        .commit_advance(
            &project,
            "adopt-running",
            QueueObjectKind::Change,
            change.id.as_str(),
            None,
            serde_json::json!({}),
            15,
        )
        .unwrap();
    assert!(receipt.admitted && receipt.attached);
    let read = queue(&repo, &project);
    let object = read
        .iter()
        .find(|object| object.id == change.id.as_str())
        .unwrap();
    assert_eq!(object.zone, QueueZone::Work);
    assert_eq!(object.waiting_position, None);
    assert_eq!(read_snapshot(&repo, &project).work_count(), 1);
}

#[test]
fn advance_attaches_to_a_current_task_without_starting_again() {
    let (_directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "already-managed");
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id=?1",
            [change.id.as_str()],
        )
        .unwrap();
    let change = repo.change(&project, &change.id).unwrap();
    enable(&mut repo, &project);
    repo.orchestration()
        .adopt_orchestration_change(&project, &change.id, "adopted", 1)
        .unwrap();
    assert_eq!(
        repo.orchestration_read()
            .observe_advance(&project, QueueObjectKind::Change, change.id.as_str())
            .unwrap(),
        AdvanceObservation::Attached
    );
    let before = read_snapshot(&repo, &project).operations.len();
    let receipt = repo
        .orchestration()
        .commit_advance(
            &project,
            "advance-managed",
            QueueObjectKind::Change,
            change.id.as_str(),
            None,
            serde_json::json!({}),
            14,
        )
        .unwrap();
    assert!(receipt.admitted && receipt.attached);
    assert_eq!(read_snapshot(&repo, &project).operations.len(), before);
}
