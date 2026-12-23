#![cfg(test)]
use super::{
    tests::{draft, enable, repository},
    *,
};
use crate::authority::ChangeId;
use crate::authority_storage::AuthorityRepository;

fn queue(repo: &AuthorityRepository, project: &ProjectId) -> Vec<ProjectQueueObject> {
    repo.orchestration_read().project_queue(project).unwrap()
}

fn position(queue: &[ProjectQueueObject], kind: QueueObjectKind, id: &str) -> Option<u64> {
    queue
        .iter()
        .find(|object| object.kind == kind && object.id == id)
        .and_then(|object| object.waiting_position)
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

#[test]
fn waiting_anchor_inserts_and_reorders_while_a_stale_anchor_preserves_the_saved_order() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "anchor-first");
    let second = draft(&mut repo, &project, "anchor-second");
    let third = draft(&mut repo, &project, "anchor-third");
    for change in [&first, &second, &third] {
        mark(&mut repo, &project, &change.id);
    }
    assert_eq!(
        (1, 2, 3),
        (
            position(
                &queue(&repo, &project),
                QueueObjectKind::Change,
                first.id.as_str()
            )
            .unwrap(),
            position(
                &queue(&repo, &project),
                QueueObjectKind::Change,
                second.id.as_str()
            )
            .unwrap(),
            position(
                &queue(&repo, &project),
                QueueObjectKind::Change,
                third.id.as_str()
            )
            .unwrap(),
        )
    );

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            third.id.as_str(),
            QueueMoveTarget::Waiting,
            Some(QueueAnchor {
                kind: QueueObjectKind::Change,
                id: first.id.as_str().to_owned(),
            }),
        )
        .unwrap();
    let reordered = queue(&repo, &project);
    assert_eq!(
        position(&reordered, QueueObjectKind::Change, third.id.as_str()),
        Some(1)
    );
    assert_eq!(
        position(&reordered, QueueObjectKind::Change, first.id.as_str()),
        Some(2)
    );
    assert_eq!(
        position(&reordered, QueueObjectKind::Change, second.id.as_str()),
        Some(3)
    );

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            third.id.as_str(),
            QueueMoveTarget::Waiting,
            None,
        )
        .unwrap();
    let appended = queue(&repo, &project);
    assert_eq!(
        position(&appended, QueueObjectKind::Change, third.id.as_str()),
        Some(3)
    );

    let saved = queue(&repo, &project);
    let updated = repo
        .orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            first.id.as_str(),
            QueueMoveTarget::Waiting,
            Some(QueueAnchor {
                kind: QueueObjectKind::Change,
                id: "left-the-queue".into(),
            }),
        )
        .unwrap();
    assert!(!updated, "a stale anchor preserves the saved order");
    assert_eq!(
        queue(&repo, &project)
            .iter()
            .map(|object| (object.kind, object.id.clone(), object.waiting_position))
            .collect::<Vec<_>>(),
        saved
            .iter()
            .map(|object| (object.kind, object.id.clone(), object.waiting_position))
            .collect::<Vec<_>>()
    );
}

#[test]
fn valid_top_level_objects_move_in_and_out_without_touching_unrelated_positions() {
    let (_directory, mut repo, project) = repository();
    let waiting = draft(&mut repo, &project, "waiting-object");
    mark(&mut repo, &project, &waiting.id);
    let outside = draft(&mut repo, &project, "outside-object");
    mark(&mut repo, &project, &outside.id);
    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            outside.id.as_str(),
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();

    let read = queue(&repo, &project);
    let outside_object = read
        .iter()
        .find(|object| object.id == outside.id.as_str())
        .unwrap();
    assert_eq!(outside_object.zone, QueueZone::Outside);
    assert!(outside_object.manually_removed);

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            outside.id.as_str(),
            QueueMoveTarget::Waiting,
            Some(QueueAnchor {
                kind: QueueObjectKind::Change,
                id: waiting.id.as_str().to_owned(),
            }),
        )
        .unwrap();
    let included = queue(&repo, &project);
    let object = included
        .iter()
        .find(|object| object.id == outside.id.as_str())
        .unwrap();
    assert_eq!(object.zone, QueueZone::Waiting);
    assert_eq!(object.waiting_position, Some(1));
    assert!(!object.manually_removed);
    assert_eq!(
        position(&included, QueueObjectKind::Change, waiting.id.as_str()),
        Some(2)
    );

    assert!(
        repo.orchestration()
            .move_prepared_queue_object(
                &project,
                QueueObjectKind::Change,
                outside.id.as_str(),
                QueueMoveTarget::Outside,
                None,
            )
            .is_ok()
    );
    assert!(
        repo.orchestration()
            .move_prepared_queue_object(
                &project,
                QueueObjectKind::Change,
                outside.id.as_str(),
                QueueMoveTarget::Outside,
                None,
            )
            .is_err(),
        "an object already outside has no valid transition"
    );
}

#[test]
fn initiative_leaves_and_returns_to_the_requested_position_after_reopen() {
    let (directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "initiative-first");
    let second = draft(&mut repo, &project, "initiative-second");
    attach(
        &mut repo,
        &project,
        "initiative:move",
        &[&first.id, &second.id],
    );
    mark(&mut repo, &project, &first.id);
    mark(&mut repo, &project, &second.id);
    let tail = draft(&mut repo, &project, "initiative-tail");
    mark(&mut repo, &project, &tail.id);
    let before = queue(&repo, &project);
    assert_eq!(
        position(&before, QueueObjectKind::Initiative, "initiative:move"),
        Some(1)
    );

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Initiative,
            "initiative:move",
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
    let removed = queue(&repo, &project);
    let initiative = removed
        .iter()
        .find(|object| object.id == "initiative:move")
        .unwrap();
    assert_eq!(initiative.zone, QueueZone::Outside);
    assert!(initiative.manually_removed);
    assert_eq!(
        position(&removed, QueueObjectKind::Change, tail.id.as_str()),
        Some(2)
    );

    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Initiative,
            "initiative:move",
            QueueMoveTarget::Waiting,
            Some(QueueAnchor {
                kind: QueueObjectKind::Change,
                id: tail.id.as_str().to_owned(),
            }),
        )
        .unwrap();
    let returned = queue(&repo, &project);
    let initiative = returned
        .iter()
        .find(|object| object.id == "initiative:move")
        .unwrap();
    assert_eq!(initiative.zone, QueueZone::Waiting);
    assert_eq!(initiative.waiting_position, Some(1));
    assert!(!initiative.manually_removed);
    assert_eq!(
        position(&returned, QueueObjectKind::Change, tail.id.as_str()),
        Some(2)
    );
    assert_eq!(
        returned
            .iter()
            .filter(|object| object.id == "initiative:move")
            .count(),
        1
    );
}

#[test]
fn moving_work_out_hands_over_the_current_task_and_the_original_settles_once() {
    let (_directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "working-out");
    mark(&mut repo, &project, &change.id);
    enable(&mut repo, &project);
    let subscription = repo
        .orchestration()
        .admit_next_prepared(&project, "start-working-out", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap()
        .link()
        .id;

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            change.id.as_str(),
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
    let read = queue(&repo, &project);
    let object = read
        .iter()
        .find(|object| object.id == change.id.as_str())
        .unwrap();
    assert_eq!(object.zone, QueueZone::Outside);
    assert!(object.manually_removed);
    assert!(
        repo.orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap()
            .subscriptions
            .iter()
            .find(|task| task.id == subscription)
            .unwrap()
            .handed_over
    );

    repo.orchestration()
        .settle_orchestration_operation(&project, &subscription, OperationState::Succeeded, None)
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&project, &subscription, OperationState::Succeeded, None)
        .unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_operation(&subscription)
            .unwrap()
            .unwrap()
            .state,
        OperationState::Succeeded
    );
}

#[test]
fn reconcile_keeps_an_explicitly_moved_object_waiting_until_it_is_consumed() {
    let (_directory, mut repo, project) = repository();
    let running = draft(&mut repo, &project, "explicit-running");
    let unmarked = draft(&mut repo, &project, "explicit-unmarked");
    repo.db
        .execute(
            "UPDATE changes SET stage='Running' WHERE id=?1",
            [running.id.as_str()],
        )
        .unwrap();
    for change in [&running, &unmarked] {
        repo.orchestration()
            .move_prepared_queue_object(
                &project,
                QueueObjectKind::Change,
                change.id.as_str(),
                QueueMoveTarget::Waiting,
                None,
            )
            .unwrap();
    }
    repo.orchestration()
        .observe_prepared_queue(&project)
        .unwrap();
    let read = queue(&repo, &project);
    for change in [&running, &unmarked] {
        let object = read
            .iter()
            .find(|object| object.id == change.id.as_str())
            .unwrap();
        assert_eq!(object.zone, QueueZone::Waiting, "{}", change.id.as_str());
        assert!(object.waiting_position.is_some());
    }
    assert!(
        read.iter()
            .all(|object| object.id != unmarked.id.as_str() || object.zone != QueueZone::Outside)
    );
}

#[test]
fn an_object_with_an_unsettled_advance_cannot_move_again() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "pending-first");
    let second = draft(&mut repo, &project, "pending-second");
    for change in [&first, &second] {
        mark(&mut repo, &project, &change.id);
    }
    repo.orchestration()
        .configure_orchestration(&project, 0, 1, 2)
        .unwrap();
    enable(&mut repo, &project);
    repo.orchestration()
        .admit_next_prepared(&project, "automatic", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();

    let target = repo
        .orchestration_read()
        .observe_advance(&project, QueueObjectKind::Change, second.id.as_str())
        .unwrap();
    let AdvanceObservation::Start(candidate) = target else {
        panic!("the second prepared Draft should be startable");
    };
    repo.orchestration()
        .commit_advance(
            &project,
            "manual-advance",
            QueueObjectKind::Change,
            second.id.as_str(),
            Some(&candidate),
            serde_json::json!({"revision":1,"commit":"head"}),
            1,
        )
        .unwrap();
    let read = queue(&repo, &project);
    assert!(
        read.iter()
            .find(|object| object.id == second.id.as_str())
            .unwrap()
            .advancing
    );
    assert!(
        repo.orchestration()
            .move_prepared_queue_object(
                &project,
                QueueObjectKind::Change,
                second.id.as_str(),
                QueueMoveTarget::Outside,
                None,
            )
            .is_err()
    );
    assert_eq!(
        repo.orchestration_read()
            .observe_advance(&project, QueueObjectKind::Change, second.id.as_str())
            .unwrap(),
        AdvanceObservation::Attached
    );
}
