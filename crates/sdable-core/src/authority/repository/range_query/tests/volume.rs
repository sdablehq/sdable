#![cfg(test)]
use super::*;
use rusqlite::{
    StatementStatus,
    trace::{TraceEvent, TraceEventCodes},
};
use std::cell::RefCell;

#[derive(Debug, Default)]
struct ReadVolume {
    statements: usize,
    steps: i64,
    count_steps: i64,
    receipts: usize,
    navigation_counts: usize,
    rail_excluded: usize,
    definition_reads: usize,
    proof_reads: usize,
    lifecycle_reads: usize,
    card_excluded: usize,
}
thread_local! {
    static READ_VOLUME: RefCell<ReadVolume> = RefCell::new(ReadVolume::default());
}

fn measure<T>(repo: &AuthorityRepository, read: impl FnOnce() -> T) -> (T, ReadVolume) {
    READ_VOLUME.with(|slot| *slot.borrow_mut() = ReadVolume::default());
    repo.db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event| {
            if let TraceEvent::Profile(stmt, _) = event {
                let sql = stmt.sql();
                let steps = i64::from(stmt.get_status(StatementStatus::VmStep));
                READ_VOLUME.with(|slot| {
                    let mut volume = slot.borrow_mut();
                    volume.statements += 1;
                    volume.steps += steps;
                    if [
                        "project_storage_owner",
                        "FROM sessions",
                        "FROM turns",
                        "session_interactions",
                        "work_actions",
                        "change_accept_progress",
                        "change_cleanup_progress",
                        "effect_receipts",
                        "work_evidence",
                        "work_candidates",
                        "FROM attempts",
                        "SELECT r.record_json,",
                        "stage_entry_times_json",
                    ]
                    .iter()
                    .any(|name| sql.contains(name))
                    {
                        volume.card_excluded += 1;
                    }
                    if [
                        "work_evidence",
                        "work_bindings",
                        "work_reviews",
                        "work_candidates",
                        "change_reviews",
                    ]
                    .iter()
                    .any(|table| sql.contains(table))
                    {
                        volume.proof_reads += 1;
                    }
                    if [
                        "project_effect_state",
                        "effect_receipts",
                        "change_cleanup_progress",
                        "change_accept_progress",
                    ]
                    .iter()
                    .any(|table| sql.contains(table))
                    {
                        volume.lifecycle_reads += 1;
                    }
                    if sql.contains("COUNT(*)")
                        && (sql.contains("FROM changes") || sql.contains("CROSS JOIN changes"))
                    {
                        volume.count_steps += steps;
                    }
                    if sql.contains("COUNT(*) FROM session_anchors") {
                        volume.navigation_counts += 1;
                    }
                    if [
                        "session_interactions",
                        "session_context_changes",
                        "change_definitions",
                        "definition_proposals",
                        "definition_save_commands",
                        "attempts",
                        "action_executions",
                        "receipts",
                        "cleanup",
                        "leases",
                    ]
                    .iter()
                    .any(|name| sql.contains(name))
                    {
                        volume.rail_excluded += 1;
                    }
                    if sql.contains("session_command_receipts") {
                        volume.receipts += 1;
                    }
                    if [
                        "change_definitions",
                        "change_requirements",
                        "change_context_links",
                        "definition_revision_json",
                    ]
                    .iter()
                    .any(|name| sql.contains(name))
                    {
                        volume.definition_reads += 1;
                    }
                });
            }
        }),
    );
    let result = read();
    repo.db
        .trace_v2(TraceEventCodes::SQLITE_TRACE_PROFILE, None);
    (result, READ_VOLUME.with(|slot| slot.take()))
}

#[test]
fn active_rail_window_does_not_grow_with_terminal_change_history() {
    use crate::session::SessionReadScope;
    let mut previous: Option<ReadVolume> = None;
    for history in [80, 800] {
        let (_dir, mut repo) = fixture(history);
        let project = project();
        let change = repo
            .create_change(
                &project,
                CommandId::from("rail:draft".to_owned()),
                CreateChangeInput {
                    title: "Active rail fixture".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let (ordinary, list) =
            measure(&repo, || repo.project_session_list(&project, None).unwrap());
        assert!(ordinary.sessions.is_empty());
        assert_eq!(list.statements, 1);
        let (_, workspace) = measure(&repo, || {
            repo.read_session_scope(
                &project,
                &SessionReadScope::SpaceNavigation(crate::session::SessionSpace::Settings),
            )
            .unwrap()
        });
        assert_eq!(
            workspace.definition_reads + workspace.proof_reads + workspace.lifecycle_reads,
            0
        );
        eprintln!("settings workspace history={history} {workspace:?}");
        let (items, actual) = measure(&repo, || {
            repo.with_read_snapshot(|repo| {
                let sessions = repo.session_summary_source(&project);
                let page = repo.query_rail_change_page(&project, None, "rail", &sessions)?;
                let ids = page
                    .items
                    .iter()
                    .map(|item| item.change.id.clone())
                    .collect();
                let navigation =
                    repo.read_session_scope(&project, &SessionReadScope::RailChangeFamilies(ids))?;
                let session_ids = navigation
                    .sessions_for_project(&project)
                    .into_iter()
                    .map(|session| session.id)
                    .collect::<Vec<_>>();
                repo.review_session_summaries_for_sessions(&project, &session_ids)?;
                Ok(page.items)
            })
            .unwrap()
        });
        assert_eq!(actual.rail_excluded, 0);
        assert_eq!(actual.count_steps, 0);
        eprintln!(
            "rail history={history} changes={} scoped={actual:?}",
            items.len()
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].change.id, change.id);
        assert_eq!(actual.receipts, 0);
        if let Some(first) = previous.as_ref() {
            assert_eq!(actual.statements, first.statements);
            assert_eq!(actual.steps, first.steps);
        } else {
            previous = Some(actual);
        }
    }
}

#[test]
fn running_recovery_candidates_do_not_scan_terminal_history() {
    let mut previous = None;
    for history in [80, 800] {
        let (_dir, repo) = fixture(history);
        let project = project();
        let (candidates, read) = measure(&repo, || {
            repo.running_change_ids_page(&project, "", 200).unwrap()
        });
        assert!(candidates.is_empty());
        assert_eq!(read.statements, 1);
        if let Some(previous) = previous {
            assert_eq!(read.steps, previous);
        }
        previous = Some(read.steps);
        eprintln!("activation history={history} running-candidates={read:?}");
    }
}

#[test]
fn one_published_change_summary_does_not_scan_other_changes() {
    let mut previous = None;
    for history in [80, 800] {
        let (_dir, repo) = fixture(history);
        let project = project();
        let sessions = repo.session_summary_source(&project);
        let id = ChangeId::from("change:00000001".to_owned());
        let (batch, read) = measure(&repo, || {
            repo.change_summaries(&project, std::slice::from_ref(&id), &sessions)
                .unwrap()
        });
        assert_eq!(batch.items.len(), 1);
        assert_eq!(batch.items[0].change.id, id);
        assert!(batch.missing.is_empty());
        assert_eq!(read.count_steps + read.receipts as i64, 0);
        let cost = (read.statements, read.steps);
        if let Some(expected) = previous {
            assert_eq!(cost, expected);
        }
        previous = Some(cost);
        eprintln!("change publication history={history} named-summary={read:?}");
    }
}

#[test]
fn turn_activity_reads_one_running_change_summary() {
    let mut previous = None;
    for history in [80, 800] {
        let (dir, mut repo) = fixture(history);
        let project = project();
        let draft = repo
            .create_change(
                &project,
                CommandId::from("role:draft".to_owned()),
                CreateChangeInput {
                    title: "Current role".into(),
                    description: "Working round".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let run = CommandId::from("role:run".to_owned());
        let change = repo
            .update_change(
                &project,
                &draft.id,
                std::slice::from_ref(&run),
                &[],
                |store| {
                    store
                        .begin_running_with_basis(
                            &project,
                            &draft.id,
                            run.clone(),
                            draft.revision,
                            crate::authority::AttemptId::from("attempt:round".to_owned()),
                            draft.workspace.id.clone().unwrap(),
                            "main".into(),
                            "basis".into(),
                            "catalog".into(),
                            vec![],
                        )
                        .map_err(crate::error::ErrorInput::from)
                },
            )
            .unwrap();
        let id = &change.id;
        let attempt = change.attempt_id.as_ref().unwrap();
        let mut stored = SessionStore::default();
        let mut open = |name: &str| {
            stored
                .open_change_session(
                    &project,
                    id.clone(),
                    vec![],
                    Stage::Running,
                    Some(attempt.clone()),
                    "codex".into(),
                    name.into(),
                )
                .unwrap()
                .id
        };
        let (idle, idle_reads) = measure(&repo, || {
            repo.with_read_snapshot(|repo| repo.work_round_advance_candidate(&project, id, true))
                .unwrap()
        });
        assert_eq!(idle.map(|record| record.id), Some(id.clone()));
        assert_eq!(idle_reads.receipts, 0);
        eprintln!("idle Coordinator history={history} candidate={idle_reads:?}");
        let (first_card, first_card_reads) = measure(&repo, || {
            repo.change_summaries(
                &project,
                std::slice::from_ref(id),
                &repo.session_summary_source(&project),
            )
            .unwrap()
        });
        let before_round = first_card.items[0].work_round.as_ref().unwrap();
        assert!(before_round.playing);
        assert!(before_round.round.is_none());
        repo.save_workflow_control(
            &project,
            &crate::work_round::WorkflowControl::paused(id.clone(), "humanStopped", 1),
        )
        .unwrap();
        let (paused_card, paused_card_reads) = measure(&repo, || {
            repo.change_summaries(
                &project,
                std::slice::from_ref(id),
                &repo.session_summary_source(&project),
            )
            .unwrap()
        });
        let paused_before_round = paused_card.items[0].work_round.as_ref().unwrap();
        assert!(!paused_before_round.playing);
        assert_eq!(
            paused_before_round.pause_reason.as_deref(),
            Some("humanStopped")
        );
        assert!(paused_before_round.round.is_none());
        assert_eq!(first_card_reads.statements, paused_card_reads.statements);
        eprintln!(
            "Board before first round history={history} first={first_card_reads:?} paused={paused_card_reads:?}"
        );

        let worker = open("worker");
        let historical = open("historical");
        let round = repo
            .ensure_work_round(&project, id, attempt, &worker, 1)
            .unwrap();
        let (idle, open_reads) = measure(&repo, || {
            repo.with_read_snapshot(|repo| repo.work_round_advance_candidate(&project, id, true))
                .unwrap()
        });
        assert!(idle.is_none());
        assert!(open_reads.statements < idle_reads.statements);
        eprintln!("idle Coordinator history={history} already open={open_reads:?}");
        let turn = crate::session::TurnId::from("historical-turn".to_owned());
        stored
            .begin_turn(
                turn.clone(),
                &historical,
                "model".into(),
                None,
                None,
                None,
                "input".into(),
                "user".into(),
                2,
            )
            .unwrap();
        stored
            .admit_human_anchor(
                &historical,
                &turn,
                "user",
                crate::session::SessionAnchorKind::UserMessage,
                crate::session::SessionMessageSource::Sdable,
                "historical input",
            )
            .unwrap();
        stored
            .persist_project_delta(
                &dir.path().join("authority.sqlite3"),
                &project,
                &SessionStore::default(),
            )
            .unwrap();
        repo.db
            .execute(
                r#"WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i<?1)
            INSERT INTO session_anchors(event_id,session_id,sequence,kind,interrupted,active)
            SELECT 'history-anchor-'||i,?2,i+1,'"assistantMessage"',0,1 FROM n"#,
                (history as i64, historical.as_str()),
            )
            .unwrap();
        repo.db.execute(
            r#"WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i<?1)
            INSERT INTO turns(id,session_id,event_id,status,phase,outcome,started_at_ms,revision)
            SELECT 'history-turn-'||i,?2,'history-event-'||i,'"completed"','"terminal"','"completed"',i,1 FROM n"#,
            (history as i64, worker.as_str()),
        ).unwrap();
        let ids = std::slice::from_ref(id);
        let (historical_status, historical_reads) = measure(&repo, || {
            repo.with_read_snapshot(|repo| {
                repo.work_round_card_statuses(
                    &project,
                    ids,
                    |role| role == &historical,
                    |_| true,
                    true,
                )
            })
            .unwrap()
        });
        assert!(historical_status.is_empty());
        assert_eq!(
            (historical_reads.statements, historical_reads.card_excluded),
            (3, 0)
        );
        let (card, current_reads) = measure(&repo, || {
            repo.with_read_snapshot(|repo| {
                let mut statuses = repo.work_round_card_statuses(
                    &project,
                    ids,
                    |role| role == &worker,
                    |role| role == &worker,
                    true,
                )?;
                let mut card = repo.read_change_cards(&project, ids)?.items.pop().unwrap();
                card.work_round = statuses.remove(id);
                Ok(card)
            })
            .unwrap()
        });
        assert_eq!(
            serde_json::to_value(card.work_round).unwrap(),
            serde_json::json!({"playing": false, "working": true, "awaitingHuman": false, "pendingBlockers": null})
        );
        assert_eq!(
            (current_reads.statements, current_reads.card_excluded),
            (4, 0)
        );
        eprintln!(
            "new Board activity history={history} current={current_reads:?} historical={historical_reads:?}"
        );
        let sessions = repo.session_summary_source(&project);
        let (result, total) = measure(&repo, || {
            repo.change_summaries(&project, std::slice::from_ref(id), &sessions)
                .unwrap()
        });
        assert_eq!(result.items.len(), 1);
        let card = &result.items[0];
        assert_eq!(&card.change.id, id);
        assert!(matches!(
            card.capabilities.stop,
            crate::change_runtime::CapabilityDecision::Allowed
        ));
        let projected = card.work_round.as_ref().unwrap();
        assert!(
            !projected.working,
            "a historical Turn is not current round activity"
        );
        assert_eq!(projected.round.as_ref().unwrap().round_id, round.round_id);
        assert_eq!(total.count_steps + total.receipts as i64, 0);
        let query = ChangeListQuery {
            stage: Some(Stage::Running),
            ..Default::default()
        };
        let (stoppable, stop) = measure(&repo, || {
            repo.has_stoppable_changes(&project, &query, &sessions)
                .unwrap()
        });
        assert!(stoppable);
        assert!(stop.statements < total.statements);
        assert_eq!(stop.count_steps + stop.receipts as i64, 0);
        use crate::session::{ChangeSessionRead, SessionSummarySource};
        let (detail, presentation) = measure(&repo, || {
            sessions
                .read_change_activity(&project, std::slice::from_ref(id), ChangeSessionRead::Card)
                .unwrap()
        });
        assert!(
            sessions
                .has_established_change_session(&project, id)
                .unwrap()
        );
        assert!(detail.active_turns.contains(&historical));
        assert_eq!(
            total.navigation_counts + stop.navigation_counts + presentation.navigation_counts,
            0
        );
        let cost = (
            total.statements,
            total.steps,
            stop.statements,
            stop.steps,
            presentation.statements,
            presentation.steps,
        );
        if let Some(expected) = previous {
            assert_eq!(cost, expected);
        }
        previous = Some(cost);
        eprintln!(
            "round activity history={history} single-card={total:?} stop={stop:?} detail-session-facts={presentation:?}"
        );
    }
}

#[test]
fn material_detail_and_verification_use_separate_sql_read_sets() {
    let (_dir, repo) = fixture(80);
    let project = project();
    let change = ChangeId::from("change:00000001".to_owned());
    repo.db
        .execute(
            "UPDATE changes SET stage='Ready' WHERE id=?1",
            [change.as_str()],
        )
        .unwrap();
    // A completed Change has its own fixed review basis. This live snapshot
    // must not read even the existence of an acceptance workflow.
    let ((authority, _), detail) = measure(&repo, || {
        repo.change_detail_snapshot(&project, &change).unwrap()
    });
    let revision = authority
        .changes()
        .find(|record| record.id == change)
        .unwrap()
        .revision;
    let (_, verification) = measure(&repo, || {
        repo.change_verification_snapshot(&project, &change, revision)
            .unwrap()
    });
    let (stale, rejected) = measure(&repo, || {
        repo.change_verification_snapshot(&project, &change, revision + 1)
    });
    assert!(matches!(
        stale
            .err()
            .unwrap()
            .find_source::<crate::authority::AuthorityError>(),
        Some(crate::authority::AuthorityError::StaleRevision { .. })
    ));
    assert_eq!(detail.proof_reads, 0);
    assert_eq!(verification.lifecycle_reads, 0);
    assert_eq!(verification.receipts, 0);
    assert!(verification.proof_reads > 0);
    assert_eq!(
        rejected.proof_reads, 0,
        "Stale requests must not read the proof tables"
    );
    eprintln!("material detail: {detail:?} | verification: {verification:?}");
}

#[test]
fn ordinary_discussion_reads_current_material_and_decision_facts() {
    let (_dir, repo) = fixture(80);
    let project = project();
    let change = ChangeId::from("change:00000001".to_owned());
    let (_, previous) = measure(&repo, || {
        repo.with_read_snapshot(|repository| {
            let authority = repository.authority_for_change(&project, &change)?;
            let actions = repository.actions_for_change(&project, &change)?;
            Ok((authority, actions.has_pending_commit(&project, &change)))
        })
        .unwrap()
    });
    let (_, current) = measure(&repo, || {
        repo.with_read_snapshot(|repository| {
            let (authority, _) = repository.discussion_context_snapshot(&project, &change)?;
            Ok((
                authority,
                repository.has_pending_change_commit(&project, &change)?,
            ))
        })
        .unwrap()
    });
    assert!(current.statements < previous.statements);
    assert_eq!(current.proof_reads, 0);
    eprintln!(
        "ordinary discussion context: SQL {} → {}; VM steps {} → {}",
        previous.statements, current.statements, previous.steps, current.steps
    );
}
