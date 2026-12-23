#![cfg(test)]
use super::*;
use crate::work_round::{HumanBlockerInput, WorkRoundBlockerDecision};

fn begin(sessions: &mut SessionStore, session: &SessionId, name: &str, at: u64) -> TurnId {
    let turn = TurnId::from(name.to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            session,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            name.into(),
            format!("event:{name}"),
            at,
        )
        .unwrap();
    turn
}

#[test]
fn worker_rotation_before_first_review_keeps_the_started_predecessor() {
    for reason in ["workerCompletedWithoutCommand", "blockersDecided"] {
        let (directory, mut repo, draft) = super::super::super::tests::repo();
        let change = super::super::super::tests::run(&mut repo, &draft);
        let project = &change.project_id;
        let id = &change.id;
        let path = directory.path().join("authority.sqlite3");
        let (mut sessions, _scope) = SessionStore::registered_fixture_snapshot(&path, project);
        let admit =
            |repo: &mut AuthorityRepository, sessions: &mut SessionStore, name: &str, at| {
                let before = sessions.clone();
                let worker = sessions
                    .open_change_session(
                        project,
                        id.clone(),
                        vec![],
                        Stage::Running,
                        change.attempt_id.clone(),
                        "codex".into(),
                        name.into(),
                    )
                    .unwrap()
                    .id;
                sessions.bind_intent(&worker, AgentTrigger::Run).unwrap();
                repo.admit_work_round_worker(project, &before, sessions, &worker, true, at)
                    .unwrap();
                worker
            };
        let check = |repo: &AuthorityRepository,
                     sessions: &SessionStore,
                     worker: &SessionId,
                     previous: Option<&SessionId>,
                     working: bool| {
            let summary = repo
                .read_work_round_summary(project, id, |session| {
                    sessions.active_turn_for_session(session).is_some()
                })
                .unwrap()
                .unwrap();
            let page = repo
                .query_rail_change_page(project, None, "rail", sessions)
                .unwrap();
            assert_eq!(page.items[0].work_round.as_ref(), Some(&summary));
            assert!(summary.playing && !summary.awaiting_human && summary.latest_review.is_none());
            assert_eq!(summary.working, working);
            assert_eq!(summary.worker_session_id.as_ref(), Some(worker));
            assert_eq!(summary.last_active_session_id.as_ref(), previous);
            println!(
                "{reason} coordinator = rail {}",
                serde_json::to_string(&summary).unwrap()
            );
        };
        let a = admit(&mut repo, &mut sessions, "A", 10);
        check(&repo, &sessions, &a, None, false);
        let round = repo.current_work_round(project, id).unwrap().unwrap();
        let before = sessions.clone();
        let turn = begin(&mut sessions, &a, "A-work", 20);
        repo.admit_work_round_turn(&before, &sessions, &a, &turn, None, None)
            .unwrap();
        check(&repo, &sessions, &a, Some(&a), true);
        let handoff = RoundHandoff {
            handoff_id: crate::work_round::handoff_identity(&round.round_id),
            round_id: round.round_id.clone(),
            change_id: id.clone(),
            attempt_id: round.attempt_id.clone(),
            reason: reason.into(),
            failed_items: vec![],
            review: None,
            previous_work_report: None,
            material_basis: None,
            delivered: false,
            created_at_ms: 30,
            delivered_at_ms: None,
        };
        if reason == "blockersDecided" {
            let scope = (&round).into();
            let blockers = repo
                .report_round_blockers(
                    project,
                    &scope,
                    &a,
                    &turn,
                    "input",
                    &[HumanBlockerInput {
                        title: "Export format".into(),
                        explanation: "CSV or JSON".into(),
                        human_action: "Choose one".into(),
                    }],
                )
                .unwrap();
            let pending = repo
                .read_work_round_summary(project, id, |_| true)
                .unwrap()
                .unwrap();
            assert_eq!(pending.pending_blockers.unwrap().first_id, blockers[0].id);
            repo.decide_round_blocker(
                project,
                &scope,
                &blockers[0].id,
                0,
                "choose",
                WorkRoundBlockerDecision::Handled {
                    resolution: "CSV".into(),
                },
            )
            .unwrap();
        }
        let before = sessions.clone();
        sessions
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 29)
            .unwrap();
        sessions
            .persist_project_delta(&path, project, &before)
            .unwrap();
        if reason == "blockersDecided" {
            repo.reject_round_with_handoff(
                project,
                id,
                &round.round_id,
                WorkRoundOutcome::Superseded,
                handoff,
                None,
                30,
            )
            .unwrap();
        } else {
            repo.close_work_round(
                project,
                id,
                &round.round_id,
                WorkRoundOutcome::Incomplete,
                30,
            )
            .unwrap();
            repo.record_round_handoff(project, id, handoff).unwrap();
        }
        let b = admit(&mut repo, &mut sessions, "B", 41);
        assert_ne!(a, b);
        check(&repo, &sessions, &b, Some(&a), false);
        let before = sessions.clone();
        let chat = begin(&mut sessions, &a, "A-chat", 44);
        sessions
            .persist_project_delta(&path, project, &before)
            .unwrap();
        check(&repo, &sessions, &b, Some(&a), false);
        let before = sessions.clone();
        let turn = begin(&mut sessions, &b, "B-work", 50);
        repo.admit_work_round_turn(&before, &sessions, &b, &turn, None, None)
            .unwrap();
        check(&repo, &sessions, &b, Some(&b), true);
        let before = sessions.clone();
        sessions
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 51)
            .unwrap();
        sessions
            .finish_turn(&chat, AgentTurnStatus::Completed, None, None, 52)
            .unwrap();
        sessions
            .persist_project_delta(&path, project, &before)
            .unwrap();
        check(&repo, &sessions, &b, Some(&b), false);
    }
}

#[test]
fn handoff_tracks_turns_only_during_their_round_binding() {
    let (directory, mut repo, draft) = super::super::super::tests::repo();
    let change = super::super::super::tests::run(&mut repo, &draft);
    let path = directory.path().join("authority.sqlite3");
    let project = &change.project_id;
    let id = &change.id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let (mut sessions, _scope) = SessionStore::registered_fixture_snapshot(&path, project);
    let previous = sessions.clone();
    let mut open = |name: &str, trigger| {
        let session = sessions
            .open_change_session(
                project,
                id.clone(),
                vec![],
                Stage::Running,
                change.attempt_id.clone(),
                "codex".into(),
                name.into(),
            )
            .unwrap();
        sessions.bind_intent(&session.id, trigger).unwrap();
        session.id
    };
    let idle = open("never-dispatched", AgentTrigger::Run);
    let old = open("old", AgentTrigger::Run);
    let worker = open("worker", AgentTrigger::Run);
    let reviewer = open("reviewer", AgentTrigger::EvidenceReview);
    let next = open("next", AgentTrigger::Run);
    sessions
        .persist_project_delta(&path, project, &previous)
        .unwrap();
    let turn = |sessions: &mut SessionStore, session: &SessionId, name: &str, at: u64| {
        let before = sessions.clone();
        let turn = begin(sessions, session, name, at);
        sessions
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, at + 1)
            .unwrap();
        sessions
            .persist_project_delta(&path, project, &before)
            .unwrap();
        println!("completed {name} at {at} on {}", session.as_str());
    };
    let check =
        |repo: &AuthorityRepository, sessions: &SessionStore, target: Option<&SessionId>| {
            let summary = repo
                .read_work_round_summary(project, id, |_| false)
                .unwrap()
                .unwrap();
            let page = repo
                .query_rail_change_page(project, None, "rail", sessions)
                .unwrap();
            assert_eq!(page.items[0].work_round.as_ref(), Some(&summary));
            assert_eq!(summary.last_active_session_id.as_ref(), target);
            println!("rail and coordinator agree on {target:?}");
        };

    repo.ensure_work_round(project, id, attempt, &idle, 1)
        .unwrap();
    repo.ensure_work_round(project, id, attempt, &old, 5)
        .unwrap();
    turn(&mut sessions, &idle, "chat-after-unbind", 6);
    check(&repo, &sessions, None);
    turn(&mut sessions, &old, "initial", 10);
    let round = repo
        .ensure_work_round(project, id, attempt, &worker, 20)
        .unwrap();
    check(&repo, &sessions, Some(&old));
    turn(&mut sessions, &worker, "implementation", 25);
    repo.set_round_review_session(project, id, &round.round_id, &reviewer, 35)
        .unwrap();
    check(&repo, &sessions, Some(&worker));
    turn(&mut sessions, &reviewer, "review", 40);
    check(&repo, &sessions, Some(&reviewer));
    turn(&mut sessions, &old, "ordinary-chat", 52);
    repo.close_work_round(project, id, &round.round_id, WorkRoundOutcome::Rejected, 55)
        .unwrap();
    let handoff = repo
        .ensure_work_round(project, id, attempt, &next, 60)
        .unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open(&path).unwrap();
    check(&repo, &sessions, Some(&reviewer));
    repo.close_work_round(
        project,
        id,
        &handoff.round_id,
        WorkRoundOutcome::Stopped,
        63,
    )
    .unwrap();
    check(&repo, &sessions, Some(&reviewer));
    // Rebinding a former worker must not turn ordinary chat into work retroactively.
    repo.continue_work_round_worker(project, &sessions.session(&old).unwrap(), 65)
        .unwrap();
    check(&repo, &sessions, Some(&reviewer));
    let active = repo
        .read_work_round_summary(project, id, |session| session == &old)
        .unwrap()
        .unwrap();
    assert!(active.working);
    assert_eq!(active.last_active_session_id.as_ref(), Some(&old));
    turn(&mut sessions, &old, "resumed", 70);
    check(&repo, &sessions, Some(&old));
}
