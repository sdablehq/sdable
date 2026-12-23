#![cfg(test)]
use super::{
    tests::{draft, enable, repository, unqualified_draft},
    *,
};
use crate::authority::cleanup::CleanupKind;
use crate::authority::{ChangeId, CommandId};
use crate::authority_storage::AuthorityRepository;
use crate::error::ErrorInput;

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

fn queue(repo: &AuthorityRepository, project: &ProjectId) -> Vec<ProjectQueueObject> {
    repo.orchestration_read().project_queue(project).unwrap()
}

fn find<'a>(
    queue: &'a [ProjectQueueObject],
    kind: QueueObjectKind,
    id: &str,
) -> Option<&'a ProjectQueueObject> {
    queue
        .iter()
        .find(|object| object.kind == kind && object.id == id)
}

#[test]
fn independent_readiness_appends_once_and_unmarking_withdraws_without_duplicates() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "queue-first");
    let second = draft(&mut repo, &project, "queue-second");
    repo.set_change_prepared(&project, &first.id, 0, true, "mark-first")
        .unwrap();
    repo.set_change_prepared(&project, &second.id, 0, true, "mark-second")
        .unwrap();
    let read = queue(&repo, &project);
    assert_eq!(
        find(&read, QueueObjectKind::Change, first.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
    assert_eq!(
        find(&read, QueueObjectKind::Change, second.id.as_str())
            .unwrap()
            .waiting_position,
        Some(2)
    );

    repo.orchestration()
        .observe_prepared_queue(&project)
        .unwrap();
    let repeated = queue(&repo, &project);
    assert_eq!(
        find(&repeated, QueueObjectKind::Change, first.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
    assert_eq!(
        find(&repeated, QueueObjectKind::Change, second.id.as_str())
            .unwrap()
            .waiting_position,
        Some(2)
    );

    repo.set_change_prepared(&project, &first.id, 1, false, "unmark-first")
        .unwrap();
    let withdrawn = queue(&repo, &project);
    let first_object = find(&withdrawn, QueueObjectKind::Change, first.id.as_str()).unwrap();
    assert_eq!(first_object.zone, QueueZone::Outside);
    assert_eq!(first_object.waiting_position, None);
    assert_eq!(
        find(&withdrawn, QueueObjectKind::Change, second.id.as_str())
            .unwrap()
            .waiting_position,
        Some(2)
    );

    repo.set_change_prepared(&project, &first.id, 2, true, "remark-first")
        .unwrap();
    let remarked = queue(&repo, &project);
    assert_eq!(
        find(&remarked, QueueObjectKind::Change, first.id.as_str())
            .unwrap()
            .waiting_position,
        Some(3)
    );
}

#[test]
fn saved_queue_order_drives_admission_and_consumes_the_waiting_intent() {
    let (_directory, mut repo, project) = repository();
    let older = draft(&mut repo, &project, "created-older");
    let newer = draft(&mut repo, &project, "created-newer");
    repo.set_change_prepared(&project, &newer.id, 0, true, "mark-newer")
        .unwrap();
    repo.set_change_prepared(&project, &older.id, 0, true, "mark-older")
        .unwrap();
    enable(&mut repo, &project);

    let selected = repo
        .orchestration()
        .admit_next_prepared(&project, "admit-newer", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(selected.change(), &newer.id);
    let read = queue(&repo, &project);
    assert_eq!(
        find(&read, QueueObjectKind::Change, newer.id.as_str())
            .unwrap()
            .waiting_position,
        None
    );
    assert_eq!(
        find(&read, QueueObjectKind::Change, older.id.as_str())
            .unwrap()
            .waiting_position,
        Some(2)
    );
}

#[test]
fn an_ineligible_queue_head_is_skipped_for_the_next_qualified_candidate() {
    let (_directory, mut repo, project) = repository();
    let missing_plan = unqualified_draft(&mut repo, &project, "missing-plan");
    let qualified = draft(&mut repo, &project, "qualified");
    repo.set_change_prepared(&project, &missing_plan.id, 0, true, "mark-missing")
        .unwrap();
    repo.set_change_prepared(&project, &qualified.id, 0, true, "mark-qualified")
        .unwrap();
    enable(&mut repo, &project);

    let selected = repo
        .orchestration()
        .admit_next_prepared(&project, "skip-head", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(selected.change(), &qualified.id);
    let read = queue(&repo, &project);
    assert_eq!(
        find(&read, QueueObjectKind::Change, missing_plan.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
}

#[test]
fn an_initiative_keeps_its_position_until_no_pending_draft_remains() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "initiative-first");
    let second = draft(&mut repo, &project, "initiative-second");
    // Make creation order the opposite of ID order, independent of the clock and UUIDs.
    let (first, second) = if first.id < second.id {
        (second, first)
    } else {
        (first, second)
    };
    repo.db
        .execute(
            "UPDATE changes SET created_at_ms=CASE id WHEN ?1 THEN 1 ELSE 2 END WHERE id IN (?1,?2)",
            (first.id.as_str(), second.id.as_str()),
        )
        .unwrap();
    attach(
        &mut repo,
        &project,
        "initiative:queue",
        &[&first.id, &second.id],
    );
    repo.set_change_prepared(&project, &first.id, 0, true, "mark-first")
        .unwrap();
    assert!(
        find(
            &queue(&repo, &project),
            QueueObjectKind::Initiative,
            "initiative:queue"
        )
        .unwrap()
        .waiting_position
        .is_none()
    );
    repo.set_change_prepared(&project, &second.id, 0, true, "mark-second")
        .unwrap();
    let read = queue(&repo, &project);
    let initiative = find(&read, QueueObjectKind::Initiative, "initiative:queue").unwrap();
    assert_eq!(initiative.waiting_position, Some(1));
    assert_eq!(initiative.members.len(), 2);
    assert_eq!(
        initiative
            .members
            .iter()
            .map(|member| member.title.as_deref())
            .collect::<Vec<_>>(),
        [Some(first.title.as_str()), Some(second.title.as_str())]
    );
    assert!(
        read.iter()
            .all(|object| object.kind != QueueObjectKind::Change
                || (object.id != first.id.as_str() && object.id != second.id.as_str()))
    );

    enable(&mut repo, &project);
    let first_admitted = repo
        .orchestration()
        .admit_next_prepared(&project, "admit-first", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(first_admitted.change(), &first.id);
    let retained = queue(&repo, &project);
    assert_eq!(
        find(&retained, QueueObjectKind::Initiative, "initiative:queue")
            .unwrap()
            .waiting_position,
        Some(1)
    );

    let second_admitted = repo
        .orchestration()
        .admit_next_prepared(&project, "admit-second", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(second_admitted.change(), &second.id);
    let consumed = queue(&repo, &project);
    let initiative = find(&consumed, QueueObjectKind::Initiative, "initiative:queue").unwrap();
    assert_eq!(initiative.waiting_position, None);
    assert_eq!(initiative.zone, QueueZone::Work);
    assert!(
        initiative
            .members
            .iter()
            .all(|member| member.group == Some(Group::Work))
    );
}

#[test]
fn four_zone_read_returns_one_row_and_restores_waiting_after_the_last_task_releases() {
    let (_directory, mut repo, project) = repository();
    let started = draft(&mut repo, &project, "member-started");
    let pending = draft(&mut repo, &project, "member-pending");
    attach(
        &mut repo,
        &project,
        "initiative:zones",
        &[&started.id, &pending.id],
    );
    repo.set_change_prepared(&project, &started.id, 0, true, "mark-started")
        .unwrap();
    repo.set_change_prepared(&project, &pending.id, 0, true, "mark-pending")
        .unwrap();
    enable(&mut repo, &project);
    let subscription_id = repo
        .orchestration()
        .admit_next_prepared(&project, "admit-started", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap()
        .link()
        .id;

    let working = queue(&repo, &project);
    let initiative = find(&working, QueueObjectKind::Initiative, "initiative:zones").unwrap();
    assert_eq!(initiative.zone, QueueZone::Work);
    assert_eq!(initiative.waiting_position, Some(1));
    assert_eq!(
        working
            .iter()
            .filter(|object| object.id == "initiative:zones")
            .count(),
        1
    );
    assert!(
        working
            .iter()
            .all(|object| object.kind != QueueObjectKind::Change
                || (object.id != started.id.as_str() && object.id != pending.id.as_str()))
    );

    repo.orchestration()
        .settle_orchestration_operation(&project, &subscription_id, OperationState::Succeeded, None)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(
            &project,
            &subscription_id,
            None,
            Some("done".into()),
            false,
        )
        .unwrap();
    let waiting = queue(&repo, &project);
    let initiative = find(&waiting, QueueObjectKind::Initiative, "initiative:zones").unwrap();
    assert_eq!(initiative.zone, QueueZone::Waiting);
    assert_eq!(initiative.waiting_position, Some(1));

    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Initiative,
            "initiative:zones",
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
    let removed = queue(&repo, &project);
    let initiative = find(&removed, QueueObjectKind::Initiative, "initiative:zones").unwrap();
    assert_eq!(initiative.zone, QueueZone::Outside);
    assert_eq!(initiative.waiting_position, None);
    assert!(initiative.manually_removed);
}

#[test]
fn manual_removal_survives_reopen_and_rebuild_preserves_the_other_order() {
    let (directory, mut repo, project) = repository();
    let removed = draft(&mut repo, &project, "removed");
    let retained = draft(&mut repo, &project, "retained");
    repo.set_change_prepared(&project, &removed.id, 0, true, "mark-removed")
        .unwrap();
    repo.set_change_prepared(&project, &retained.id, 0, true, "mark-retained")
        .unwrap();
    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Change,
            removed.id.as_str(),
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
    repo.orchestration()
        .rebuild_prepared_queue(&project)
        .unwrap();
    let rebuilt = queue(&repo, &project);
    assert_eq!(
        find(&rebuilt, QueueObjectKind::Change, retained.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
    let object = find(&rebuilt, QueueObjectKind::Change, removed.id.as_str()).unwrap();
    assert!(object.manually_removed);
    assert_eq!(object.waiting_position, None);

    drop(repo);
    let repo =
        AuthorityRepository::open_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    let reopened = queue(&repo, &project);
    assert_eq!(
        find(&reopened, QueueObjectKind::Change, retained.id.as_str())
            .unwrap()
            .waiting_position,
        Some(1)
    );
    assert!(
        find(&reopened, QueueObjectKind::Change, removed.id.as_str())
            .unwrap()
            .manually_removed
    );
}

#[test]
fn blocked_capacity_still_stops_pulling_queued_work() {
    let (_directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "backpressure-first");
    let second = draft(&mut repo, &project, "backpressure-second");
    repo.set_change_prepared(&project, &first.id, 0, true, "mark-first")
        .unwrap();
    repo.set_change_prepared(&project, &second.id, 0, true, "mark-second")
        .unwrap();
    repo.orchestration()
        .configure_orchestration(&project, 0, 2, 0)
        .unwrap();
    enable(&mut repo, &project);
    let admitted = repo
        .orchestration()
        .admit_next_prepared(&project, "admit-first", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(
            &project,
            &admitted.link().id,
            OperationState::Succeeded,
            None,
        )
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(
            &project,
            &admitted.link().id,
            Some("human".into()),
            None,
            false,
        )
        .unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!((snapshot.work_count(), snapshot.blocked_count()), (1, 0));
    assert!(snapshot.backpressure);
    assert!(
        repo.orchestration()
            .admit_next_prepared(&project, "no-pull", |_| panic!(
                "backpressure must stop new selection"
            ))
            .unwrap()
            .is_none()
    );
}

#[test]
fn deleting_a_change_cleans_its_queue_reference() {
    let (_directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "deleted");
    repo.set_change_prepared(&project, &change.id, 0, true, "mark-deleted")
        .unwrap();
    repo.update_change(
        &project,
        &change.id,
        &[CommandId::from("delete".to_owned())],
        &[],
        |store| {
            let progress = store
                .begin_cleanup(&project, &change.id, change.revision, CleanupKind::Delete)
                .map_err(ErrorInput::from)?;
            let key = progress.key();
            while let Some(step) = store
                .cleanup_request(&key)
                .and_then(|progress| progress.next_step())
            {
                store
                    .acknowledge_cleanup_step(&key, step)
                    .map_err(ErrorInput::from)?;
            }
            store.finish_cleanup(&key).map_err(ErrorInput::from)?;
            Ok(())
        },
    )
    .unwrap();
    let remaining: i64 = repo
        .db
        .query_row(
            "SELECT COUNT(*) FROM orchestration_queue_entries
             WHERE object_kind='change' AND object_id=?1",
            [change.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
    assert!(
        queue(&repo, &project)
            .iter()
            .all(|object| object.id != change.id.as_str())
    );
}

#[test]
fn an_empty_initiative_is_read_outside_the_queue() {
    let (_directory, mut repo, project) = repository();
    attach(&mut repo, &project, "initiative:empty", &[]);
    let read = queue(&repo, &project);
    let initiative = find(&read, QueueObjectKind::Initiative, "initiative:empty").unwrap();
    assert_eq!(initiative.zone, QueueZone::Outside);
    assert_eq!(initiative.waiting_position, None);
    assert!(initiative.members.is_empty());
}

#[test]
fn abandoning_an_initiative_removes_its_waiting_and_manual_references() {
    let (directory, mut repo, project) = repository();
    let first = draft(&mut repo, &project, "abandon-first");
    attach(&mut repo, &project, "initiative:abandon", &[&first.id]);
    repo.set_change_prepared(&project, &first.id, 0, true, "mark-first")
        .unwrap();
    repo.orchestration()
        .move_prepared_queue_object(
            &project,
            QueueObjectKind::Initiative,
            "initiative:abandon",
            QueueMoveTarget::Outside,
            None,
        )
        .unwrap();
    let repository = crate::initiative_plan::InitiativePlanRepository::open(
        &directory.path().join("project.sqlite"),
        &project,
    )
    .unwrap();
    repository
        .abandon_initiative(crate::initiative_plan::InitiativeAbandonment {
            command_id: "abandon",
            initiative_id: "initiative:abandon",
            cleanup: None,
        })
        .unwrap();
    let remaining: i64 = repo
        .db
        .query_row(
            "SELECT COUNT(*) FROM orchestration_queue_entries
             WHERE object_kind='initiative' AND object_id='initiative:abandon'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
    assert!(
        queue(&repo, &project)
            .iter()
            .all(|object| object.id != "initiative:abandon")
    );
}

#[test]
fn project_queue_reads_one_snapshot_while_membership_changes() {
    use rusqlite::Connection;
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    use std::cell::RefCell;

    thread_local! {
        static WRITER: RefCell<Option<(std::path::PathBuf, String)>> = const { RefCell::new(None) };
    }

    let (directory, mut repo, project) = repository();
    let change = draft(&mut repo, &project, "snapshot-change");
    repo.set_change_prepared(&project, &change.id, 0, true, "mark-snapshot")
        .unwrap();
    WRITER.with(|slot| {
        *slot.borrow_mut() = Some((
            directory.path().join("project.sqlite"),
            change.id.as_str().to_owned(),
        ));
    });
    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event
                && statement.sql().contains("FROM initiative_membership")
            {
                let trigger = WRITER.with(|slot| slot.borrow_mut().take());
                if let Some((path, change_id)) = trigger {
                    let writer = Connection::open(path).unwrap();
                    writer
                        .execute_batch(&format!(
                            "BEGIN IMMEDIATE;
                             INSERT INTO initiatives(initiative_id,creation_sequence,title,description,status,source_json)
                             SELECT 'initiative:late',COALESCE(MAX(creation_sequence),0)+1,'Late','','Active','{{}}' FROM initiatives;
                             INSERT INTO initiative_membership(change_id,initiative_id)
                             VALUES('{change_id}','initiative:late');
                             INSERT INTO initiative_members(initiative_id,change_id,depends_json)
                             VALUES('initiative:late','{change_id}','[]');
                             COMMIT;"
                        ))
                        .unwrap();
                }
            }
        }),
    );
    let read = repo.orchestration_read().project_queue(&project).unwrap();
    repo.db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);

    assert_eq!(
        read.iter()
            .filter(|object| object.id == change.id.as_str())
            .count(),
        1,
        "a concurrent membership write must not hide the Change or duplicate its top-level row"
    );
}
