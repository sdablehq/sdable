#![cfg(test)]
use super::*;
use crate::{
    authority::{CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
};
pub(super) fn repository() -> (tempfile::TempDir, AuthorityRepository, ProjectId) {
    let dir = tempfile::tempdir().unwrap();
    let p = ProjectId::from("orchestration-test".to_owned());
    let repo = AuthorityRepository::create_project(&dir.path().join("project.sqlite"), &p).unwrap();
    (dir, repo, p)
}
pub(super) fn draft(
    repo: &mut AuthorityRepository,
    p: &ProjectId,
    id: &str,
) -> crate::authority::ChangeRecord {
    let change = unqualified_draft(repo, p, id);
    qualify(repo, p, &change)
}
pub(super) fn unqualified_draft(
    repo: &mut AuthorityRepository,
    p: &ProjectId,
    id: &str,
) -> crate::authority::ChangeRecord {
    repo.create_change(
        p,
        CommandId::from(id.to_owned()),
        CreateChangeInput {
            title: id.into(),
            description: "saved content".into(),
            ..Default::default()
        },
    )
    .unwrap()
}
pub(super) fn qualify(
    repo: &mut AuthorityRepository,
    p: &ProjectId,
    change: &crate::authority::ChangeRecord,
) -> crate::authority::ChangeRecord {
    let documents = crate::authority::DefinitionDocuments {
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: format!("{} proposal", change.title),
        design: format!("{} design", change.title),
        specs: Vec::new(),
        tasks: format!("{} tasks", change.title),
    };
    let fingerprint = crate::authority::definition_documents_fingerprint(&documents);
    repo.record_definition(
        p,
        &change.id,
        CommandId::from(format!("definition:{}", change.id.as_str())),
        change.revision,
        "main".into(),
        "head".into(),
        fingerprint,
        documents,
        Vec::new(),
        Vec::new(),
    )
    .unwrap()
}
pub(super) fn enable(repo: &mut AuthorityRepository, p: &ProjectId) {
    let s = repo.orchestration_read().orchestration_snapshot(p).unwrap();
    repo.orchestration()
        .play_orchestration(
            p,
            s.configuration.revision,
            Delegation {
                id: format!("explicit-human-play:{}", s.configuration.revision),
                policy: POLICY.into(),
                granted_at_ms: 123,
            },
        )
        .unwrap();
}
#[test]
fn prepared_marker_waits_for_a_current_definition_then_rejoins_without_rewriting() {
    let (_dir, mut repo, p) = repository();
    let change = unqualified_draft(&mut repo, &p, "waits-for-plan");
    let marker = repo
        .set_change_prepared(&p, &change.id, 0, true, "mark-before-plan")
        .unwrap();
    let card_marker = PreparedCardMarker {
        change_id: marker.change_id.clone(),
        marked: marker.marked,
        revision: marker.revision,
    };
    enable(&mut repo, &p);
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "skipped", |_| panic!("unqualified Draft"))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        0
    );
    assert_eq!(
        repo.orchestration_read()
            .prepared_markers(std::slice::from_ref(&change.id))
            .unwrap(),
        vec![card_marker.clone()]
    );

    let qualified = qualify(&mut repo, &p, &change);
    let admitted = repo
        .orchestration()
        .admit_next_prepared(&p, "start-after-plan", |candidate| {
            Ok(serde_json::json!({"revision":candidate.revision,"commit":"exact"}))
        })
        .unwrap()
        .unwrap();
    assert_eq!(admitted.change(), &qualified.id);
    assert_eq!(
        repo.orchestration_read()
            .prepared_markers(std::slice::from_ref(&change.id))
            .unwrap(),
        vec![card_marker]
    );
}

#[test]
fn admission_revalidates_the_current_definition_even_when_selection_still_matches() {
    let (_dir, mut repo, p) = repository();
    let change = draft(&mut repo, &p, "definition-tamper");
    repo.set_change_prepared(&p, &change.id, 0, true, "mark")
        .unwrap();
    enable(&mut repo, &p);
    let candidate = repo
        .orchestration_read()
        .next_prepared_candidate(&p)
        .unwrap()
        .unwrap();
    repo.db
        .execute(
            "UPDATE change_definitions SET documents_json=?1 WHERE change_id=?2",
            (
                serde_json::json!({
                    "proposal": "tampered",
                    "design": "tampered",
                    "specs": [],
                    "tasks": "tampered"
                })
                .to_string(),
                change.id.as_str(),
            ),
        )
        .unwrap();
    assert!(
        repo.orchestration()
            .admit_next_prepared_with_basis(
                &p,
                "stale-candidate",
                &candidate,
                serde_json::json!({}),
            )
            .is_err()
    );
}

#[test]
fn marker_is_independent_cas_and_does_not_change_definition() {
    let (_dir, mut repo, p) = repository();
    let change = draft(&mut repo, &p, "one");
    assert!(
        repo.orchestration_read()
            .prepared_markers(std::slice::from_ref(&change.id))
            .unwrap()
            .is_empty()
    );
    let mark = repo
        .set_change_prepared(&p, &change.id, 0, true, "mark")
        .unwrap();
    assert_eq!(repo.change(&p, &change.id).unwrap(), change);
    assert_eq!(
        repo.set_change_prepared(&p, &change.id, 0, true, "mark")
            .unwrap(),
        mark
    );
    assert!(
        repo.set_change_prepared(&p, &change.id, 0, false, "stale")
            .is_err()
    );
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "start", |_| Ok(serde_json::json!({})))
            .unwrap()
            .is_none()
    );
    enable(&mut repo, &p);
    let op = repo
        .orchestration()
        .admit_next_prepared(&p, "start", |c| {
            Ok(serde_json::json!({"revision":c.revision,"commit":"exact"}))
        })
        .unwrap()
        .unwrap();
    assert_eq!(op.change(), &change.id);
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        1
    );
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "duplicate", |_| panic!("already consumed mark"))
            .unwrap()
            .is_none()
    );
}
#[test]
fn unknown_keeps_capacity_restart_pauses_and_handover_cannot_revive_marker() {
    let (dir, mut repo, p) = repository();
    let c = draft(&mut repo, &p, "unknown");
    repo.set_change_prepared(&p, &c.id, 0, true, "mark")
        .unwrap();
    enable(&mut repo, &p);
    repo.orchestration()
        .admit_next_prepared(&p, "start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(
            &p,
            "start",
            OperationState::Unknown,
            Some(serde_json::json!({"timeout":true})),
        )
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "start", Some("human".into()), None, false)
        .unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        1
    );
    repo.orchestration()
        .pause_orchestration(&p, "restart")
        .unwrap();
    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p).unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert!(s.configuration.paused);
    assert_eq!(s.work_count(), 1);
    repo.orchestration()
        .handover_orchestration(&p, &c.id)
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&p, "start", OperationState::Failed, None)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "start", None, None, false)
        .unwrap();
    enable(&mut repo, &p);
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "new", |_| panic!("old mark must stay consumed"))
            .unwrap()
            .is_none()
    );
}
#[test]
fn two_full_groups_keep_backpressure_and_capacity_rejects_shrink() {
    let (_dir, mut repo, p) = repository();
    let a = draft(&mut repo, &p, "a");
    let b = draft(&mut repo, &p, "b");
    let c = draft(&mut repo, &p, "c");
    for (i, d) in [&a, &b, &c].iter().enumerate() {
        repo.set_change_prepared(&p, &d.id, 0, true, &format!("mark{i}"))
            .unwrap();
    }
    repo.orchestration()
        .configure_orchestration(&p, 0, 2, 1)
        .unwrap();
    enable(&mut repo, &p);
    repo.orchestration()
        .admit_next_prepared(&p, "a-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&p, "a-start", OperationState::Succeeded, None)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "a-start", Some("human".into()), None, false)
        .unwrap();
    repo.orchestration()
        .admit_next_prepared(&p, "b-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .admit_next_prepared(&p, "c-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&p, "b-start", OperationState::Succeeded, None)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "b-start", Some("human".into()), None, false)
        .unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert!(s.backpressure);
    assert!(
        repo.orchestration()
            .configure_orchestration(&p, s.configuration.revision, 1, 1)
            .is_err()
    );
}
#[test]
fn draft_openspec_blocked_settlement_refills_only_if_blocked_capacity_allows() {
    for blocked_limit in [0, 1] {
        let (_dir, mut repo, project) = repository();
        let first = draft(&mut repo, &project, "needs-definition-revision");
        let next = draft(&mut repo, &project, "next-draft");
        repo.set_change_prepared(&project, &first.id, 0, true, "first")
            .unwrap();
        repo.orchestration()
            .configure_orchestration(&project, 0, 1, blocked_limit)
            .unwrap();
        enable(&mut repo, &project);
        repo.orchestration()
            .admit_next_prepared(&project, "start-first", |_| Ok(serde_json::json!({})))
            .unwrap()
            .unwrap();
        repo.set_change_prepared(&project, &next.id, 0, true, "next")
            .unwrap();
        assert!(
            repo.orchestration()
                .admit_next_prepared(&project, "early", |_| panic!("work full"))
                .unwrap()
                .is_none()
        );

        let report = serde_json::json!({"components":[],"checks":[{"id":crate::action::startup::DRAFT_OPENSPEC_CHECK,
        "title":"OpenSpec","state":{"status":"settled","conclusion":{"kind":"blocked","reason":{
            "code":"definitionNeedsRevision","message":"Preserve existing scenarios","details":[]
        }}}}]});
        repo.orchestration()
            .settle_orchestration_operation(
                &project,
                "start-first",
                OperationState::Failed,
                Some(report.clone()),
            )
            .unwrap();
        let snapshot = repo
            .orchestration_read()
            .orchestration_snapshot(&project)
            .unwrap();
        assert_eq!(snapshot.blocked_count(), blocked_limit as usize);
        assert_eq!(snapshot.work_count(), 1 - blocked_limit as usize);
        assert_eq!(
            snapshot
                .operations
                .iter()
                .find(|request| request.id == "start-first")
                .unwrap()
                .result
                .as_ref(),
            Some(&report)
        );
        assert_eq!(repo.change(&project, &first.id).unwrap(), first);
        let admission = repo
            .orchestration()
            .admit_next_prepared(&project, "refill", |_| Ok(serde_json::json!({})))
            .unwrap();
        assert_eq!(
            admission.as_ref().map(|op| op.change()),
            (blocked_limit == 1).then_some(&next.id)
        );
        if blocked_limit == 0 {
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&project)
                .unwrap();
            assert!(!snapshot.can_observe_prepared_draft());
            repo.orchestration()
                .configure_orchestration(&project, snapshot.configuration.revision, 1, 1)
                .unwrap();
            let snapshot = repo
                .orchestration_read()
                .orchestration_snapshot(&project)
                .unwrap();
            assert_eq!(snapshot.work_count(), 1);
            assert!(snapshot.can_observe_prepared_draft());
            let candidate = repo
                .orchestration_read()
                .next_prepared_candidate(&project)
                .unwrap()
                .unwrap();
            assert_eq!(candidate.id, next.id);
            let resumed = repo
                .orchestration()
                .admit_next_prepared_with_basis(
                    &project,
                    "refill-after-configure",
                    &candidate,
                    serde_json::json!({}),
                )
                .unwrap()
                .unwrap();
            assert_eq!(resumed.change(), &next.id);
        }
    }
}

#[test]
fn marker_write_failure_rolls_back_and_running_race_rejects_late_checkbox() {
    let (_dir, mut repo, p) = repository();
    let c = draft(&mut repo, &p, "marker-race");
    repo.set_change_prepared(&p, &c.id, 0, true, "mark")
        .unwrap();
    crate::project_storage::service::configure_test_writer(&repo.db, "CREATE TEMP TRIGGER fail_prepared BEFORE UPDATE ON change_prepared BEGIN SELECT RAISE(ABORT,'injected marker write failure'); END;").unwrap();
    assert!(
        repo.set_change_prepared(&p, &c.id, 1, false, "failed-unmark")
            .is_err()
    );
    assert!(
        repo.orchestration_read()
            .prepared_markers(std::slice::from_ref(&c.id))
            .unwrap()[0]
            .marked
    );
    crate::project_storage::service::configure_test_writer(&repo.db, "DROP TRIGGER fail_prepared;")
        .unwrap();
    let command = CommandId::from("start-race".to_owned());
    let mut tx = repo
        .begin_change(&p, &c.id, &[command.clone()], &[])
        .unwrap();
    let running = tx
        .begin_running_with_basis(
            &p,
            &c.id,
            command,
            c.revision,
            "attempt:race".to_owned().into(),
            c.workspace.id.clone().unwrap(),
            "main".into(),
            "exact-head".into(),
            "semantic".into(),
            vec![],
        )
        .unwrap();
    tx.commit().unwrap();
    assert!(
        repo.set_change_prepared(&p, &c.id, 1, false, "late-unmark")
            .is_err()
    );
    assert_eq!(repo.change(&p, &c.id).unwrap(), running);
    assert!(
        repo.orchestration_read()
            .prepared_markers(std::slice::from_ref(&c.id))
            .unwrap()[0]
            .marked
    );
}
#[test]
fn all_project_candidates_sort_real_time_before_unknown_and_zero_blocked_capacity_stops_pulling() {
    let (_dir, mut repo, p) = repository();
    let later = draft(&mut repo, &p, "later");
    let earlier = draft(&mut repo, &p, "earlier");
    let unknown = draft(&mut repo, &p, "unknown-time");
    for (c, time, mark) in [
        (&later, Some(200), "later-mark"),
        (&earlier, Some(100), "earlier-mark"),
        (&unknown, None, "unknown-mark"),
    ] {
        repo.db
            .execute(
                "UPDATE changes SET created_at_ms=?1 WHERE id=?2",
                (time, c.id.as_str()),
            )
            .unwrap();
        repo.set_change_prepared(&p, &c.id, 0, true, mark).unwrap();
    }
    repo.orchestration()
        .configure_orchestration(&p, 0, 2, 0)
        .unwrap();
    enable(&mut repo, &p);
    let selected = repo
        .orchestration()
        .admit_next_prepared(&p, "earliest", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(selected.change(), &earlier.id);
    repo.orchestration()
        .settle_orchestration_operation(&p, "earliest", OperationState::Succeeded, None)
        .unwrap();
    repo.orchestration()
        .update_orchestration_subscription(&p, "earliest", Some("human".into()), None, false)
        .unwrap();
    let s = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!((s.work_count(), s.blocked_count()), (1, 0));
    assert!(s.backpressure);
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "no-pull", |_| panic!(
                "backpressure must stop new selection"
            ))
            .unwrap()
            .is_none()
    );
    repo.orchestration()
        .update_orchestration_subscription(&p, "earliest", None, Some("done".into()), false)
        .unwrap();
    let selected = repo
        .orchestration()
        .admit_next_prepared(&p, "later-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(selected.change(), &later.id);
}
#[test]
fn concurrent_project_wakeups_reserve_only_one_available_slot() {
    let (dir, mut repo, p) = repository();
    for id in ["one", "two"] {
        let c = draft(&mut repo, &p, id);
        repo.set_change_prepared(&p, &c.id, 0, true, &format!("mark-{id}"))
            .unwrap();
    }
    repo.orchestration()
        .configure_orchestration(&p, 0, 1, 0)
        .unwrap();
    enable(&mut repo, &p);
    drop(repo);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut joins = Vec::new();
    for n in 0..2 {
        let path = dir.path().join("project.sqlite");
        let p = p.clone();
        let barrier = barrier.clone();
        joins.push(std::thread::spawn(move || {
            let mut repo = AuthorityRepository::open_project(&path, &p).unwrap();
            barrier.wait();
            repo.orchestration()
                .admit_next_prepared(&p, &format!("wake-{n}"), |_| Ok(serde_json::json!({})))
                .unwrap()
                .is_some()
        }));
    }
    let selected = joins
        .into_iter()
        .map(|j| usize::from(j.join().unwrap()))
        .sum::<usize>();
    assert_eq!(selected, 1);
    let repo = AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &p).unwrap();
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        1
    );
}
#[test]
fn whitespace_only_draft_never_consumes_a_slot_ahead_of_saved_content() {
    let (_dir, mut repo, p) = repository();
    let blank = repo
        .create_change(
            &p,
            CommandId::from("blank".to_owned()),
            CreateChangeInput {
                title: "blank".into(),
                description: "\n\t\u{3000}".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let ready = draft(&mut repo, &p, "nonempty");
    for (c, time, id) in [(&blank, 1, "blank-marker"), (&ready, 2, "ready-marker")] {
        repo.db
            .execute(
                "UPDATE changes SET created_at_ms=?1 WHERE id=?2",
                (time, c.id.as_str()),
            )
            .unwrap();
        repo.set_change_prepared(&p, &c.id, 0, true, id).unwrap();
    }
    enable(&mut repo, &p);
    let selected = repo
        .orchestration()
        .admit_next_prepared(&p, "actual-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(selected.change(), &ready.id);
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        1
    );
}

#[test]
fn qualification_retains_original_causes_and_unchanged_observation_makes_no_progress() {
    use crate::acceptance::{AcceptPreflight, AcceptPreflightBlocker, AcceptPreflightOperation};
    let (_dir, mut repo, p) = repository();
    let c = draft(&mut repo, &p, "qualification");
    repo.set_change_prepared(&p, &c.id, 0, true, "mark")
        .unwrap();
    enable(&mut repo, &p);
    repo.orchestration()
        .admit_next_prepared(&p, "start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&p, "start", OperationState::Succeeded, None)
        .unwrap();
    let mut facts = AcceptPreflight {
        final_commit_message: None,
        project_id: p.clone(),
        change_id: c.id.clone(),
        revision: c.revision,
        operation: AcceptPreflightOperation::Accept,
        acceptance_basis: None,
        checks: vec![],
        eligible: false,
        blockers: vec![AcceptPreflightBlocker::WriterBusy],
        attempt_id: None,
        candidate_basis: None,
        destination_ref: Some("main".into()),
        destination_observation: None,
        worktree_observation: None,
        openspec: crate::openspec::OpenSpecRuntimeStatus {
            node: crate::node_runtime::NodeRuntimeStatus {
                available: false,
                supported: false,
                command: None,
                version: None,
                minimum_version: "22.20.0".into(),
                source: None,
                npm: None,
            },
            execution_basis: None,
            node_candidates: vec![],
            node_selection: "unavailable".into(),
            cli_available: false,
            cli_path: None,
            cli_version: None,
        },
        openspec_validation: None,
        writer_holder: Some("original-writer".into()),
        basis_changes: None,
    };
    assert!(
        repo.orchestration()
            .record_orchestration_preflight(&p, "start", facts.clone())
            .unwrap()
    );
    let observed = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(observed.work_count(), 1);
    assert_eq!(
        observed.subscriptions[0].acceptance_wait,
        Some(facts.clone())
    );
    assert!(
        !repo
            .orchestration()
            .record_orchestration_preflight(&p, "start", facts.clone())
            .unwrap()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .configuration
            .revision,
        observed.configuration.revision
    );
    facts.blockers = vec![AcceptPreflightBlocker::DestinationDirty];
    assert!(
        repo.orchestration()
            .record_orchestration_preflight(&p, "start", facts.clone())
            .unwrap()
    );
    let observed = repo
        .orchestration_read()
        .orchestration_snapshot(&p)
        .unwrap();
    assert_eq!(observed.blocked_count(), 1);
    assert_eq!(observed.subscriptions[0].acceptance_wait, Some(facts));
    assert!(
        !repo
            .orchestration()
            .update_orchestration_subscription(
                &p,
                "start",
                Some("acceptanceBlocked".into()),
                None,
                false
            )
            .unwrap()
    );
    repo.orchestration()
        .handover_orchestration(&p, &c.id)
        .unwrap();
    assert!(
        repo.orchestration()
            .update_orchestration_subscription(&p, "start", None, None, false)
            .unwrap()
    );
    assert!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .subscriptions
            .is_empty()
    );
}

#[test]
fn handover_waits_for_original_operation_but_never_counts_later_manual_work() {
    let (_dir, mut repo, p) = repository();
    let c = draft(&mut repo, &p, "manual-ownership");
    repo.set_change_prepared(&p, &c.id, 0, true, "mark")
        .unwrap();
    enable(&mut repo, &p);
    repo.orchestration()
        .admit_next_prepared(&p, "original-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&p, &c.id)
        .unwrap();
    assert!(
        !repo
            .orchestration()
            .update_orchestration_subscription(&p, "original-start", None, None, true)
            .unwrap()
    );
    assert_eq!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .work_count(),
        0,
        "a handed-over subscription no longer occupies a managed work slot"
    );
    repo.orchestration()
        .settle_orchestration_operation(&p, "original-start", OperationState::Succeeded, None)
        .unwrap();
    assert!(
        repo.orchestration()
            .update_orchestration_subscription(&p, "original-start", None, None, true)
            .unwrap()
    );
    assert!(
        repo.orchestration_read()
            .orchestration_snapshot(&p)
            .unwrap()
            .subscriptions
            .is_empty()
    );
    assert_eq!(repo.change(&p, &c.id).unwrap(), c);
    assert!(
        repo.orchestration()
            .admit_next_prepared(&p, "late-notification", |_| Ok(serde_json::json!({})))
            .unwrap()
            .is_none()
    );
}

#[test]
fn card_markers_read_only_their_requested_ids_and_owner_tables() {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    use std::cell::RefCell;

    thread_local! {
        static STATEMENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    let (_directory, mut repo, project) = repository();
    let prepared = draft(&mut repo, &project, "prepared");
    repo.set_change_prepared(&project, &prepared.id, 0, true, "mark")
        .unwrap();
    let mut insert = |name: &str, done: bool, kind: &str| {
        let item = draft(&mut repo, &project, name);
        if done {
            repo.db
                .execute(
                    "UPDATE changes SET stage='Done' WHERE id=?1",
                    [item.id.as_str()],
                )
                .unwrap();
        }
        let basis = serde_json::json!({"executionSource":{"kind":kind}});
        repo.db
            .execute(
                "INSERT INTO change_accept_progress
              (change_id,revision,command_id,failed,done,presented_basis_json,steps_json)
              VALUES(?1,?2,?3,0,?4,?5,'[]')",
                rusqlite::params![
                    item.id.as_str(),
                    i64::try_from(item.revision).unwrap(),
                    name,
                    done,
                    basis.to_string()
                ],
            )
            .unwrap();
        item.id
    };
    let managed = insert("managed-completed", true, "delegated");
    let human = insert("human-completed", true, "human");
    let pending = insert("managed-pending", false, "delegated");
    let _unrelated = insert("unrelated", true, "delegated");

    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                STATEMENTS.with(|slot| slot.borrow_mut().push(statement.sql().into_owned()));
            }
        }),
    );
    let read = repo.orchestration_read();
    assert!(read.prepared_markers(&[]).unwrap().is_empty());
    assert_eq!(
        read.merged_markers(&[managed.clone(), human, pending])
            .unwrap(),
        vec![MergedMarker {
            change_id: managed,
            command_id: "managed-completed".into()
        }]
    );
    assert_eq!(
        read.prepared_markers(&[prepared.id.clone()]).unwrap(),
        vec![PreparedCardMarker {
            change_id: prepared.id,
            marked: true,
            revision: 1
        }]
    );
    repo.db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);

    let statements = STATEMENTS.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    eprintln!("Managed card marker SELECTs: {statements:?}");
    assert_eq!(statements.len(), 2);
    assert!(statements[0].contains("FROM change_accept_progress"));
    assert!(statements[1].contains("FROM change_prepared"));
    assert!(
        statements
            .iter()
            .all(|statement| !statement.contains("JOIN"))
    );
}

#[test]
fn candidate_reads_filter_by_scope_and_use_one_select_each() {
    use rusqlite::trace::{TraceEvent, TraceEventCodes};
    use std::cell::RefCell;

    thread_local! {
        static STATEMENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    let (_directory, mut repo, project) = repository();
    let blank = draft(&mut repo, &project, "blank");
    let consumed = draft(&mut repo, &project, "consumed");
    let prepared = draft(&mut repo, &project, "prepared");
    let later = draft(&mut repo, &project, "later");
    let _unmarked = draft(&mut repo, &project, "unmarked");
    for change in [&blank, &consumed, &prepared, &later] {
        repo.set_change_prepared(
            &project,
            &change.id,
            0,
            true,
            &format!("mark:{}", change.title),
        )
        .unwrap();
    }
    repo.db
        .execute(
            "UPDATE changes SET description=?1,created_at_ms=0 WHERE id=?2",
            ("\t\u{00a0}\u{3000}\n", blank.id.as_str()),
        )
        .unwrap();
    for (change, time) in [(&consumed, 1), (&prepared, 2), (&later, 3)] {
        repo.db
            .execute(
                "UPDATE changes SET created_at_ms=?1 WHERE id=?2",
                (time, change.id.as_str()),
            )
            .unwrap();
    }
    enable(&mut repo, &project);
    let admitted = repo
        .orchestration()
        .admit_next_prepared(&project, "consumed-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(admitted.change(), &consumed.id);

    let ready = draft(&mut repo, &project, "ready");
    let active = draft(&mut repo, &project, "active");
    let handed_over = draft(&mut repo, &project, "handed-over");
    let done = draft(&mut repo, &project, "done");
    let cancelled = draft(&mut repo, &project, "cancelled");
    for (change, stage) in [
        (&ready, "Ready"),
        (&active, "Running"),
        (&handed_over, "Running"),
        (&done, "Done"),
        (&cancelled, "Cancelled"),
    ] {
        repo.db
            .execute(
                "UPDATE changes SET stage=?1 WHERE id=?2",
                (stage, change.id.as_str()),
            )
            .unwrap();
    }
    repo.orchestration()
        .adopt_orchestration_change(&project, &handed_over.id, "handed-over", 4)
        .unwrap();
    repo.orchestration()
        .handover_orchestration(&project, &handed_over.id)
        .unwrap();
    repo.orchestration()
        .adopt_orchestration_change(&project, &active.id, "active", 5)
        .unwrap();

    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                STATEMENTS.with(|slot| slot.borrow_mut().push(statement.sql().into_owned()));
            }
        }),
    );
    let reader = repo.orchestration_read();
    assert_eq!(
        reader
            .next_prepared_candidate(&project)
            .unwrap()
            .unwrap()
            .id,
        prepared.id,
    );
    assert_eq!(
        reader
            .adoption_candidates(&project)
            .unwrap()
            .into_iter()
            .map(|candidate| candidate.id)
            .collect::<Vec<_>>(),
        vec![handed_over.id, ready.id],
    );
    let summary = reader.orchestration_summary(&project).unwrap();
    repo.db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);

    let snapshot = reader.orchestration_snapshot(&project).unwrap();
    assert_eq!(summary.configuration, snapshot.configuration);
    assert_eq!(summary.backpressure, snapshot.backpressure);
    assert_eq!(summary.human_start_count, snapshot.human_start_count());
    assert_eq!(summary.tasks.len(), snapshot.subscriptions.len());
    for (task, subscription) in summary.tasks.iter().zip(&snapshot.subscriptions) {
        assert_eq!(task.change_id, subscription.change_id);
        assert_eq!(task.group, subscription.group);
        assert_eq!(task.handed_over, subscription.handed_over);
    }

    let statements = STATEMENTS.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    let reads = statements
        .iter()
        .filter(|sql| sql.starts_with("SELECT") || sql.starts_with("WITH "))
        .collect::<Vec<_>>();
    assert_eq!(reads.len(), 4);
    assert!(reads.iter().all(|sql| !sql.contains("session")));
    assert!(
        reads[2..]
            .iter()
            .all(|sql| !sql.contains("FROM changes") && !sql.contains("work_round"))
    );
    eprintln!(
        "Prepared Draft and explicit adoption: 1 SELECT each. Orchestration footer: 2 SELECTs plus its read transaction."
    );
}

#[test]
fn prepared_marker_uses_its_own_revision_after_material_changes() {
    let (_dir, mut repo, p) = repository();
    let change = draft(&mut repo, &p, "marker-material");
    let mark = repo
        .set_change_prepared(&p, &change.id, 0, true, "mark")
        .unwrap();
    assert_eq!(mark.revision, 1);
    let edited = repo
        .update_change_draft(
            &p,
            &change.id,
            CommandId::from("edit".to_owned()),
            change.revision,
            change.title.clone(),
            "changed material".into(),
            vec![],
            vec![],
            vec![],
            change.destination_ref.clone(),
        )
        .unwrap();
    assert!(edited.revision > change.revision);
    let unmarked = repo
        .set_change_prepared(&p, &change.id, 1, false, "unmark")
        .unwrap();
    assert!(!unmarked.marked);
    assert_eq!(unmarked.revision, 2);
}
