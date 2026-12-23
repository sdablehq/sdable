#![cfg(test)]
use super::*;
use crate::{
    authority::{AttemptId, CommandId, CreateChangeInput},
    work_round::WorkRound,
};
use rusqlite::trace::{TraceEvent, TraceEventCodes};
use std::cell::RefCell;

#[test]
fn committed_activity_observation_reads_no_board_card() {
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("work-round-activity".to_owned());
    let mut repository =
        AuthorityRepository::create_project(&root.path().join("project.sqlite3"), &project)
            .unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Activity".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let attempt = AttemptId::from("attempt".to_owned());
    let worker = SessionId::from("worker".to_owned());
    repository
        .db
        .execute(
            "INSERT INTO attempts(id,change_id,target_ref,state) VALUES(?1,?2,'main','Bound')",
            (attempt.as_str(), change.id.as_str()),
        )
        .unwrap();
    repository
        .db
        .execute(
            "UPDATE changes SET stage='Running',revision=7,current_attempt_id=?1 WHERE id=?2",
            (attempt.as_str(), change.id.as_str()),
        )
        .unwrap();
    let round = WorkRound::new(change.id.clone(), attempt, 0, worker.clone(), 1);
    repository
        .db
        .execute(
            "INSERT INTO work_rounds(id,change_id,session_id,record_json) VALUES(?1,?2,?3,?4)",
            (
                &round.round_id,
                change.id.as_str(),
                worker.as_str(),
                serde_json::to_string(&round).unwrap(),
            ),
        )
        .unwrap();
    thread_local! {
        static SELECTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    repository.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                let sql = statement.sql();
                if sql.trim_start().starts_with("SELECT") {
                    SELECTS.with_borrow_mut(|reads| reads.push(sql.into_owned()));
                }
            }
        }),
    );
    let observed = repository
        .with_read_snapshot(|repository| {
            repository.work_round_card_observations(
                &project,
                std::slice::from_ref(&change.id),
                |session| session == &worker,
                |session| session == &worker,
                true,
            )
        })
        .unwrap();
    let selects = SELECTS.with_borrow_mut(std::mem::take);
    assert_eq!(selects.len(), 1);
    assert!(selects[0].contains("FROM work_rounds"));
    assert!(!selects[0].contains("c.title") && !selects[0].contains("stage_entered_at_ms"));
    assert_eq!(
        observed[&change.id],
        (
            WorkRoundCardObservation {
                change_revision: 7,
                status: WorkRoundCardStatus {
                    playing: true,
                    working: true,
                    awaiting_human: false,
                    executor_wait: None,
                    pending_blockers: None,
                },
            },
            Some(WorkRoundActivityScope {
                round_id: round.round_id,
                session_id: worker,
            })
        )
    );
    for (playing, reason, expected) in [
        (
            true,
            "executorWaiting",
            Some(super::super::WorkRoundExecutorWait::Waiting),
        ),
        (
            true,
            "executorNeedsAction",
            Some(super::super::WorkRoundExecutorWait::NeedsAction),
        ),
        (false, "executorWaiting", None),
        (true, "other", None),
    ] {
        repository.db.execute(
            "INSERT OR REPLACE INTO work_round_workflows(change_id,playing,reason,updated_at_ms) VALUES(?1,?2,?3,10)",
            (change.id.as_str(), playing, reason),
        ).unwrap();
        let initial = repository
            .work_round_card_statuses(
                &project,
                std::slice::from_ref(&change.id),
                |_| true,
                |_| false,
                false,
            )
            .unwrap();
        let observed = repository
            .work_round_card_observations(
                &project,
                std::slice::from_ref(&change.id),
                |_| true,
                |_| false,
                false,
            )
            .unwrap();
        assert_eq!(initial[&change.id].executor_wait, expected);
        assert_eq!(observed[&change.id].0.status, initial[&change.id]);
    }
    eprintln!("pure WorkRound activity: 1 Coordinator SELECT, 0 Board card SELECT");
}
