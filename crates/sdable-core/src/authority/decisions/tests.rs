#![cfg(test)]
use super::*;
use crate::action::ActionExecutionId;
fn p() -> ProjectId {
    ProjectId::from("p".to_string())
}
fn cmd(value: &str) -> CommandId {
    CommandId::from(value.to_string())
}
fn fixture() -> (
    tempfile::TempDir,
    crate::authority_storage::AuthorityRepository,
    ChangeRecord,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut repo = crate::authority_storage::AuthorityRepository::create_project(
        &dir.path().join("authority.sqlite3"),
        &p(),
    )
    .unwrap();
    let draft = repo
        .create_change(
            &p(),
            cmd("create"),
            CreateChangeInput {
                title: "Decision".into(),
                description: "Exact plan".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repo
        .begin_running_with_basis(
            &p(),
            &draft.id,
            cmd("run"),
            draft.revision,
            AttemptId::from("attempt".to_string()),
            draft.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let action:crate::action::ActionExecution=serde_json::from_value(serde_json::json!({"id":"action","projectId":"p","changeId":running.id,"attemptId":"attempt","domain":"change","actor":{"kind":"agent","sessionId":"session"},"kind":"implementChange","title":"Implement","presentation":"inline","status":"needsInput","startedAtMs":1,"updatedAtMs":2,"deadlineAtMs":100,"resultReason":"Choose interface","resultSourceTurnId":null,"humanBlockers":[],"steps":[{"key":"implement","status":"pending"}],"revision":0})).unwrap();
    repo.seed_domains_for_test(
        &p(),
        &crate::work_storage::FixtureSelection::Change(running.id.clone()),
        |work| {
            work.actions
                .put(action)
                .map(|_| ())
                .map_err(crate::error::ErrorInput::from)
        },
    )
    .unwrap();
    (dir, repo, running)
}
#[test]
fn session_result_and_change_transaction_roll_back_together_then_retry_once() {
    let (_dir, mut repo, running) = fixture();
    let mut sessions = crate::session::SessionStore::default();
    let source = sessions
        .open_change_session(
            &p(),
            running.id.clone(),
            vec![],
            Stage::Running,
            running.attempt_id.clone(),
            "agent".into(),
            "session".into(),
        )
        .unwrap();
    sessions
        .submit_interaction(
            "question",
            &source.id,
            None,
            crate::session::InteractionKind::Form,
            serde_json::json!({}),
            true,
        )
        .unwrap();
    let tx = repo.db.unchecked_transaction().unwrap();
    sessions
        .persist_project_delta_in(&tx, &p(), &crate::session::SessionStore::default())
        .unwrap();
    tx.commit().unwrap();
    let refused = repo.update_change_with_sessions(&p(), &running.id, &[], &sessions, |_, next| {
        next.process_interaction("question", 0, crate::session::InteractionResult::Ignored)?;
        Ok(())
    }).unwrap_err();
    assert_eq!(refused.find_source::<crate::session::SessionError>(), Some(&crate::session::SessionError::TurnWriterMismatch));
    let (sessions, _scope) = crate::session::SessionStore::registered_fixture_snapshot(&_dir.path().join("authority.sqlite3"), &p());
    let failed: Result<((), crate::session::SessionStore), crate::error::ErrorInput> = repo
        .update_change_with_sessions(&p(), &running.id, &[], &sessions, |_, next| {
            next.process_interaction("question", 0, crate::session::InteractionResult::Ignored)?;
            Err("injected business failure".into())
        });
    assert!(failed.is_err());
    assert!(sessions.interaction("question").unwrap().result.is_none());
    let (_, next) = repo
        .update_change_with_sessions(&p(), &running.id, &[], &sessions, |_, next| {
            next.process_interaction("question", 0, crate::session::InteractionResult::Ignored)?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        next.interaction("question").unwrap().result,
        Some(crate::session::InteractionResult::Ignored)
    );
    assert_eq!(repo.change(&p(), &running.id).unwrap(), running);
}

#[test]
fn rework_replay_does_not_reset_newly_accepted_evidence() {
    let (_dir, mut repo, running) = fixture();
    let ready = repo
        .update_change(&p(), &running.id, &[cmd("ready")], &[], |store| {
            store
                .form_ready_with_review_fixture(
                    &p(),
                    &running.id,
                    cmd("ready"),
                    running.revision,
                    running.attempt_id.clone().unwrap(),
                    "candidate".into(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let reworked = repo
        .commit_rework(&p(), &running.id, cmd("rework"), ready.revision)
        .unwrap();
    assert_eq!(reworked.stage, Stage::Running);
    assert_eq!(reworked.execution_state, ExecutionState::Idle);
    let prior = repo
        .change_history(&p(), &running.id, &Default::default())
        .unwrap()
        .items
        .len();
    assert_eq!(
        repo.commit_rework(&p(), &running.id, cmd("rework"), ready.revision)
            .unwrap(),
        reworked
    );
    assert_eq!(
        repo.change_history(&p(), &running.id, &Default::default())
            .unwrap()
            .items
            .len(),
        prior
    );
    assert!(
        repo.commit_rework(&p(), &running.id, cmd("rework"), ready.revision + 1)
            .is_err()
    );
}

#[test]
fn item_result_cas_replays_without_touching_another_source_or_action() {
    let (_dir, repo, running) = fixture();
    let mut sessions = crate::session::SessionStore::default();
    let first = sessions
        .open_change_session(
            &p(),
            running.id.clone(),
            vec![],
            Stage::Running,
            running.attempt_id.clone(),
            "agent".into(),
            "one".into(),
        )
        .unwrap();
    let second = sessions
        .open_change_session(
            &p(),
            running.id.clone(),
            vec![],
            Stage::Running,
            running.attempt_id.clone(),
            "agent".into(),
            "two".into(),
        )
        .unwrap();
    for (id, source) in [("first", &first.id), ("second", &second.id)] {
        sessions
            .submit_interaction(
                id,
                source,
                None,
                crate::session::InteractionKind::Form,
                serde_json::json!({}),
                true,
            )
            .unwrap();
    }
    let answer = crate::session::InteractionResult::Answered {
        response: serde_json::json!({"answer":"A"}),
    };
    let accepted = sessions
        .process_interaction("first", 0, answer.clone())
        .unwrap();
    assert_eq!(
        sessions.process_interaction("first", 0, answer).unwrap(),
        accepted
    );
    assert!(
        sessions
            .process_interaction("first", 1, crate::session::InteractionResult::Ignored)
            .is_err()
    );
    assert!(
        sessions
            .withdraw_interaction("second", &first.id, 0)
            .is_err()
    );
    assert!(sessions.interaction("second").unwrap().result.is_none());
    assert_eq!(repo.change(&p(), &running.id).unwrap(), running);
}

#[test]
fn receipt_reader_preserves_decision_basis_and_projects_applicability() {
    let (dir, mut repo, running) = fixture();
    insert_historical_decision_fixture(&mut repo, &running);
    drop(repo);
    let mut repo = crate::authority_storage::AuthorityRepository::open_project(
        &dir.path().join("authority.sqlite3"),
        &p(),
    )
    .unwrap();
    let (authority, work) = repo.read_change_fixture(&p(), &running.id).unwrap();
    let change = authority.changes.get(&running.id).unwrap();
    let records = authority.human_decisions(change, &work.actions).unwrap();
    assert_eq!(records.len(), 1);
    assert!(records[0].effective);
    assert_eq!(records[0].resolution.command_id, cmd("resolve"));
    assert_eq!(
        records[0].resolution.decision.original_reason.as_deref(),
        Some("Choose interface")
    );
    let original = records[0].clone();
    let mut revised = change.clone();
    revised.frozen_definition.as_mut().unwrap().revision += 1;
    let stale = authority.human_decisions(&revised, &work.actions).unwrap();
    assert!(!stale[0].effective);
    assert_eq!(stale[0].resolution, original.resolution);
    let mut actions = work.actions.clone();
    let mut replacement = actions
        .execution(&ActionExecutionId::from("action".to_string()))
        .unwrap()
        .clone();
    replacement.id = ActionExecutionId::from("replacement".to_string());
    replacement.supersedes_execution_id = Some(ActionExecutionId::from("action".to_string()));
    replacement.result_summary = None;
    actions.put(replacement.clone()).unwrap();
    let superseded = authority.human_decisions(change, &actions).unwrap();
    assert!(!superseded[0].effective);
    assert_eq!(superseded[0].resolution, original.resolution);
    let mut unrelated = replacement.clone();
    unrelated.id = ActionExecutionId::from("unrelated".to_owned());
    unrelated.supersedes_execution_id = None;
    let (discussion, snapshot) = repo.discussion_context_snapshot(&p(), &running.id).unwrap();
    assert_eq!(discussion.human_decisions(change, &snapshot).unwrap(), records);
    repo.seed_domains_for_test(
        &p(),
        &crate::work_storage::FixtureSelection::Change(running.id.clone()),
        |work| {
            work.actions.put(replacement)?;
            work.actions.put(unrelated)?;
            Ok(())
        },
    ).unwrap();
    let (discussion, snapshot) = repo.discussion_context_snapshot(&p(), &running.id).unwrap();
    assert_eq!(discussion.human_decisions(change, &snapshot).unwrap(), superseded);
    assert!(snapshot.execution(&ActionExecutionId::from("unrelated".to_owned())).is_none());
    let runtime = crate::change_runtime::ChangeRuntime::build(
        change.clone(),
        &authority,
        &crate::session::SessionStore::default(),
        &work.actions,
        &work.evidence,
        &work.candidates,
        &work.gates,
    );
    assert_eq!(runtime.human_decisions, records);
    assert_eq!(
        records[0].context_projection(),
        work.actions
            .execution(&ActionExecutionId::from("action".to_string()))
            .unwrap()
            .result_summary
            .as_ref()
            .unwrap()["humanDecision"]
    );
}

#[test]
fn decision_reader_rejects_missing_receipt_and_conflicting_projection_without_rewriting() {
    let (_dir, mut repo, running) = fixture();
    insert_historical_decision_fixture(&mut repo, &running);
    let (mut authority, work) = repo.read_change_fixture(&p(), &running.id).unwrap();
    let change = authority.changes.get(&running.id).unwrap().clone();
    let before = serde_json::to_value(&work.actions).unwrap();
    authority.command_outcomes.remove(&cmd("resolve"));
    assert!(authority.human_decisions(&change, &work.actions).is_err());
    assert_eq!(serde_json::to_value(&work.actions).unwrap(), before);
    let (authority, mut work) = repo.read_change_fixture(&p(), &running.id).unwrap();
    work.actions
        .executions
        .get_mut(&ActionExecutionId::from("action".to_string()))
        .unwrap()
        .result_summary
        .as_mut()
        .unwrap()["humanDecision"]["resolution"] = serde_json::json!("forged");
    assert!(authority.human_decisions(&change, &work.actions).is_err());
}

#[test]
fn runtime_snapshot_keeps_completed_action_that_supersedes_a_human_decision() {
    let (_dir, mut repo, running) = fixture();
    insert_historical_decision_fixture(&mut repo, &running);
    let (_, work) = repo.read_change_fixture(&p(), &running.id).unwrap();
    let mut replacement = work
        .actions
        .execution(&ActionExecutionId::from("action".to_string()))
        .unwrap()
        .clone();
    replacement.id = ActionExecutionId::from("replacement".to_string());
    replacement.supersedes_execution_id = Some(ActionExecutionId::from("action".to_string()));
    replacement.result_summary = None;
    repo.seed_change_domains_for_test(&p(), &running.id, &[], &[], |_, work| {
        work.actions
            .put(replacement.clone())
            .map_err(crate::error::ErrorInput::source)?;
        Ok(())
    })
    .unwrap();
    let (authority, work) = repo.read_change_fixture(&p(), &running.id).unwrap();
    let change = authority.changes.get(&running.id).unwrap();
    let records = authority.human_decisions(change, &work.actions).unwrap();
    assert_eq!(records.len(), 1);
    assert!(!records[0].effective);
    assert!(work.actions.execution(&replacement.id).is_some());
}

fn insert_historical_decision_fixture(
    repo: &mut crate::authority_storage::AuthorityRepository,
    running: &ChangeRecord,
) {
    let mut historical = running.clone();
    historical.execution_state = ExecutionState::AwaitRun;
    let receipt = AttentionResolution {
        command_id: cmd("resolve"),
        change: historical,
        decision: HumanDecision {
            execution_id: "action".into(),
            execution_revision: 0,
            resolution: "Use original interface".into(),
            original_reason: Some("Choose interface".into()),
            original_blockers: vec![],
        },
    };
    let mut raw: serde_json::Value = serde_json::from_str(
        &repo
            .db
            .query_row(
                "SELECT record_json FROM work_actions WHERE id='action'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
    )
    .unwrap();
    raw["status"] = "cancelled".into();
    raw["revision"] = 1.into();
    for step in raw["steps"].as_array_mut().unwrap() {
        step["status"] = "skipped".into();
    }
    raw["resultSummary"] = serde_json::json!({"humanDecision":{"resolution":"Use original interface","originalReason":"Choose interface","originalBlockers":[],"definitionRevision":running.frozen_definition.as_ref().map(|definition|definition.revision),"commandId":"resolve"}});
    let encoded = serde_json::to_string(&CommandOutcome::AttentionResolution(receipt)).unwrap();
    let tx = repo.db.unchecked_transaction().unwrap();
    tx.execute(
        "UPDATE work_actions SET record_json=?1 WHERE id='action'",
        [serde_json::to_string(
            &serde_json::from_value::<crate::action::ActionExecution>(raw).unwrap(),
        )
        .unwrap()],
    )
    .unwrap();
    tx.execute("INSERT INTO authority_command_receipts VALUES('authority','resolve','historical-fixture','AttentionResolution',?1)",[encoded.clone()]).unwrap();
    tx.commit().unwrap();
    let saved: String = repo
        .db
        .query_row(
            "SELECT outcome_json FROM authority_command_receipts WHERE command_id='resolve'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(saved, encoded);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&saved).unwrap()["AttentionResolution"]["change"]
            ["executionState"],
        "awaitRun"
    );
}

#[test]
fn historical_await_run_replay_projects_idle_without_rewriting_audit() {
    let (_dir, _repo, running) = fixture();
    let mut historical = running;
    historical.execution_state = ExecutionState::AwaitRun;
    for outcome in [
        CommandOutcome::Change(historical.clone()),
        CommandOutcome::Changes(vec![historical.clone()]),
    ] {
        let mut store = AuthorityStore::default();
        store.record_command(cmd("legacy"), "legacy-payload", outcome);
        let original = serde_json::to_value(&store.command_outcomes).unwrap();
        let projected = store
            .existing_command(&cmd("legacy"), "legacy-payload")
            .unwrap()
            .unwrap();
        match projected {
            CommandOutcome::Change(change) => {
                assert_eq!(change.execution_state, ExecutionState::Idle)
            }
            CommandOutcome::Changes(changes) => assert!(
                changes
                    .iter()
                    .all(|change| change.execution_state == ExecutionState::Idle)
            ),
            _ => panic!("unexpected outcome"),
        }
        assert_eq!(
            serde_json::to_value(&store.command_outcomes).unwrap(),
            original
        );
        assert!(original.to_string().contains("awaitRun"));
    }
}
