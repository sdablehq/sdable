#![cfg(test)]
mod receipt_recovery;
use super::*;
use crate::{
    action::{
        ActionActor, ActionDefinition, ActionKey, ActionStatus, ActionStep, ActionStepStatus,
        commit::ActionPostcondition,
    },
    authority::{AttemptId, CommandId, CreateChangeInput},
    candidate_gate::CandidateGateOutcome,
    evidence::{
        EvidenceBindingInput, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
        review::BindingVerdict,
    },
    session::{SessionId, TurnId},
};

fn project() -> ProjectId {
    "p".to_string().into()
}
fn change() -> ChangeId {
    "c".to_string().into()
}
fn attempt() -> AttemptId {
    "attempt".to_string().into()
}
fn database() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    initialize_schema(&db).unwrap();
    crate::project_storage::bind_new_database_owner(&mut db, &project()).unwrap();
    authority_fixture(&db);
    db.execute_batch(round_blockers::SCHEMA).unwrap();
    project_owner::scope_round_rows(&db, None).unwrap();
    project_owner::scope_remaining_rows(&db, None).unwrap();
    db.pragma_update(None, "user_version", 48).unwrap();
    db
}
fn authority_fixture(db: &Connection) {
    db.execute_batch(
        "CREATE TABLE changes(id TEXT PRIMARY KEY,stage TEXT);
        CREATE TABLE change_cleanup_progress(project_id TEXT,change_id TEXT,result_json TEXT);
        INSERT INTO changes VALUES('c','Running'),('other','Running');",
    )
    .unwrap();
}

#[test]
fn sqlite_read_failure_keeps_native_source_through_work_boundary() {
    let db = database();
    db.execute_batch("DROP TABLE work_actions").unwrap();
    let tx = db.unchecked_transaction().unwrap();
    let error = read_fixture_domains(&tx, &project(), &FixtureSelection::Project).unwrap_err();
    assert!(error.find_source::<rusqlite::Error>().is_some());
    let scoped = crate::error::ErrorScope::named("changeAuthorityRejected").capture(error);
    assert!(
        scoped.diagnostic_data()["sources"]
            .to_string()
            .contains("no such table: work_actions")
    );
}
fn action(
    project: &ProjectId,
    change: Option<&ChangeId>,
    id: &str,
    kind: ActionKey,
) -> ActionExecution {
    let definition = ActionDefinition::registered(kind);
    ActionExecution {
        id: id.to_string().into(),
        project_id: project.clone(),
        change_id: change.cloned(),
        attempt_id: matches!(kind, ActionKey::ImplementChange)
            .then(|| "attempt".to_string().into()),
        session_id: Some("session".to_string().into()),
        domain: definition.domain,
        actor: ActionActor::Human,
        kind,
        title: "operation".into(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 10,
        updated_at_ms: 10,
        deadline_at_ms: 1000,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .enumerate()
            .map(|(index, key)| ActionStep {
                key: (*key).into(),
                status: if index == 0 {
                    ActionStepStatus::Active
                } else {
                    ActionStepStatus::Pending
                },
                ..Default::default()
            })
            .collect(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}
fn gate_result(
    project: &ProjectId,
    change: &ChangeId,
    outcome: CandidateGateOutcome,
) -> CandidateGateResult {
    CandidateGateResult {
        project_id: project.clone(),
        change_id: change.clone(),
        attempt_id: attempt(),
        action_execution_id: "gate".to_string().into(),
        material_basis: "basis".into(),
        configuration_basis: "configuration".into(),
        outcome,
        reason: None,
    }
}

#[test]
fn caller_rollback_keeps_all_work_and_business_writes_atomic() {
    let mut db = database();
    db.execute_batch("CREATE TABLE business(value INTEGER);")
        .unwrap();
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    {
        let tx = db.transaction().unwrap();
        let before = read_fixture_domains(&tx, &p, &scope).unwrap();
        let mut after = before.clone();
        after
            .actions
            .put(action(&p, Some(&c), "a", ActionKey::DefineChange))
            .unwrap();
        write_fixture_domains(&tx, &p, &scope, &before, &after).unwrap();
        tx.execute("INSERT INTO business VALUES(1)", []).unwrap();
        tx.rollback().unwrap();
    }
    let tx = db.transaction().unwrap();
    assert!(
        read_fixture_domains(&tx, &p, &scope)
            .unwrap()
            .actions
            .executions
            .is_empty()
    );
    assert_eq!(
        tx.query_row("SELECT COUNT(*) FROM business", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(tx);
    assert!(read_fixture_domains(&db, &p, &scope).is_err());
    assert!(
        write_fixture_domains(
            &db,
            &p,
            &scope,
            &FixtureDomains::default(),
            &FixtureDomains::default()
        )
        .is_err()
    );
}

#[test]
fn change_and_action_scopes_preserve_other_changes_and_unbound_actions() {
    let mut db = database();
    let p = project();
    let c = change();
    let other: ChangeId = "other".to_string().into();
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Project).unwrap();
    let mut after = before.clone();
    after
        .actions
        .put(action(&p, Some(&c), "one", ActionKey::DefineChange))
        .unwrap();
    after
        .actions
        .put(action(&p, Some(&other), "two", ActionKey::DefineChange))
        .unwrap();
    after
        .actions
        .put(action(&p, None, "unbound", ActionKey::DefineChange))
        .unwrap();
    after.gates.replace_gate(
        p.clone(),
        Some(CandidateGate::new(vec!["test".into()]).unwrap()),
    );
    write_fixture_domains(&tx, &p, &FixtureSelection::Project, &before, &after).unwrap();
    let scope = FixtureSelection::Change(c.clone());
    let before = read_fixture_domains(&tx, &p, &scope).unwrap();
    assert_eq!(before.actions.executions.len(), 1);
    let mut next = before.clone();
    next.actions.executions.clear();
    write_fixture_domains(&tx, &p, &scope, &before, &next).unwrap();
    let project_work = read_fixture_domains(&tx, &p, &FixtureSelection::Project).unwrap();
    assert_eq!(project_work.actions.executions.len(), 2);
    let unbound = read_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Action("unbound".to_string().into()),
    )
    .unwrap();
    assert_eq!(unbound.actions.executions.len(), 1);
    assert!(unbound.gates.gate(&p).is_some());
    let mut invalid = next.clone();
    invalid.gates.replace_gate(p.clone(), None);
    assert!(write_fixture_domains(&tx, &p, &scope, &next, &invalid).is_err());
    let mut invalid = next.clone();
    invalid
        .actions
        .put(action(&p, Some(&other), "bad", ActionKey::DefineChange))
        .unwrap();
    assert!(write_fixture_domains(&tx, &p, &scope, &next, &invalid).is_err());
    assert!(
        write_fixture_domains(
            &tx,
            &p,
            &FixtureSelection::Project,
            &FixtureDomains::default(),
            &FixtureDomains::default()
        )
        .is_err()
    );
}

#[test]
fn proof_graph_reviews_empty_command_and_candidate_receipts_round_trip() {
    let mut db = database();
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &scope).unwrap();
    let mut after = before.clone();
    let provenance = EvidenceProvenance {
        source: EvidenceSource::AgentReport,
        source_action_execution: None,
    };
    let result = after
        .evidence
        .submit_evidence(
            &p,
            &c,
            &attempt(),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Text,
                content: "observed proof".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "R".into(),
                applicability_rationale: "applies".into(),
                limitations: vec!["bounded".into()],
            }],
            "basis".into(),
            provenance.clone(),
            "submit".into(),
        )
        .unwrap();
    after
        .evidence
        .bind_evidence(
            &p,
            &c,
            &attempt(),
            &result.evidence.id,
            vec![],
            "basis".into(),
            provenance.clone(),
            "empty-binding".into(),
        )
        .unwrap();
    let input = after
        .evidence
        .review_input(&p, &c, &attempt(), "basis", vec![], 1);
    let session = SessionId::from("review".to_string());
    after
        .evidence
        .begin_review(
            session.clone(),
            "review-action".to_string().into(),
            "ready:review".into(),
            input,
        )
        .unwrap();
    let review = after.evidence.reviews.get_mut(&session).unwrap();
    review.verdicts = Some(vec![BindingVerdict {
        binding_id: result.bindings[0].id.clone(),
        approved: false,
        reason: "missing coverage".into(),
    }]);
    review.failure = Some("transport failed after assessment".into());
    after
        .candidates
        .seal_with_review_fixture(
            &p,
            &c,
            &attempt(),
            "basis".into(),
            vec![],
            &after.evidence,
            "seal".into(),
        )
        .unwrap();
    let changes = write_fixture_domains(&tx, &p, &scope, &before, &after).unwrap();
    assert!(
        changes
            .iter()
            .any(|change| matches!(change, WorkChange::Review(_)))
    );
    let mut loaded = read_fixture_domains(&tx, &p, &scope).unwrap();
    assert_eq!(
        records::json(&loaded.evidence).unwrap(),
        records::json(&after.evidence).unwrap()
    );
    assert_eq!(
        records::json(&loaded.candidates).unwrap(),
        records::json(&after.candidates).unwrap()
    );
    assert!(
        loaded
            .evidence
            .bind_evidence(
                &p,
                &c,
                &attempt(),
                &result.evidence.id,
                vec![],
                "basis".into(),
                provenance.clone(),
                "empty-binding".into()
            )
            .unwrap()
            .is_empty()
    );
    assert!(
        loaded
            .evidence
            .bind_evidence(
                &p,
                &c,
                &attempt(),
                &result.evidence.id,
                vec![],
                "changed".into(),
                provenance,
                "empty-binding".into()
            )
            .is_err()
    );
    delete_change(&tx, &p, &c).unwrap();
    let deleted = read_fixture_domains(&tx, &p, &scope).unwrap();
    assert!(deleted.evidence.command_payloads.is_empty());
    assert!(deleted.evidence.reviews.is_empty());
    assert!(deleted.candidates.command_payloads.is_empty());
}

#[test]
fn duplicate_gate_results_keep_order_and_project_scope_isolation() {
    let mut db = database();
    let p = project();
    let c = change();
    let p2: ProjectId = "p2".to_string().into();
    let tx = db.transaction().unwrap();
    for owner in [&p] {
        let before = read_fixture_domains(&tx, owner, &FixtureSelection::Project).unwrap();
        let mut after = before.clone();
        after
            .actions
            .put(action(
                owner,
                Some(&c),
                "shared-id",
                ActionKey::DefineChange,
            ))
            .unwrap();
        after
            .gates
            .record(gate_result(owner, &c, CandidateGateOutcome::Succeeded));
        after
            .gates
            .record(gate_result(owner, &c, CandidateGateOutcome::Failed));
        after
            .gates
            .record(gate_result(owner, &c, CandidateGateOutcome::Failed));
        write_fixture_domains(&tx, owner, &FixtureSelection::Project, &before, &after).unwrap();
    }
    let loaded = read_fixture_domains(&tx, &p, &FixtureSelection::Project).unwrap();
    assert_eq!(loaded.gates.results.len(), 3);
    assert_eq!(
        loaded.gates.results[0].outcome,
        CandidateGateOutcome::Succeeded
    );
    assert_eq!(
        loaded.gates.results[2].outcome,
        CandidateGateOutcome::Failed
    );
    assert!(
        !loaded
            .gates
            .has_success(&p, &c, &attempt(), "basis", "configuration")
    );
    delete_change(&tx, &p, &c).unwrap();
    assert!(
        read_fixture_domains(&tx, &p, &FixtureSelection::Project)
            .unwrap()
            .actions
            .executions
            .is_empty()
    );
    assert!(read_fixture_domains(&tx, &p2, &FixtureSelection::Project).is_err());
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Project).unwrap();
    let mut after = before.clone();
    after
        .gates
        .record(gate_result(&p, &c, CandidateGateOutcome::Succeeded));
    write_fixture_domains(&tx, &p, &FixtureSelection::Project, &before, &after).unwrap();
    assert_eq!(
        tx.query_row(
            "SELECT ordinal FROM work_gate_results",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        3
    );
    let mut foreign = before.clone();
    foreign
        .actions
        .put(action(&p2, Some(&c), "bad", ActionKey::DefineChange))
        .unwrap();
    assert!(write_fixture_domains(&tx, &p, &FixtureSelection::Project, &after, &foreign).is_err());
}

#[test]
fn stale_snapshot_and_pending_only_deletion_are_checked() {
    let mut db = database();
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &scope).unwrap();
    let mut after = before.clone();
    after
        .actions
        .prepare_commit(ActionCommit {
            execution: action(&p, Some(&c), "pending", ActionKey::DefineChange),
            postcondition: ActionPostcondition::DefinitionTurn {
                turn_id: "turn".to_string().into(),
            },
        })
        .unwrap();
    write_fixture_domains(&tx, &p, &scope, &before, &after).unwrap();
    assert!(write_fixture_domains(&tx, &p, &scope, &before, &after).is_err());
    delete_change(&tx, &p, &c).unwrap();
    assert!(
        read_fixture_domains(&tx, &p, &scope)
            .unwrap()
            .actions
            .pending_commits()
            .is_empty()
    );
}

#[test]
fn sql_failure_after_first_entity_is_rolled_back_by_caller() {
    let mut db = database();
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    db.execute_batch("CREATE TRIGGER reject_pending BEFORE INSERT ON work_pending_commits BEGIN SELECT RAISE(ABORT,'injected storage failure'); END;").unwrap();
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &scope).unwrap();
    let mut after = before.clone();
    after
        .actions
        .put(action(&p, Some(&c), "saved-first", ActionKey::DefineChange))
        .unwrap();
    after
        .actions
        .prepare_commit(ActionCommit {
            execution: action(&p, Some(&c), "pending", ActionKey::DefineChange),
            postcondition: ActionPostcondition::DefinitionTurn {
                turn_id: "turn".to_string().into(),
            },
        })
        .unwrap();
    assert!(
        write_fixture_domains(&tx, &p, &scope, &before, &after)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("injected storage failure")
    );
    assert_eq!(
        tx.query_row("SELECT COUNT(*) FROM work_actions", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    tx.rollback().unwrap();
    let tx = db.transaction().unwrap();
    assert!(
        read_fixture_domains(&tx, &p, &scope)
            .unwrap()
            .actions
            .executions
            .is_empty()
    );
}

#[test]
fn same_identity_cannot_replace_an_unloaded_change() {
    let mut db = database();
    let p = project();
    let c = change();
    let other: ChangeId = "other".to_string().into();
    let tx = db.transaction().unwrap();
    let first_scope = FixtureSelection::Change(c.clone());
    let before = read_fixture_domains(&tx, &p, &first_scope).unwrap();
    let mut after = before.clone();
    after
        .actions
        .put(action(&p, Some(&c), "identity", ActionKey::DefineChange))
        .unwrap();
    write_fixture_domains(&tx, &p, &first_scope, &before, &after).unwrap();
    let scope = FixtureSelection::Change(other.clone());
    let before = read_fixture_domains(&tx, &p, &scope).unwrap();
    let mut next = before.clone();
    next.actions
        .put(action(
            &p,
            Some(&other),
            "identity",
            ActionKey::DefineChange,
        ))
        .unwrap();
    assert!(
        write_fixture_domains(&tx, &p, &scope, &before, &next)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("outside this scope")
    );
    assert_eq!(
        read_fixture_domains(&tx, &p, &first_scope)
            .unwrap()
            .actions
            .execution(&"identity".to_string().into())
            .unwrap()
            .change_id
            .as_ref(),
        Some(&c)
    );
}

#[test]
fn late_results_cannot_cross_cleanup_deleted_or_wrong_project_owner() {
    let mut db = database();
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    for state in ["cleanup", "cancelled", "removed", "foreign"] {
        let tx = db.transaction().unwrap();
        let before = read_fixture_domains(&tx, &p, &scope).unwrap();
        match state {
            "cleanup" => {
                tx.execute(
                    "INSERT INTO change_cleanup_progress VALUES('p','c',NULL)",
                    [],
                )
                .unwrap();
            }
            "cancelled" => {
                tx.execute("UPDATE changes SET stage='Cancelled' WHERE id='c'", [])
                    .unwrap();
            }
            "removed" => {
                tx.execute("DELETE FROM changes WHERE id='c'", []).unwrap();
            }
            "foreign" => {
                tx.execute(
                    "UPDATE project_storage_owner SET owner_project_id='different' WHERE singleton=1",
                    [],
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        let mut after = before.clone();
        after
            .actions
            .put(action(&p, Some(&c), "late", ActionKey::DefineChange))
            .unwrap();
        assert!(
            write_fixture_domains(&tx, &p, &scope, &before, &after).is_err(),
            "{state}"
        );
        tx.rollback().unwrap();
    }
}

#[test]
fn second_connection_late_action_result_cannot_recreate_deleted_change_history() {
    use crate::{
        authority::{
            CommandId, CreateChangeInput,
            cleanup::{CleanupKind, CleanupStep},
        },
        authority_storage::AuthorityRepository,
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("authority.sqlite3");
    let p = project();
    let mut owner = AuthorityRepository::create_project(&path, &p).unwrap();
    let draft = owner
        .create_change(
            &p,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "Late callback".into(),
                description: "Original".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let scope = FixtureSelection::Change(draft.id.clone());
    owner
        .seed_domains_for_test(&p, &scope, |work| {
            work.actions
                .put(action(
                    &p,
                    Some(&draft.id),
                    "old-action",
                    ActionKey::DefineChange,
                ))
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let mut late = AuthorityRepository::open_project(&path, &p).unwrap();
    let stale = late
        .read_fixture_domains(&p, &scope)
        .unwrap()
        .actions
        .execution(&"old-action".to_string().into())
        .unwrap()
        .clone();
    let progress = owner
        .update_change(&p, &draft.id, &[], &[], |store| {
            store
                .begin_cleanup(&p, &draft.id, draft.revision, CleanupKind::Delete)
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    for step in CleanupStep::ORDER {
        owner
            .update_change(&p, &draft.id, &[], &[], |store| {
                store
                    .acknowledge_cleanup_step(&progress.key(), step)
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
    }
    owner
        .update_change(&p, &draft.id, &[], &[], |store| {
            store
                .finish_cleanup(&progress.key())
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let rejected = late.seed_domains_for_test(&p, &scope, |work| {
        let mut result = stale;
        result.complete();
        work.actions
            .put(result)
            .map_err(crate::error::ErrorInput::from)
    });
    assert!(rejected.is_err());
    drop(owner);
    drop(late);
    let reopened = AuthorityRepository::open_project(&path, &p).unwrap();
    assert!(
        reopened
            .read_fixture_domains(&p, &scope)
            .unwrap()
            .actions
            .execution(&"old-action".to_string().into())
            .is_none()
    );
    let history = reopened
        .change_history(&p, &draft.id, &Default::default())
        .unwrap();
    assert_eq!(history.items.len(), 1);
    assert_eq!(history.items[0].kind, "changeDeleted");
}

#[test]
fn session_scope_indexes_pending_ready_and_later_session_binding() {
    let mut db = database();
    let p = project();
    let c = change();
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Change(c.clone())).unwrap();
    let mut after = before.clone();
    let mut bound = action(&p, Some(&c), "goal", ActionKey::ImplementChange);
    bound.session_id = None;
    after.actions.put(bound.clone()).unwrap();
    write_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Change(c.clone()),
        &before,
        &after,
    )
    .unwrap();
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Change(c.clone())).unwrap();
    let mut after = before.clone();
    bound.session_id = Some("session".to_string().into());
    after.actions.put(bound.clone()).unwrap();
    after
        .actions
        .submit_ready_request(
            &bound.id,
            "ready",
            &"worker:request".to_string().into(),
            &"turn:request".to_string().into(),
            "fix: test ready message",
            15,
        )
        .unwrap();
    after
        .actions
        .prepare_commit(ActionCommit {
            execution: action(&p, Some(&c), "pending", ActionKey::DefineChange),
            postcondition: ActionPostcondition::DefinitionTurn {
                turn_id: "turn".to_string().into(),
            },
        })
        .unwrap();
    write_fixture_domains(&tx, &p, &FixtureSelection::Change(c), &before, &after).unwrap();
    let session = read_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Session("session".to_string().into()),
    )
    .unwrap();
    assert_eq!(session.actions.pending_commits().len(), 1);
    assert!(session.actions.submission(&bound.id, "ready").is_some());
    let other = read_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Session("other".to_string().into()),
    )
    .unwrap();
    assert!(other.actions.executions.is_empty());
    assert!(other.actions.pending_commits().is_empty());
}

#[test]
fn scoped_action_reads_do_not_decode_other_sessions_or_actions() {
    let mut db = database();
    let p = project();
    let c = change();
    let tx = db.transaction().unwrap();
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Change(c.clone())).unwrap();
    let mut after = before.clone();
    after
        .actions
        .put(action(&p, Some(&c), "target", ActionKey::ImplementChange))
        .unwrap();
    write_fixture_domains(&tx, &p, &FixtureSelection::Change(c), &before, &after).unwrap();
    tx.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES('other','other','other','other-session','{}')", []).unwrap();
    assert!(tx.execute("INSERT INTO work_actions(id,change_id,action_id,session_id,record_json) VALUES('target','c','target','session','{}')", []).is_err());

    let target = read_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Action("target".to_string().into()),
    )
    .unwrap();
    assert_eq!(target.actions.executions.len(), 1);
    let session = read_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Session("session".to_string().into()),
    )
    .unwrap();
    assert_eq!(session.actions.executions.len(), 1);
    assert!(
        read_fixture_domains(
            &tx,
            &p,
            &FixtureSelection::Session("other-session".to_string().into())
        )
        .is_err()
    );
}

#[test]
fn even_an_empty_database_rejects_another_project_owner() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let wrong: ProjectId = "wrong".to_string().into();
    assert!(read_fixture_domains(&tx, &wrong, &FixtureSelection::Project).is_err());
    assert!(
        write_fixture_domains(
            &tx,
            &wrong,
            &FixtureSelection::Project,
            &FixtureDomains::default(),
            &FixtureDomains::default()
        )
        .is_err()
    );
    assert!(delete_change(&tx, &wrong, &change()).is_err());
}

#[test]
fn actions_and_configuration_scopes_never_load_or_delete_proof() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let p = project();
    let mut all = FixtureDomains::default();
    all.actions
        .put(action(&p, Some(&change()), "a", ActionKey::DefineChange))
        .unwrap();
    all.gates.results.push(gate_result(
        &p,
        &change(),
        CandidateGateOutcome::Interrupted,
    ));
    write_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Project,
        &FixtureDomains::default(),
        &all,
    )
    .unwrap();
    let before = read_fixture_domains(&tx, &p, &FixtureSelection::Actions).unwrap();
    assert!(before.gates.results.is_empty());
    assert!(before.gates.gates.is_empty());
    assert!(before.evidence.evidence.is_empty());
    assert_eq!(before.actions.executions.len(), 1);
    let mut invalid = before.clone();
    invalid.gates.results = all.gates.results.clone();
    assert!(write_fixture_domains(&tx, &p, &FixtureSelection::Actions, &before, &invalid).is_err());
    write_fixture_domains(
        &tx,
        &p,
        &FixtureSelection::Actions,
        &before,
        &FixtureDomains::default(),
    )
    .unwrap();
    let config = read_fixture_domains(&tx, &p, &FixtureSelection::GateConfiguration).unwrap();
    assert!(config.actions.executions.is_empty());
    assert!(config.gates.results.is_empty());
    let mut invalid = config.clone();
    invalid.actions = all.actions.clone();
    assert!(
        write_fixture_domains(
            &tx,
            &p,
            &FixtureSelection::GateConfiguration,
            &config,
            &invalid
        )
        .is_err()
    );
    let remaining = read_fixture_domains(&tx, &p, &FixtureSelection::Project).unwrap();
    assert!(remaining.actions.executions.is_empty());
    assert_eq!(remaining.gates.results, all.gates.results);
}
