#![cfg(test)]
use super::*;
use sdable_core::work_round::{WorkRoundCardStatus, WorkRoundExecutorWait};
use serde_json::json;

fn project() -> ProjectId {
    ProjectId::from("P".to_owned())
}

fn summary(id: &str, title: &str, stage: &str, stop: bool) -> ChangeCard {
    summary_with_description(id, title, stage, stop, "body")
}

fn summary_with_description(
    id: &str,
    title: &str,
    stage: &str,
    stop: bool,
    description: &str,
) -> ChangeCard {
    ChangeCard {
        initiative: None,
        change: sdable_core::authority::ChangeCardRecord {
            id: id.to_owned().into(),
            project_id: project(),
            title: title.to_owned(),
            stage: serde_json::from_value(json!(stage)).unwrap(),
            revision: u64::from(stop),
            created_at_ms: None,
            stage_entered_at_ms: Some(1000),
            candidate_basis: None,
            review_revision: 0,
            has_description: !description.is_empty(),
            has_current_definition: !description.is_empty(),
        },
        work_round: None,
    }
}

fn batch(items: Vec<ChangeCard>, missing: Vec<&str>) -> ChangeCardBatch {
    ChangeCardBatch {
        items,
        missing: missing
            .into_iter()
            .map(|id| ChangeId::from(id.to_owned()))
            .collect(),
    }
}

fn read(entry: &mut ProjectSummaries, items: Vec<ChangeCard>) -> Vec<BoardSummaryEvent> {
    let ids: Vec<ChangeId> = items.iter().map(|item| item.change.id.clone()).collect();
    let previous = capture_published(entry, &ids);
    compare(entry, &project(), previous, Ok(batch(items, vec![])))
}

#[test]
fn identical_summaries_publish_nothing_and_content_changes_keep_the_query_scope() {
    let mut entry = ProjectSummaries::default();
    let first = read(&mut entry, vec![summary("c1", "Title", "Draft", false)]);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].change_id.as_deref(), Some("c1"));
    assert!(
        first[0].membership,
        "a newly published identity is conservative"
    );
    assert_eq!(first[0].revision, 1);

    assert!(read(&mut entry, vec![summary("c1", "Title", "Draft", false)]).is_empty());

    let retitled = read(&mut entry, vec![summary("c1", "Renamed", "Draft", false)]);
    assert_eq!(retitled.len(), 1);
    assert!(
        !retitled[0].membership && !retitled[0].metadata,
        "a title is card text, not query membership"
    );

    let content = read(&mut entry, vec![summary("c1", "Renamed", "Draft", true)]);
    assert_eq!(content.len(), 1);
    assert!(
        !content[0].membership,
        "operation capability does not move the query"
    );
    assert!(
        !content[0].metadata,
        "capability changes update the card without a count request"
    );

    let moved = read(&mut entry, vec![summary("c1", "Title", "Running", true)]);
    assert_eq!(moved.len(), 1);
    assert!(moved[0].membership, "Stage changes membership and sort");
}

#[test]
fn every_affected_identity_is_published_with_its_own_project_revision() {
    let mut entry = ProjectSummaries::default();
    let events = read(
        &mut entry,
        vec![
            summary("c1", "One", "Draft", false),
            summary("c2", "Two", "Draft", false),
        ],
    );
    assert_eq!(
        events
            .iter()
            .map(|event| (event.change_id.as_deref(), event.revision))
            .collect::<Vec<_>>(),
        vec![(Some("c1"), 1), (Some("c2"), 2)]
    );
    assert!(events.iter().all(|event| event.project_id == "P"));
}

#[test]
fn deletion_keeps_identity_and_an_unreadable_basis_becomes_unresolved() {
    let mut entry = ProjectSummaries::default();
    read(&mut entry, vec![summary("c1", "Title", "Draft", false)]);
    let previous = capture_published(&entry, &[ChangeId::from("c1".to_owned())]);
    let events = compare(
        &mut entry,
        &project(),
        previous,
        Ok(batch(vec![], vec!["c1"])),
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].change_id.as_deref(), Some("c1"));
    assert!(events[0].removed && events[0].membership);

    let previous = capture_published(&entry, &[]);
    let gap = compare(&mut entry, &project(), previous, Err(()));
    assert_eq!(gap.len(), 1);
    assert!(gap[0].unresolved);
    assert_eq!(gap[0].change_id, None);
}

#[test]
fn description_presence_changes_the_draft_operation_ability() {
    let mut entry = ProjectSummaries::default();
    read(
        &mut entry,
        vec![summary_with_description("c1", "Title", "Draft", false, "")],
    );

    let described = read(
        &mut entry,
        vec![summary_with_description(
            "c1", "Title", "Draft", false, "body",
        )],
    );
    assert_eq!(described.len(), 1);
    assert!(
        !described[0].membership && !described[0].metadata,
        "the Draft Start affordance changes without moving the query"
    );

    assert!(
        read(
            &mut entry,
            vec![summary_with_description(
                "c1", "Title", "Draft", false, "body"
            )]
        )
        .is_empty()
    );
}

#[test]
fn a_baseline_written_during_the_read_does_not_suppress_the_change() {
    let mut entry = ProjectSummaries::default();
    read(&mut entry, vec![summary("c1", "Title", "Draft", false)]);
    let previous = capture_published(&entry, &[ChangeId::from("c1".to_owned())]);

    let renamed = summary("c1", "Renamed", "Draft", false);
    entry
        .baseline
        .insert("c1".to_owned(), published_summary(&renamed));

    let events = compare(
        &mut entry,
        &project(),
        previous,
        Ok(batch(vec![renamed], vec![])),
    );
    assert_eq!(
        events.len(),
        1,
        "the captured pre-read baseline decides the change"
    );
    assert!(!events[0].membership);
}

#[test]
fn membership_events_carry_the_committed_summary_for_window_decisions() {
    let mut entry = ProjectSummaries::default();
    let events = read(&mut entry, vec![summary("c1", "Title", "Draft", false)]);
    assert!(
        events[0].membership,
        "the first publication is conservative"
    );
    assert_eq!(
        events[0]
            .summary
            .as_ref()
            .map(|item| item.change.title.as_str()),
        Some("Title"),
        "the consumer decides its own window from the committed identity"
    );
}

#[test]
fn a_rail_page_seed_makes_later_definition_and_title_writes_incremental() {
    let publisher = BoardSummaryPublisher::default();
    let page_item = summary("c1", "Title", "Running", false);
    publisher.seed(&project(), std::slice::from_ref(&page_item));
    let mut projects = publisher.projects.lock().unwrap();
    let entry = projects.get_mut("P").unwrap();

    let previous = capture_published(entry, &[page_item.change.id.clone()]);
    let mut written = page_item.clone();
    written.change.revision = 2;
    written.change.has_description = true;
    let events = compare(
        entry,
        &project(),
        previous,
        Ok(batch(vec![written.clone()], vec![])),
    );
    assert_eq!(events.len(), 1);
    assert!(
        !events[0].membership,
        "a rail page read establishes its identities before a later write"
    );
    assert_eq!(events[0].summary.as_ref().unwrap().change.revision, 2);

    let previous = capture_published(entry, &[written.change.id.clone()]);
    let mut renamed = summary("c1", "Renamed", "Running", false);
    renamed.change.revision = 3;
    let events = compare(
        entry,
        &project(),
        previous,
        Ok(batch(vec![renamed], vec![])),
    );
    assert_eq!(events.len(), 1);
    assert!(!events[0].membership);
    assert_eq!(events[0].summary.as_ref().unwrap().change.title, "Renamed");
}

#[test]
fn query_reads_fill_missing_identities_without_overwriting_published_values() {
    let mut entry = ProjectSummaries::default();
    let first = summary("c1", "First", "Draft", false);
    assert!(seed_baseline(&mut entry, std::slice::from_ref(&first)));

    let later = summary("c1", "Later", "Draft", false);
    assert!(
        !seed_baseline(&mut entry, std::slice::from_ref(&later)),
        "a later read never overwrites the published baseline"
    );
    assert_eq!(
        entry.baseline["c1"],
        published_summary(&first),
        "the comparison still sees the last published value"
    );

    let second_page = summary("c2", "Second", "Running", true);
    assert!(seed_baseline(
        &mut entry,
        std::slice::from_ref(&second_page)
    ));
    assert_eq!(
        entry.baseline["c2"],
        published_summary(&second_page),
        "a page outside the first snapshot fills its missing identity"
    );
}

#[test]
fn an_unchanged_summary_outside_the_first_page_publishes_nothing() {
    let mut entry = ProjectSummaries::default();
    seed_baseline(&mut entry, &[summary("c1", "First", "Draft", false)]);
    let second_page = summary("c2", "Second", "Running", true);
    seed_baseline(&mut entry, std::slice::from_ref(&second_page));

    let id = ChangeId::from("c2".to_owned());
    let previous = capture_published(&entry, std::slice::from_ref(&id));
    let events = compare(
        &mut entry,
        &project(),
        previous,
        Ok(batch(
            vec![summary("c2", "Second", "Running", true)],
            vec![],
        )),
    );
    assert!(
        events.is_empty(),
        "an internal change outside the first page is not a membership update"
    );
}

#[test]
fn work_round_changes_publish_independently_of_the_material_revision() {
    let status = WorkRoundCardStatus {
        playing: true,
        working: true,
        awaiting_human: false,
        executor_wait: None,
        pending_blockers: None,
    };
    let published = serde_json::to_value(&status).unwrap();
    assert_eq!(
        published,
        json!({"playing": true, "working": true, "awaitingHuman": false, "pendingBlockers": null})
    );

    let mut entry = ProjectSummaries::default();
    let item = summary("c1", "Title", "Running", true);
    assert_eq!(read(&mut entry, vec![item.clone()]).len(), 1);
    assert!(
        read(&mut entry, vec![item.clone()]).is_empty(),
        "an unchanged summary publishes nothing"
    );

    let active = WorkRoundCardObservation {
        change_revision: item.change.revision,
        status: status.clone(),
    };
    let first =
        compare_work_round(&mut entry, &project(), &item.change.id, active.clone()).unwrap();
    assert!(!first.membership && !first.metadata && first.summary.is_none());
    assert_eq!(first.work_round, Some(active.clone()));
    assert!(compare_work_round(&mut entry, &project(), &item.change.id, active.clone()).is_none());

    let changed = WorkRoundCardObservation {
        status: WorkRoundCardStatus {
            working: false,
            ..status
        },
        ..active
    };
    let next =
        compare_work_round(&mut entry, &project(), &item.change.id, changed.clone()).unwrap();
    assert_eq!(next.work_round, Some(changed.clone()));
    let mut waiting = changed.clone();
    waiting.status.executor_wait = Some(WorkRoundExecutorWait::NeedsAction);
    let event =
        compare_work_round(&mut entry, &project(), &item.change.id, waiting.clone()).unwrap();
    assert_eq!(event.work_round, Some(waiting.clone()));
    assert_eq!(
        serde_json::to_value(&waiting.status).unwrap()["executorWait"],
        "needsAction"
    );
    assert!(compare_work_round(&mut entry, &project(), &item.change.id, waiting).is_none());
    assert!(compare_work_round(&mut entry, &project(), &item.change.id, changed).is_some());
    assert!(
        read(&mut entry, vec![item]).is_empty(),
        "a summary read does not re-publish the independently observed round"
    );
}

#[test]
fn work_round_activity_emits_only_a_typed_status_patch() {
    let mut entry = ProjectSummaries::default();
    let change = ChangeId::from("c1".to_owned());
    let mut item = summary("c1", "Title", "Running", false);
    let idle = WorkRoundCardStatus {
        playing: true,
        working: false,
        awaiting_human: false,
        executor_wait: None,
        pending_blockers: None,
    };
    item.work_round = Some(idle.clone());
    let idle = WorkRoundCardObservation {
        change_revision: 0,
        status: idle,
    };
    let active = WorkRoundCardObservation {
        status: WorkRoundCardStatus {
            working: true,
            ..idle.status.clone()
        },
        ..idle.clone()
    };

    let first = compare_work_round(&mut entry, &project(), &change, active.clone()).unwrap();
    assert!(!first.membership && !first.total && !first.metadata);
    assert_eq!(first.change_id.as_deref(), Some("c1"));
    assert!(first.summary.is_none());
    assert_eq!(first.work_round, Some(active.clone()));
    assert!(capture_published(&entry, &[change.clone()]).is_empty());
    assert!(seed_baseline(&mut entry, &[item.clone()]));
    assert!(compare_work_round(&mut entry, &project(), &change, active.clone()).is_none());

    let next = compare_work_round(&mut entry, &project(), &change, idle.clone()).unwrap();
    assert_eq!(next.revision, first.revision + 1);
    assert_eq!(next.work_round, Some(idle.clone()));
    assert!(next.summary.is_none());
    assert!(compare_work_round(&mut entry, &project(), &change, idle.clone()).is_none());
    assert!(read(&mut entry, vec![item]).is_empty());

    let moved = read(&mut entry, vec![summary("c1", "Title", "Done", true)]);
    assert!(moved[0].membership);
    assert!(
        compare_work_round(&mut entry, &project(), &change, idle.clone()).is_none(),
        "an identical observation publishes nothing"
    );
    assert!(
        compare_work_round(
            &mut entry,
            &project(),
            &change,
            WorkRoundCardObservation {
                change_revision: 1,
                ..active
            }
        )
        .is_some(),
        "a new observation is ordered by its own source, not the material revision"
    );
}

#[test]
fn a_newer_query_seed_does_not_hide_the_first_activity_publication() {
    let mut entry = ProjectSummaries::default();
    let mut fresh = summary("c1", "Title", "Running", true);
    let status = WorkRoundCardStatus {
        playing: true,
        working: true,
        awaiting_human: false,
        executor_wait: None,
        pending_blockers: None,
    };
    fresh.work_round = Some(status.clone());
    assert!(seed_baseline(&mut entry, &[fresh.clone()]));
    let active = WorkRoundCardObservation {
        change_revision: 0,
        status,
    };
    assert!(compare_work_round(&mut entry, &project(), &fresh.change.id, active.clone()).is_some());
    assert!(compare_work_round(&mut entry, &project(), &fresh.change.id, active.clone()).is_none());
}

#[test]
fn an_older_material_read_does_not_restore_an_older_change_revision() {
    let mut entry = ProjectSummaries::default();
    let mut old = summary("c1", "Old", "Running", false);
    old.change.revision = 7;
    seed_baseline(&mut entry, &[old.clone()]);
    let change = old.change.id.clone();
    let previous = capture_published(&entry, &[change]);
    let mut new = old.clone();
    new.change.title = "New".into();
    new.change.revision = 8;
    assert_eq!(read(&mut entry, vec![new]).len(), 1);
    assert!(
        compare(
            &mut entry,
            &project(),
            previous,
            Ok(batch(vec![old], vec![]))
        )
        .is_empty()
    );
    assert_eq!(entry.baseline["c1"].change.as_ref().unwrap().revision, 8);
}

#[test]
fn activity_and_material_publications_keep_the_same_project_order_until_emission() {
    use std::{sync::mpsc, time::Duration};

    let (events, observed) = mpsc::channel();
    let (sampled, started) = mpsc::channel();
    let (release, can_emit) = mpsc::channel();
    let typed_events = events.clone();
    let earlier = std::thread::spawn(move || {
        let order = crate::control_plane::change::order_state(&project());
        let _ordered = lock_summary_order(&order);
        sampled.send(()).unwrap();
        can_emit.recv_timeout(Duration::from_secs(2)).unwrap();
        typed_events.send("activity").unwrap();
    });
    started.recv_timeout(Duration::from_secs(2)).unwrap();
    let later = std::thread::spawn(move || {
        let order = crate::control_plane::change::order_state(&project());
        let _ordered = lock_summary_order(&order);
        events.send("material").unwrap();
    });
    release.send(()).unwrap();
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(2)).unwrap(),
        "activity"
    );
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(2)).unwrap(),
        "material"
    );
    earlier.join().unwrap();
    later.join().unwrap();
}
