#![cfg(test)]
use super::*;

#[test]
fn startup_plan_fences_runtime_selection_in_full_and_list() {
    use crate::action::{ActionKey, ActionStatus};
    use crate::change_runtime::{CapabilityDecision, ChangeRuntimeBlocker};
    use crate::work_storage::FixtureSelection;
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let mut action = crate::action::test_support::sample_execution();
    action.project_id = p();
    action.change_id = Some(running.id.clone());
    action.session_id = None;
    action.kind = ActionKey::ApproveAndRun;
    action.source_command_id = Some("startup-original".into());
    action.steps = crate::action::startup::plan(&[]).unwrap();
    repo.db.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES(?1,?2,?1,NULL,?3)", (action.id.as_str(), running.id.as_str(), serde_json::to_string(&action).unwrap())).unwrap();
    for (status, kind, expected) in [
        (
            ActionStatus::Active,
            ActionKey::ApproveAndRun,
            CapabilityDecision::Busy {
                reason: ChangeRuntimeBlocker::ExecutionInProgress,
            },
        ),
        (
            ActionStatus::Failed,
            ActionKey::ApproveAndRun,
            CapabilityDecision::Busy {
                reason: ChangeRuntimeBlocker::ExecutionInProgress,
            },
        ),
        (
            ActionStatus::Completed,
            ActionKey::ApproveAndRun,
            CapabilityDecision::Allowed,
        ),
        (
            ActionStatus::Active,
            ActionKey::ImplementChange,
            CapabilityDecision::Allowed,
        ),
    ] {
        action.status = status;
        action.kind = kind;
        action.presentation = crate::action::ActionDefinition::registered(kind).presentation;
        action.error_code =
            (status == ActionStatus::Failed).then(|| crate::action::ErrorCode::new(90_003));
        action.steps = if kind == ActionKey::ImplementChange {
            vec![crate::action::ActionStep {
                key: "implement".into(),
                ..Default::default()
            }]
        } else {
            crate::action::startup::plan(&[]).unwrap()
        };
        repo.db
            .execute(
                "UPDATE work_actions SET record_json=?1 WHERE id=?2",
                (serde_json::to_string(&action).unwrap(), action.id.as_str()),
            )
            .unwrap();
        let authority = repo.change_snapshot(&p(), &running.id).unwrap();
        let work = repo
            .read_fixture_domains(&p(), &FixtureSelection::Change(running.id.clone()))
            .unwrap();
        let full = crate::change_runtime::ChangeRuntime::build(
            running.clone(),
            &authority,
            &Default::default(),
            &work.actions,
            &Default::default(),
            &Default::default(),
            &Default::default(),
        );
        let page = repo
            .query_change_page(
                &p(),
                &ChangeListQuery::default(),
                "test",
                &SessionStore::default(),
            )
            .unwrap();
        assert_eq!(full.capabilities.edit_runtime_selection, expected);
        assert_eq!(page.items[0].capabilities.edit_runtime_selection, expected);
        assert_eq!(
            full.capabilities.begin_implementation,
            CapabilityDecision::Allowed
        );
        assert_eq!(full.capabilities.request_ready, CapabilityDecision::Allowed);
        assert_eq!(page.items[0].capabilities, full.capabilities);
    }
}

#[test]
fn safely_abandoned_accept_is_history_in_full_and_list() {
    use crate::acceptance::{AcceptProgress, AcceptStep};
    use crate::authority::ReceiptState;
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let (ready, basis) = ready_with_basis(&mut repo, &running);
    let lease = repo.acquire_writer_lease(&p(), "owner").unwrap();
    let mut progress = AcceptProgress::new(
        p(),
        ready.id.clone(),
        ready.revision,
        "accept:history".into(),
    );
    progress.presented_basis = Some(basis);
    for step in AcceptStep::ALL {
        let key = match step {
            AcceptStep::ArchiveOpenSpec => "archive-openspec",
            AcceptStep::CommitWorktree => "commit-worktree",
            AcceptStep::FastForwardDestination => "fast-forward-destination",
            AcceptStep::StopChangeSessions => "stop-change-sessions",
            AcceptStep::CleanupWorktree => "cleanup-worktree",
        };
        let receipt = repo
            .prepare_change_effect(
                c(&format!("accept:history:{key}")),
                &lease,
                &ready.id,
                format!(
                    "accept|{}|{}|{}|accept:history|{key}",
                    p().as_str(),
                    ready.id.as_str(),
                    ready.revision
                ),
            )
            .unwrap();
        repo.update_change(&p(), &ready.id, &[], &[], |store| {
            store
                .settle_change_effect(
                    &receipt.id,
                    &lease,
                    &ready.id,
                    ReceiptState::Failed,
                    Some("abandoned".into()),
                )
                .map_err(Into::into)
        })
        .unwrap();
        progress.step_mut(step).unwrap().receipt_id = Some(receipt.id);
    }
    progress.abandon_unfinished_steps("abandoned");
    repo.update_change(&p(), &ready.id, &[], &[], |store| {
        store.set_accept_progress(progress).map_err(Into::into)
    })
    .unwrap();
    repo.release_writer_lease(&lease).unwrap();
    let authority = repo.change_snapshot(&p(), &ready.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        ready,
        &authority,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert!(matches!(
        full.state,
        crate::change_runtime::ChangeRuntimeState::Ready {
            acceptance: crate::change_runtime::ReadyRuntimeActivity::AwaitingHuman
        }
    ));
    assert_eq!(page.items[0].state, full.state);
    assert_eq!(page.items[0].capabilities, full.capabilities);
}

#[test]
fn exact_historical_action_and_current_facts_share_one_snapshot_without_other_history() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let mut selected = crate::action::test_support::sample_execution();
    selected.id = "selected-history".to_string().into();
    selected.project_id = p();
    selected.change_id = Some(running.id.clone());
    selected.complete();
    let scope = crate::work_storage::FixtureSelection::Change(running.id.clone());
    repo.seed_domains_for_test(&p(), &scope, |work| {
        work.actions
            .put(selected.clone())
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    repo.db.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES('unrelated',?1,'unrelated',NULL,?2)", (running.id.as_str(), r#"{"kind":"acceptChange","status":"failed","steps":[{"detail":"historical payload"}]}"#)).unwrap();
    let sessions = crate::session::SessionStore::default();
    let (read, current) = repo
        .observe_historical_action(&p(), &selected.id, &sessions)
        .unwrap();
    assert_eq!(read, selected);
    let control = current.unwrap().unwrap();
    assert_eq!(control.projection.change.revision, running.revision);
    repo.db
        .execute(
            "UPDATE change_definitions SET documents_json='{}' WHERE change_id=?1",
            [running.id.as_str()],
        )
        .unwrap();
    let (read, current) = repo
        .observe_historical_action(&p(), &selected.id, &sessions)
        .unwrap();
    assert_eq!(read, selected);
    assert!(matches!(current, Some(Ok(_))));
}

#[test]
fn board_summary_does_not_decode_historical_action_or_unrelated_effect_payload() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    repo.db.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES('history',?1,'history',NULL,?2)", (running.id.as_str(), r#"{"kind":"acceptChange","status":"failed","steps":[{"diagnostic":{"large":"history"}}]}"#)).unwrap();
    repo.db.execute("INSERT INTO effect_receipts(id,project_id,change_id,lease_json,description,state,result) VALUES('historical',?1,?2,'{}','unrelated historical effect','Settled','opaque result')", (p().as_str(), running.id.as_str())).unwrap();
    repo.db
        .execute(
            "UPDATE changes SET definition_revision_json=?1 WHERE id=?2",
            (r#"{"approved":true}"#, running.id.as_str()),
        )
        .unwrap();
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(
        serde_json::to_value(&page.items[0])
            .unwrap()
            .get("acceptProgress")
            .is_none()
    );
    assert!(
        !repo
            .has_stoppable_changes(&p(), &Default::default(), &SessionStore::default())
            .unwrap()
    );
    let mut sessions = crate::session::SessionStore::default();
    let session = sessions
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
        .begin_turn(
            "turn:active".to_string().into(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    sessions
        .admit_human_anchor(
            &session.id,
            &"turn:active".to_string().into(),
            "human",
            crate::session::SessionAnchorKind::UserMessage,
            crate::session::SessionMessageSource::Composer,
            "Continue",
        )
        .unwrap();
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery {
                stage: Some(Stage::Done),
                ..Default::default()
            },
            "test",
            &sessions,
        )
        .unwrap();
    assert!(page.items.is_empty());
    assert!(
        repo.has_stoppable_changes(&p(), &Default::default(), &sessions)
            .unwrap()
    );

    let (_other_dir, mut ready_repo, draft) = super::repo();
    let running = run(&mut ready_repo, &draft);
    let (ready, presented_basis) = ready_with_basis(&mut ready_repo, &running);
    let accept_lease = ready_repo
        .acquire_writer_lease(&p(), "accept-owner")
        .unwrap();
    let receipt = ready_repo
        .prepare_change_effect(
            c("accept-effect"),
            &accept_lease,
            &ready.id,
            "accept effect".into(),
        )
        .unwrap();
    let mut progress = crate::acceptance::AcceptProgress::new(
        p(),
        ready.id.clone(),
        ready.revision,
        "accept:test".into(),
    );
    progress.presented_basis = Some(presented_basis);
    let step = progress
        .step_mut(crate::acceptance::AcceptStep::ArchiveOpenSpec)
        .unwrap();
    step.state = crate::acceptance::AcceptStepState::Active;
    step.receipt_id = Some(receipt.id);
    ready_repo
        .update_change(&p(), &ready.id, &[], &[], |store| {
            store.set_accept_progress(progress).map_err(Into::into)
        })
        .unwrap();
    let authority = ready_repo.change_snapshot(&p(), &ready.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        ready.clone(),
        &authority,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let page = ready_repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert_eq!(page.items[0].state, full.state);
    assert_eq!(page.items[0].integrity, full.integrity);
    assert_eq!(page.items[0].capabilities, full.capabilities);

    ready_repo
        .update_change(&p(), &ready.id, &[], &[], |store| {
            let mut progress = store.accept_progress(&ready.id).unwrap();
            progress.failed = true;
            progress.failure = Some("outcome unknown".into());
            for step in &mut progress.steps {
                step.state = crate::acceptance::AcceptStepState::Failed;
                step.error = Some("outcome unknown".into());
            }
            store.set_accept_progress(progress).map_err(Into::into)
        })
        .unwrap();
    let authority = ready_repo.change_snapshot(&p(), &ready.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        ready.clone(),
        &authority,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let page = ready_repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert!(matches!(
        full.state,
        crate::change_runtime::ChangeRuntimeState::Ready {
            acceptance: crate::change_runtime::ReadyRuntimeActivity::Recoverable { .. }
        }
    ));
    assert_eq!(page.items[0].state, full.state);

    let (_recovery_dir, mut recovery_repo, draft) = super::repo();
    let running = run(&mut recovery_repo, &draft);
    let basis = WorkspaceRecoveryBasis {
        change_revision: running.revision,
        attempt_id: running.attempt_id.clone().unwrap(),
        workspace_id: running.workspace.id.clone().unwrap(),
        workspace_revision: running.workspace.revision,
        worktree_path: std::env::temp_dir().join("managed/workspace").to_string_lossy().into_owned(),
        branch: "sdable/workspace".into(),
        commit: "b".repeat(40),
        material_basis: "approved recovery".into(),
    };
    let lease = recovery_repo.acquire_writer_lease(&p(), "owner").unwrap();
    recovery_repo
        .prepare_workspace_recovery(&p(), &running.id, c("recovery"), &basis, &lease)
        .unwrap();
    let authority = recovery_repo.change_snapshot(&p(), &running.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        running,
        &authority,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let page = recovery_repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert_eq!(page.items[0].state, full.state);
    assert_eq!(page.items[0].integrity, full.integrity);
    assert_eq!(page.items[0].capabilities, full.capabilities);

    let (_many_dir, mut many_repo, _) = super::repo();
    for (i, stage) in ["Draft", "Running", "Ready", "Done", "Cancelled"]
        .iter()
        .enumerate()
    {
        let change = many_repo
            .create_change(
                &p(),
                c(&format!("stage:{i}")),
                CreateChangeInput {
                    title: format!("Stage {i}"),
                    description: "summary".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        many_repo
            .db
            .execute(
                "UPDATE changes SET stage=?1 WHERE id=?2",
                (*stage, change.id.as_str()),
            )
            .unwrap();
        for n in 0..10 {
            let id = format!("history:{i}:{n}");
            many_repo.db.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES(?1,?2,?1,NULL,?3)", (&id, change.id.as_str(), r#"{"kind":"acceptChange","status":"needsInput","steps":[{"diagnostic":{"detail":"history"}}]}"#)).unwrap();
        }
    }
    let page = many_repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert_eq!(page.items.len(), 6);
}

#[test]
fn summary_pages_skip_material_bodies_and_keep_exact_lifecycle_fences() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let ready = ready(&mut repo, &running);
    repo.commit_rework(&p(), &draft.id, c("summary-rework"), ready.revision)
        .unwrap();
    let scope = repo.change_snapshot(&p(), &draft.id).unwrap();
    let current = repo.change(&p(), &draft.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        current,
        &scope,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    // Empty documents are valid. Keep valid JSON but corrupt the typed specs list.
    repo.db
        .execute(
            r#"UPDATE change_definitions SET documents_json='{"specs":{}}' WHERE change_id=?1"#,
            [draft.id.as_str()],
        )
        .unwrap();
    assert!(repo.change(&p(), &draft.id).is_err());
    assert!(
        matches!(repo.change_snapshot(&p(), &draft.id), Err(AuthorityError::UnsupportedContentFormat(id)) if id == draft.id)
    );
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery {
                limit: 1,
                ..Default::default()
            },
            "test",
            &SessionStore::default(),
        )
        .unwrap()
        .items;
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].state, full.state);
    assert_eq!(page[0].capabilities, full.capabilities);
    let serialized = serde_json::to_value(&page[0]).unwrap();
    for field in [
        "description",
        "requirements",
        "definitionDocuments",
        "specImpacts",
    ] {
        assert!(serialized["change"].get(field).is_none());
    }
    assert!(page[0].change.has_description);
    let result = repo
        .query_change_page(
            &p(),
            &ChangeListQuery {
                limit: 1,
                ..Default::default()
            },
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert!(result.next_cursor.is_none());
    assert!(
        repo.query_change_page(
            &p(),
            &ChangeListQuery {
                limit: 201,
                ..Default::default()
            },
            "test",
            &SessionStore::default(),
        )
        .is_err()
    );
}

#[test]
fn detail_read_classifies_stored_json_but_keeps_database_failures_distinct() {
    let (_dir, repo, change) = repo();
    repo.db
        .execute_batch("PRAGMA ignore_check_constraints=ON")
        .unwrap();
    repo.db
        .execute(
            "UPDATE change_definitions SET documents_json='{' WHERE change_id=?1",
            [change.id.as_str()],
        )
        .unwrap();
    let malformed = match repo.change_snapshot(&p(), &change.id) {
        Err(error) => error,
        Ok(_) => panic!("malformed stored JSON was accepted"),
    };
    assert!(matches!(
        malformed.root_failure(),
        AuthorityError::UnsupportedContentFormat(id) if id == &change.id
    ));
    assert!(
        crate::error::ScopedError::from(malformed).diagnostic_data()["sources"]
            .to_string()
            .contains("EOF while parsing")
    );
    repo.db
        .execute_batch("DROP TABLE change_definitions")
        .unwrap();
    let unavailable = match repo.change_snapshot(&p(), &change.id) {
        Err(error) => error,
        Ok(_) => panic!("missing Authority table was accepted"),
    };
    assert!(matches!(
        unavailable.root_failure(),
        AuthorityError::Persistence(_)
    ));
    assert!(
        crate::error::ScopedError::from(unavailable).diagnostic_data()["sources"]
            .to_string()
            .contains("no such table: change_definitions")
    );
}

#[test]
fn summary_payload_and_query_plan_stay_bounded_with_large_definition_history() {
    let (_dir, mut repo, _) = repo();
    for n in 0..219 {
        repo.create_change(
            &p(),
            c(&format!("load-{n}")),
            CreateChangeInput {
                title: format!("History {n}"),
                description: "x".repeat(16_384),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let documents = serde_json::json!({"proposal":"x".repeat(65_536),"specs":[],"design":"design","tasks":"tasks"});
    repo.db
        .execute(
            "UPDATE change_definitions SET documents_json=?1",
            [documents.to_string()],
        )
        .unwrap();
    let started = std::time::Instant::now();
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    let mut largest_page = 0;
    loop {
        let page = repo
            .query_change_page(
                &p(),
                &ChangeListQuery {
                    cursor,
                    limit: 100,
                    ..Default::default()
                },
                "test",
                &SessionStore::default(),
            )
            .unwrap();
        largest_page = largest_page.max(serde_json::to_vec(&page.items).unwrap().len());
        for item in page.items {
            assert!(seen.insert(item.change.id.as_str().to_string()));
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen.len(), 220);
    assert!(
        largest_page < 200_000,
        "summary payload must not contain 16KB stories or 64KB Definitions"
    );
    let plan: String = repo
        .db
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM changes WHERE id>?1 ORDER BY id LIMIT 100",
            [""],
            |row| row.get(3),
        )
        .unwrap();
    assert!(plan.contains("sqlite_autoindex_changes_1"), "{plan}");
    println!(
        "Authority list load: 220 Changes, 64KiB Definition + 16KiB description each; max page {largest_page} bytes; {:?}",
        started.elapsed()
    );
}

#[test]
fn event_history_preserves_review_versions_and_checks_project() {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let ready = ready(&mut repo, &running);
    let first = repo
        .save_review_draft(
            &p(),
            &draft.id,
            "candidate",
            ready.review_revision,
            review::ReviewComments {
                overall: "first".into(),
                ..Default::default()
            },
            c("review-first"),
        )
        .unwrap();
    repo.save_review_draft(
        &p(),
        &draft.id,
        "candidate",
        first.draft_version,
        review::ReviewComments {
            overall: "corrected".into(),
            ..Default::default()
        },
        c("review-second"),
    )
    .unwrap();
    drop(repo);
    let repo = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    let history = repo
        .change_history(&p(), &draft.id, &Default::default())
        .unwrap();
    assert_eq!(
        history
            .items
            .iter()
            .filter(|r| r.kind == "definitionConfirmed")
            .count(),
        1
    );
    let reviews = history
        .items
        .iter()
        .filter(|r| r.kind == "reviewSaved")
        .collect::<Vec<_>>();
    assert_eq!(reviews.len(), 2);
    let first_detail = repo
        .change_history_detail(
            &p(),
            &draft.id,
            &reviews[0].event_id,
            history.history_version,
        )
        .unwrap();
    let second_detail = repo
        .change_history_detail(
            &p(),
            &draft.id,
            &reviews[1].event_id,
            history.history_version,
        )
        .unwrap();
    assert_eq!(
        first_detail.applicability,
        crate::change_history::HistoryApplicability::Historical
    );
    assert_eq!(
        second_detail.applicability,
        crate::change_history::HistoryApplicability::Current
    );
    let crate::change_history::HistoryData::ReviewSaved {
        review: original, ..
    } = first_detail.data
    else {
        panic!("expected review");
    };
    let crate::change_history::HistoryData::ReviewSaved {
        review: replacement,
        supersedes_revision,
    } = second_detail.data
    else {
        panic!("expected review");
    };
    assert_eq!(original.comments.overall, "first");
    assert_eq!(replacement.comments.overall, "corrected");
    assert_eq!(supersedes_revision, Some(original.revision));
    assert!(
        repo.change_history(
            &ProjectId::from("other".to_string()),
            &draft.id,
            &Default::default()
        )
        .is_err()
    );
}

#[test]
fn exact_action_outcome_facts_do_not_hydrate_evidence_body_or_neighbour_gate() {
    use crate::action::{ActionDefinition, ActionKey};
    use crate::candidate_gate::{CandidateGateOutcome, CandidateGateResult};
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let attempt = running.attempt_id.clone().unwrap();
    let mut gate_action = crate::action::test_support::sample_execution();
    let definition = ActionDefinition::registered(ActionKey::VerifyCandidate);
    gate_action.id = "verify:selected".to_string().into();
    gate_action.project_id = p();
    gate_action.change_id = Some(running.id.clone());
    gate_action.attempt_id = Some(attempt.clone());
    gate_action.kind = definition.key;
    gate_action.domain = definition.domain;
    gate_action.presentation = definition.presentation;
    gate_action.steps = definition.initial_steps();
    gate_action.material_basis = Some("material:selected".into());
    gate_action.configuration_basis = Some("config:selected".into());
    gate_action.complete();
    let mut evidence_action = gate_action.clone();
    let definition = ActionDefinition::registered(ActionKey::AdmitEvidence);
    evidence_action.id = "evidence:selected".to_string().into();
    evidence_action.kind = definition.key;
    evidence_action.domain = definition.domain;
    evidence_action.presentation = definition.presentation;
    evidence_action.steps = definition.initial_steps();
    evidence_action.complete();
    let scope = crate::work_storage::FixtureSelection::Change(running.id.clone());
    let result = CandidateGateResult {
        project_id: p(),
        change_id: running.id.clone(),
        attempt_id: attempt.clone(),
        action_execution_id: gate_action.id.clone(),
        material_basis: "material:selected".into(),
        configuration_basis: "config:selected".into(),
        outcome: CandidateGateOutcome::Succeeded,
        reason: None,
    };
    repo.seed_domains_for_test(&p(), &scope, |work| {
        work.actions
            .put(gate_action.clone())
            .map_err(crate::error::ErrorInput::from)?;
        work.actions
            .put(evidence_action.clone())
            .map_err(crate::error::ErrorInput::from)?;
        work.gates.record(result.clone());
        Ok(())
    })
    .unwrap();
    repo.db.execute("INSERT INTO work_gate_results(ordinal,change_id,action_id,record_json) VALUES(999,?1,'unrelated',?2)", (running.id.as_str(), r#"{"large":"unrelated historical gate"}"#)).unwrap();
    let body = serde_json::json!({"id":"proof", "projectId":p(), "changeId":running.id, "attemptId":attempt, "sourceActionExecution":evidence_action.id, "kind":"text", "contentHash":"proof-hash", "summary":"proof observation", "content":"proof body"}).to_string();
    repo.db.execute("INSERT INTO work_evidence(id,change_id,action_id,session_id,record_json) VALUES('proof',?1,NULL,NULL,?2)", (running.id.as_str(), body)).unwrap();
    let sessions = crate::session::SessionStore::default();
    let (_, gate) = repo
        .observe_historical_action(&p(), &gate_action.id, &sessions)
        .unwrap();
    assert!(gate.unwrap().unwrap().selected_gate_result);
    let (_, evidence) = repo
        .observe_historical_action(&p(), &evidence_action.id, &sessions)
        .unwrap();
    assert!(evidence.unwrap().unwrap().selected_evidence_result);
}

#[test]
fn earlier_revision_accept_plan_is_history_in_full_and_list() {
    let (_dir, mut repo, draft) = super::repo();
    let running = run(&mut repo, &draft);
    let (first_ready, presented_basis) = ready_with_basis(&mut repo, &running);
    let mut progress = crate::acceptance::AcceptProgress::new(
        p(),
        first_ready.id.clone(),
        first_ready.revision,
        "accept:previous-ready".into(),
    );
    progress.presented_basis = Some(presented_basis);
    progress.failed = true;
    progress.failure = Some("previous Ready revision".into());
    repo.update_change(&p(), &first_ready.id, &[], &[], |store| {
        store.set_accept_progress(progress).map_err(Into::into)
    })
    .unwrap();
    let reworked = repo
        .commit_rework(
            &p(),
            &first_ready.id,
            c("rework-after-accept"),
            first_ready.revision,
        )
        .unwrap();
    let (second_ready, _) = repo
        .update_change(&p(), &reworked.id, &[c("ready-second")], &[], |store| {
            store
                .form_ready_with_review_fixture_and_basis(
                    &p(),
                    &reworked.id,
                    c("ready-second"),
                    reworked.revision,
                    reworked.attempt_id.clone().unwrap(),
                    "second candidate".into(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let authority = repo.change_snapshot(&p(), &second_ready.id).unwrap();
    let full = crate::change_runtime::ChangeRuntime::build(
        second_ready,
        &authority,
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery::default(),
            "test",
            &SessionStore::default(),
        )
        .unwrap();
    assert!(full.accept_progress.is_none());
    assert!(matches!(
        full.state,
        crate::change_runtime::ChangeRuntimeState::Ready {
            acceptance: crate::change_runtime::ReadyRuntimeActivity::AwaitingHuman
        }
    ));
    assert_eq!(page.items[0].state, full.state);
    assert_eq!(page.items[0].capabilities, full.capabilities);
}
