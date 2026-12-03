#![cfg(test)]
use super::*;
use rusqlite::trace::{TraceEvent, TraceEventCodes};
use std::cell::RefCell;

thread_local! {
    static STATEMENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn measure<T>(
    repository: &mut AuthorityRepository,
    operation: impl FnOnce(&mut AuthorityRepository) -> T,
) -> (T, Vec<String>) {
    STATEMENTS.with(|slot| slot.borrow_mut().clear());
    repository.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(statement, _) = event {
                STATEMENTS.with(|slot| slot.borrow_mut().push(statement.sql().into_owned()));
            }
        }),
    );
    let value = operation(repository);
    repository
        .db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);
    (
        value,
        STATEMENTS.with(|slot| std::mem::take(&mut *slot.borrow_mut())),
    )
}

#[test]
fn decision_transaction_and_replay_only_read_target_work_round_facts() {
    let (_directory, mut repository, draft) = super::super::tests::repo();
    let change = super::super::tests::run(&mut repository, &draft);
    let mut connection = Connection::open_in_memory().unwrap();
    rusqlite::backup::Backup::new(&repository.db, &mut connection)
        .unwrap()
        .run_to_completion(64, std::time::Duration::from_millis(1), None)
        .unwrap();
    repository.db = connection;
    repository.database_identity = None;
    let project = &change.project_id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let worker = SessionId::from("test-worker".to_owned());
    let turn = TurnId::from("origin-turn".to_owned());
    let round = repository
        .ensure_work_round(project, &change.id, attempt, &worker, 10)
        .unwrap();
    let scope = (&round).into();
    let report = |title: &str| HumanBlockerInput {
        title: title.into(),
        explanation: "A concrete input is missing".into(),
        human_action: "Supply the input".into(),
    };
    let items = repository
        .report_round_blockers(
            project,
            &scope,
            &worker,
            &turn,
            "report-one",
            &[report("First"), report("Second")],
        )
        .unwrap();
    let summaries = |repository: &AuthorityRepository| {
        let rail = repository
            .read_work_round_summary(project, &change.id, |session| session == &worker)
            .unwrap()
            .unwrap();
        let board = repository
            .work_round_card_statuses(
                project,
                std::slice::from_ref(&change.id),
                |_| true,
                |session| session == &worker,
                true,
            )
            .unwrap()
            .remove(&change.id)
            .unwrap();
        assert_eq!(board.pending_blockers, rail.pending_blockers);
        assert_eq!(board.awaiting_human, rail.awaiting_human);
        assert!(board.working && rail.working);
        rail.pending_blockers
    };
    let initial = summaries(&repository).unwrap();
    assert_eq!(initial.count, 2);
    assert_eq!(initial.first_id, items[0].id);
    assert_eq!(initial.first_title, items[0].content.title);
    assert_eq!(initial.worker_session_id, worker);
    assert!(
        repository
            .has_current_round_blocker(project, &change.id)
            .unwrap()
    );
    assert!(
        !repository
            .round_blockers_are_decided(project, &scope)
            .unwrap()
    );
    let decide = |repository: &mut AuthorityRepository| {
        repository
            .decide_round_blocker(
                project,
                &scope,
                &items[0].id,
                0,
                "decision-one",
                WorkRoundBlockerDecision::Ignored,
            )
            .unwrap()
    };
    let ((decision, changed), writes) = measure(&mut repository, decide);
    let (replayed, replay) = measure(&mut repository, decide);
    assert!(changed);
    assert_eq!(replayed, (decision, false));
    let remaining = summaries(&repository).unwrap();
    assert_eq!(remaining.count, 1);
    assert_eq!(remaining.first_id, items[1].id);
    assert_eq!(remaining.first_title, items[1].content.title);
    assert!(
        repository
            .has_current_round_blocker(project, &change.id)
            .unwrap()
    );
    assert!(
        !repository
            .round_blockers_are_decided(project, &scope)
            .unwrap()
    );
    assert!(
        writes
            .iter()
            .any(|sql| sql.contains("UPDATE work_round_blockers"))
    );
    assert!(
        !replay
            .iter()
            .any(|sql| sql.contains("UPDATE work_round_blockers"))
    );
    for sql in writes.iter().chain(&replay) {
        let lower = sql.to_ascii_lowercase();
        assert!(!lower.contains("session_interactions"));
        assert!(!lower.contains("from sessions"));
        assert!(!lower.contains("from turns"));
    }
    assert!(replay.len() < writes.len());
    println!(
        "blocker decision SQLite statements: commit={}, replay={}, Session/Turn/interaction reads=0",
        writes.len(),
        replay.len()
    );
    repository
        .decide_round_blocker(
            project,
            &scope,
            &items[1].id,
            0,
            "decision-two",
            WorkRoundBlockerDecision::Handled {
                resolution: "Input supplied".into(),
            },
        )
        .unwrap();
    assert!(
        repository
            .round_blockers_are_decided(project, &scope)
            .unwrap()
    );
    assert_eq!(summaries(&repository), None);
    assert!(
        !repository
            .has_current_round_blocker(project, &change.id)
            .unwrap()
    );
    assert_eq!(
        repository
            .current_work_round_with_blocker_decision(project, &change.id)
            .unwrap()
            .map(|round| WorkRoundBlockerScope::from(&round)),
        Some(scope.clone()),
    );
    repository
        .save_workflow_control(
            project,
            &crate::work_round::WorkflowControl::paused(change.id.clone(), "human", 3),
        )
        .unwrap();
    assert!(
        repository
            .current_work_round_with_blocker_decision(project, &change.id)
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .decide_round_blocker(
                project,
                &scope,
                &items[1].id,
                0,
                "new-command",
                WorkRoundBlockerDecision::Ignored,
            )
            .is_err()
    );
}

#[test]
fn stop_and_replacement_preserve_blocker_decisions_without_advancing_old_rounds() {
    let (directory, mut repository, draft) = super::super::tests::repo();
    let change = super::super::tests::run(&mut repository, &draft);
    let project = &change.project_id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let mut sessions = crate::session::SessionStore::default();
    let worker = sessions
        .open_change_session(
            project,
            change.id.clone(),
            vec![],
            Stage::Running,
            Some(attempt.clone()),
            "codex".into(),
            "worker-before-stop".into(),
        )
        .unwrap()
        .id;
    let turn = TurnId::from("origin-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &worker,
            "model".into(),
            None,
            None,
            None,
            "turn-input".into(),
            "assistant-turn".into(),
            2_000,
        )
        .unwrap();
    sessions
        .persist_project_delta(
            &directory.path().join("authority.sqlite3"),
            project,
            &Default::default(),
        )
        .unwrap();
    let round = repository
        .ensure_work_round(project, &change.id, attempt, &worker, 10)
        .unwrap();
    let items = repository
        .report_round_blockers(
            project,
            &(&round).into(),
            &worker,
            &turn,
            "report",
            &[
                HumanBlockerInput {
                    title: "Choose an export format".into(),
                    explanation: "The exporter needs a format.".into(),
                    human_action: "Choose CSV or JSON.".into(),
                },
                HumanBlockerInput {
                    title: "Choose the filename".into(),
                    explanation: "The exporter needs a filename.".into(),
                    human_action: "Reply with the filename.".into(),
                },
            ],
        )
        .unwrap();
    let (answered, _) = repository
        .decide_round_blocker(
            project,
            &(&round).into(),
            &items[1].id,
            0,
            "answer-filename",
            WorkRoundBlockerDecision::Handled {
                resolution: "report.csv".into(),
            },
        )
        .unwrap();
    let rows = repository
        .runtime_work_round_blockers(project, &change.id)
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| (&row.item, row.actionable))
            .collect::<Vec<_>>(),
        vec![(&answered, false), (&items[0], true)]
    );
    assert!(rows.iter().all(|row| row.turn_started_at_ms == Some(2_000)));

    repository
        .stop_change(
            project,
            &change.id,
            CommandId::from("stop".to_owned()),
            change.revision,
        )
        .unwrap();
    assert!(
        repository
            .current_work_round(project, &change.id)
            .unwrap()
            .is_none()
    );
    assert!(
        !repository
            .has_current_round_blocker(project, &change.id)
            .unwrap()
    );
    let rows = repository
        .runtime_work_round_blockers(project, &change.id)
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| (&row.item, row.actionable))
            .collect::<Vec<_>>(),
        vec![(&answered, false), (&items[0], true)]
    );
    assert!(
        repository
            .report_round_blockers(
                project,
                &(&round).into(),
                &worker,
                &turn,
                "late-report",
                &[items[0].content.clone()],
            )
            .is_err()
    );

    let replacement = repository
        .ensure_work_round(
            project,
            &change.id,
            attempt,
            &SessionId::from("new-worker".to_owned()),
            12,
        )
        .unwrap();
    repository
        .save_workflow_control(
            project,
            &crate::work_round::WorkflowControl::playing(change.id.clone(), 12),
        )
        .unwrap();
    let new_items = repository
        .report_round_blockers(
            project,
            &(&replacement).into(),
            &replacement.worker_session_id,
            &TurnId::from("new-turn".to_owned()),
            "new-report",
            &[items[0].content.clone()],
        )
        .unwrap();
    let rows = repository
        .runtime_work_round_blockers(project, &change.id)
        .unwrap();
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter()
            .any(|row| row.item == items[0] && row.actionable)
    );
    assert!(
        repository
            .decide_round_blocker(
                project,
                &(&replacement).into(),
                &items[0].id,
                0,
                "wrong-scope",
                WorkRoundBlockerDecision::Ignored,
            )
            .is_err()
    );
    assert!(
        repository
            .decide_round_blocker(
                project,
                &(&round).into(),
                &items[0].id,
                1,
                "wrong-version",
                WorkRoundBlockerDecision::Ignored,
            )
            .is_err()
    );
    let decide = |repository: &mut AuthorityRepository| {
        repository
            .decide_round_blocker(
                project,
                &(&round).into(),
                &items[0].id,
                0,
                "late",
                WorkRoundBlockerDecision::Ignored,
            )
            .unwrap()
    };
    let (decided, changed) = decide(&mut repository);
    assert!(changed);
    assert_eq!(decide(&mut repository), (decided.clone(), false));
    assert_eq!(
        repository
            .current_work_round(project, &change.id)
            .unwrap()
            .unwrap()
            .round_id,
        replacement.round_id
    );
    assert_eq!(
        repository
            .round_blockers(project, &(&replacement).into())
            .unwrap(),
        new_items
    );
    assert!(
        repository
            .has_current_round_blocker(project, &change.id)
            .unwrap()
    );
    assert!(
        repository
            .current_work_round_with_blocker_decision(project, &change.id)
            .unwrap()
            .is_none()
    );
    let rows = repository
        .runtime_work_round_blockers(project, &change.id)
        .unwrap();
    assert!(
        rows.iter()
            .any(|row| row.item == decided && !row.actionable)
    );
}
