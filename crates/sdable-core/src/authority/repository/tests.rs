#![cfg(test)]
mod accept_basis;
mod accept_closing;
mod card_summary;
mod change_write;
mod definition_interaction;
mod definition_observation;
mod effect_recovery;
mod optional_revision;
mod plan_revision;
mod workspace_cleanup;
mod workspace_recovery;
use super::*;
use crate::authority_storage::AuthorityReader;
use crate::session::SessionStore;
pub(super) fn p() -> ProjectId {
    ProjectId::from("p".to_string())
}
fn c(s: &str) -> CommandId {
    CommandId::from(s.to_string())
}
pub(super) fn repo() -> (tempfile::TempDir, AuthorityRepository, ChangeRecord) {
    let dir = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let change = repo
        .create_change(
            &p(),
            c("create"),
            CreateChangeInput {
                title: "SQL lifecycle".into(),
                description: "Preserve reducer contracts".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    (dir, repo, change)
}
pub(super) fn run(repo: &mut AuthorityRepository, change: &ChangeRecord) -> ChangeRecord {
    repo.update_change(&p(), &change.id, &[c("run")], &[], |s| {
        s.begin_running_with_basis(
            &p(),
            &change.id,
            c("run"),
            change.revision,
            AttemptId::from("a".to_string()),
            change.workspace.id.clone().unwrap(),
            "main".into(),
            "basis".into(),
            "catalog".into(),
            vec![],
        )
        .map_err(crate::error::ErrorInput::from)
    })
    .unwrap()
}
#[test]
fn first_running_transition_replaces_stale_pause_without_replaying_playback() {
    use crate::work_round::WorkflowControl;

    let (dir, mut repo, draft) = repo();
    let stale = WorkflowControl::paused(draft.id.clone(), "hostRestart", 1);
    repo.save_workflow_control(&p(), &stale).unwrap();

    let running = run(&mut repo, &draft);
    drop(repo);
    let mut repo = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    assert_eq!(repo.change(&p(), &draft.id).unwrap().stage, Stage::Running);
    let started_at = running.stage_entered_at_ms.unwrap();
    assert_eq!(
        repo.read_workflow_control(&p(), &draft.id).unwrap(),
        Some(WorkflowControl::playing(draft.id.clone(), started_at))
    );

    let restarted = WorkflowControl::paused(draft.id.clone(), "hostRestart", started_at + 1);
    repo.save_workflow_control(&p(), &restarted).unwrap();
    assert_eq!(run(&mut repo, &draft).revision, running.revision);
    assert_eq!(
        repo.read_workflow_control(&p(), &draft.id).unwrap(),
        Some(restarted)
    );
}

fn ready(repo: &mut AuthorityRepository, running: &ChangeRecord) -> ChangeRecord {
    ready_with_basis(repo, running).0
}
pub(super) fn ready_with_basis(
    repo: &mut AuthorityRepository,
    running: &ChangeRecord,
) -> (ChangeRecord, crate::acceptance::AcceptPresentedBasis) {
    repo.update_change(&p(), &running.id, &[c("ready")], &[], |s| {
        s.form_ready_with_review_fixture_and_basis(
            &p(),
            &running.id,
            c("ready"),
            running.revision,
            running.attempt_id.clone().unwrap(),
            "candidate".into(),
        )
        .map_err(crate::error::ErrorInput::from)
    })
    .unwrap()
}
#[test]
fn scoped_lifecycle_review_postcondition_and_restart_preserve_facts() {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let ready = ready(&mut repo, &running);
    repo.update_change(&p(), &draft.id, &[c("review")], &[], |s| {
        s.save_review_draft(
            &p(),
            &draft.id,
            "candidate",
            ready.review_revision,
            review::ReviewComments {
                observations: Vec::new(),
                overall: "Please rework".into(),
                ..Default::default()
            },
            c("review"),
        )
    })
    .unwrap();
    let reworked = repo
        .commit_rework(&p(), &draft.id, c("rework"), ready.revision)
        .unwrap();
    let snapshot = repo.change_snapshot(&p(), &draft.id).unwrap();
    assert_eq!(
        snapshot
            .latest_rework_review(&draft.id)
            .unwrap()
            .comments
            .overall,
        "Please rework"
    );
    repo.update_change(&p(), &draft.id, &[c("resume")], &[], |s| {
        s.resume_change(&p(), &draft.id, c("resume"), reworked.revision)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    let lease = repo
        .update_project_effects(&p(), &[], &[], |s| {
            s.acquire_writer_lease(&p(), "old")
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    repo.recover_after_restart().unwrap();
    let snapshot = repo.change_snapshot(&p(), &draft.id).unwrap();
    assert!(!snapshot.lease_is_current(&lease));
    assert_eq!(
        snapshot.changes[&draft.id].execution_state,
        ExecutionState::Idle
    );
    let revision = snapshot.changes[&draft.id].revision;
    repo.recover_after_restart().unwrap();
    assert_eq!(repo.change(&p(), &draft.id).unwrap().revision, revision);
}
#[test]
fn failed_reducer_and_failed_commit_leave_change_attempt_and_receipt_unchanged() {
    let (_dir, mut repo, draft) = repo();
    let result: Result<(), crate::error::ErrorInput> =
        repo.update_change(&p(), &draft.id, &[c("fail")], &[], |s| {
            s.set_draft_observation(&p(), &draft.id, "main".into(), "new".into())
                .unwrap();
            Err("injected after mutation".into())
        });
    assert!(result.is_err());
    assert_eq!(repo.change(&p(), &draft.id).unwrap(), draft);
    repo.configure_test_writer("CREATE TEMP TRIGGER reject_attempt BEFORE INSERT ON attempts BEGIN SELECT RAISE(ABORT,'disk fault'); END;").unwrap();
    let result = repo.update_change(&p(), &draft.id, &[c("run")], &[], |s| {
        s.begin_running_with_basis(
            &p(),
            &draft.id,
            c("run"),
            0,
            AttemptId::from("a".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "base".into(),
            "catalog".into(),
            vec![],
        )
        .map_err(crate::error::ErrorInput::from)
    });
    assert!(result.is_err());
    assert_eq!(repo.change(&p(), &draft.id).unwrap(), draft);
    assert!(
        repo.read_workflow_control(&p(), &draft.id)
            .unwrap()
            .is_none()
    );
    repo.configure_test_writer("DROP TRIGGER reject_attempt")
        .unwrap();
    run(&mut repo, &draft);
}
#[test]
fn accept_finalization_commits_progress_done_and_lease_together() {
    use crate::acceptance::{AcceptProgress, AcceptStepState};
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let (ready, presented_basis) = ready_with_basis(&mut repo, &running);
    let mut progress = AcceptProgress::new(p(), draft.id.clone(), ready.revision, "accept".into());
    progress.presented_basis = Some(presented_basis);
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    let lease = repo
        .update_change(&p(), &draft.id, &[], &[], |s| {
            s.set_accept_progress(progress)?;
            s.acquire_writer_lease(&p(), "host")
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    repo.update_change(&p(), &draft.id, &[], &[], |s| {
        s.prepare_accept_finalization(&p(), &draft.id, &lease)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    repo.configure_test_writer("CREATE TEMP TRIGGER fail_done BEFORE UPDATE ON changes WHEN NEW.stage='Done' BEGIN SELECT RAISE(ABORT,'fault'); END;").unwrap();
    assert!(
        repo.update_change(&p(), &draft.id, &[], &[], |s| s
            .complete_accept_finalization(&p(), &draft.id, &lease)
            .map_err(crate::error::ErrorInput::from))
            .is_err()
    );
    assert_eq!(repo.change(&p(), &draft.id).unwrap().stage, Stage::Ready);
    repo.configure_test_writer("DROP TRIGGER fail_done")
        .unwrap();
    repo.update_change(&p(), &draft.id, &[], &[], |s| {
        s.complete_accept_finalization(&p(), &draft.id, &lease)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    let s = repo.change_snapshot(&p(), &draft.id).unwrap();
    assert!(s.accept_progress(&draft.id).unwrap().done);
    assert!(!s.lease_is_current(&lease));
    let done = &s.changes[&draft.id];
    assert_eq!(done.stage, Stage::Done);
    let (verification, _) = repo
        .change_verification_snapshot(&p(), &draft.id, done.revision)
        .unwrap();
    assert_eq!(
        verification
            .accept_progress(&draft.id)
            .unwrap()
            .presented_basis,
        s.accept_progress(&draft.id).unwrap().presented_basis
    );
}
#[test]
fn cleanup_result_survives_remove_and_incoming_context_is_revised() {
    use crate::authority::cleanup::{CleanupKind, CleanupStep};
    let (dir, mut repo, draft) = repo();
    let related = repo
        .create_change(
            &p(),
            c("related"),
            CreateChangeInput {
                title: "Related".into(),
                context_change_ids: vec![draft.id.clone()],
                ..Default::default()
            },
        )
        .unwrap();
    let mut revision = 0;
    for kind in [CleanupKind::Delete, CleanupKind::Remove] {
        let progress = repo
            .update_change(&p(), &draft.id, &[], &[], |s| {
                s.begin_cleanup(&p(), &draft.id, revision, kind)
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
        for step in CleanupStep::ORDER {
            repo.update_change(&p(), &draft.id, &[], &[], |s| {
                s.acknowledge_cleanup_step(&progress.key(), step)
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
        }
        let result = repo
            .update_change(&p(), &draft.id, &[], &[], |s| {
                s.finish_cleanup(&progress.key())
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
        revision = result.revision;
        assert_eq!(
            AuthorityReader::open_project(&dir.path().join("authority.sqlite3"), &p())
                .unwrap()
                .cleanup_request(&progress.key())
                .unwrap()
                .unwrap()
                .result,
            Some(result)
        );
    }
    assert!(repo.change(&p(), &draft.id).is_err());
    let after = repo.change(&p(), &related.id).unwrap();
    assert!(after.context_change_ids.is_empty());
    assert_eq!(after.revision, related.revision + 1);
    assert!(repo
        .db
        .query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM authority_command_receipts WHERE command_id='create')",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
}

#[test]
fn remove_clears_only_its_review_and_command_content_after_reopen() {
    use crate::authority::cleanup::{CleanupKind, CleanupStep};
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let first_ready = ready(&mut repo, &running);
    repo.save_review_draft(
        &p(),
        &draft.id,
        "candidate",
        first_ready.review_revision,
        review::ReviewComments {
            observations: Vec::new(),
            overall: "private review".into(),
            ..Default::default()
        },
        c("review-private"),
    )
    .unwrap();
    let reworked = repo
        .commit_rework(&p(), &draft.id, c("rework-private"), first_ready.revision)
        .unwrap();
    let other = repo
        .create_change(
            &p(),
            c("other-review-change"),
            CreateChangeInput {
                title: "Other".into(),
                description: "Other proof".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let other_running = repo
        .update_change(&p(), &other.id, &[c("other-run")], &[], |store| {
            store
                .begin_running_with_basis(
                    &p(),
                    &other.id,
                    c("other-run"),
                    other.revision,
                    AttemptId::from("other-attempt".to_string()),
                    other.workspace.id.clone().unwrap(),
                    "main".into(),
                    "basis".into(),
                    "catalog".into(),
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let other_ready = repo
        .update_change(&p(), &other.id, &[c("other-ready")], &[], |store| {
            store
                .form_ready_with_review_fixture(
                    &p(),
                    &other.id,
                    c("other-ready"),
                    other_running.revision,
                    other_running.attempt_id.clone().unwrap(),
                    "candidate".into(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    repo.save_review_draft(
        &p(),
        &other.id,
        "candidate",
        other_ready.review_revision,
        review::ReviewComments {
            observations: Vec::new(),
            overall: "other review".into(),
            ..Default::default()
        },
        c("review-other"),
    )
    .unwrap();
    let mut revision = reworked.revision;
    for kind in [CleanupKind::Delete, CleanupKind::Remove] {
        let progress = repo
            .update_change(&p(), &draft.id, &[], &[], |store| {
                store
                    .begin_cleanup(&p(), &draft.id, revision, kind)
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
        for step in CleanupStep::ORDER {
            repo.update_change(&p(), &draft.id, &[], &[], |store| {
                store
                    .acknowledge_cleanup_step(&progress.key(), step)
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap();
        }
        revision = repo
            .update_change(&p(), &draft.id, &[], &[], |store| {
                store
                    .finish_cleanup(&progress.key())
                    .map_err(crate::error::ErrorInput::from)
            })
            .unwrap()
            .revision;
    }
    drop(repo);
    let path = dir.path().join("authority.sqlite3");
    let mut reopened = AuthorityRepository::open_project(&path, &p()).unwrap();
    assert!(reopened.change(&p(), &draft.id).is_err());
    assert!(
        reopened
            .save_review_draft(
                &p(),
                &draft.id,
                "candidate",
                first_ready.review_revision,
                review::ReviewComments {
                    observations: Vec::new(),
                    overall: "private review".into(),
                    ..Default::default()
                },
                c("review-private")
            )
            .is_err()
    );
    let db = rusqlite::Connection::open(&path).unwrap();
    for table in ["change_reviews", "authority_command_receipts"] {
        let target: i64 = if table == "change_reviews" {
            db.query_row(
                "SELECT count(*) FROM change_reviews WHERE change_id=?1",
                [draft.id.as_str()],
                |row| row.get(0),
            )
            .unwrap()
        } else {
            db.query_row("SELECT count(*) FROM authority_command_receipts WHERE domain='review' AND command_id='review-private'", [], |row| row.get(0)).unwrap()
        };
        assert_eq!(target, 0, "{table}");
    }
    let other_count: i64 = db
        .query_row(
            "SELECT count(*) FROM change_reviews WHERE change_id=?1",
            [other.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(other_count, 1);
}

#[test]
fn observed_creation_and_command_response_commit_together() {
    let (_dir, mut repo, _) = repo();
    let input = CreateChangeInput {
        title: "Observed identity".into(),
        ..Default::default()
    };
    repo.configure_test_writer("CREATE TRIGGER reject_observation BEFORE UPDATE OF observation_json ON changes BEGIN SELECT RAISE(ABORT,'observation failure'); END;").unwrap();
    assert!(
        repo.create_change_observed(
            &p(),
            c("observed"),
            input.clone(),
            "main".into(),
            "commit".into()
        )
        .is_err()
    );
    assert_eq!(repo.change_ids_page(&p(), "", 10).unwrap().len(), 1);
    repo.configure_test_writer("DROP TRIGGER reject_observation")
        .unwrap();
    let created = repo
        .create_change_observed(
            &p(),
            c("observed"),
            input.clone(),
            "main".into(),
            "commit".into(),
        )
        .unwrap();
    let replay = repo
        .create_change_observed(&p(), c("observed"), input, "main".into(), "later".into())
        .unwrap();
    assert_eq!(created, replay);
    assert_eq!(repo.change(&p(), &created.id).unwrap(), created);
}

#[test]
fn session_admission_rejects_pending_cleanup_and_summary_preserves_unicode_empty_description() {
    let (_dir, mut repo, draft) = repo();
    repo.db
        .execute(
            "UPDATE changes SET description=?1 WHERE id=?2",
            ("\u{3000}\u{85}\t", draft.id.as_str()),
        )
        .unwrap();
    let page = repo
        .query_change_page(
            &p(),
            &ChangeListQuery {
                limit: 10,
                ..Default::default()
            },
            "test",
            &SessionStore::default(),
        )
        .unwrap()
        .items;
    assert!(!page[0].change.has_description);
    repo.update_change(&p(), &draft.id, &[], &[], |s| {
        s.begin_cleanup(
            &p(),
            &draft.id,
            draft.revision,
            crate::authority::cleanup::CleanupKind::Delete,
        )
        .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    let late = crate::work_round::WorkflowControl::paused(draft.id.clone(), "late", 1);
    let rejection = repo.save_workflow_control(&p(), &late).unwrap_err();
    assert!(matches!(
        rejection.find_source::<AuthorityError>(),
        Some(AuthorityError::CleanupConflict { request, .. }) if request.change_id == draft.id
    ));
    assert!(
        repo.validate_session_changes(&p(), Some(&draft.id), &[])
            .is_err()
    );
    assert!(
        repo.validate_session_changes(&p(), None, &[draft.id])
            .is_err()
    );
}

#[test]
fn running_definition_description_confirmation_and_projection_survive_sqlite_reload() {
    use crate::authority::definition_revision::DefinitionRevisionProposal;
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let id = &running.id;
    let round = repo
        .ensure_work_round(
            &p(),
            id,
            running.attempt_id.as_ref().unwrap(),
            &"dispatch-worker".to_owned().into(),
            1,
        )
        .unwrap();
    let context = |repository: &AuthorityRepository| {
        repository
            .round_dispatch_context(&p(), id, &round.attempt_id, &round.worker_session_id, false)
            .unwrap()
            .unwrap()
    };
    assert!(context(&repo).get("definitionChange").is_none());
    let edited = repo
        .update_change(&p(), id, &[c("edit")], &[], |s| {
            (s.save_definition_description(
                &p(),
                id,
                running.revision,
                "Revised target".into(),
                c("edit"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(edited.description, "Revised target");
    assert_eq!(edited.revision, running.revision + 1);
    assert_eq!(
        edited.frozen_definition.as_ref().unwrap().revision,
        edited.revision
    );
    assert!(edited.definition_revision.is_none());
    assert!(
        repo.update_change(&p(), id, &[c("stale-edit")], &[], |s| {
            (s.save_definition_description(
                &p(),
                id,
                running.revision,
                "Stale target".into(),
                c("stale-edit"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .is_err()
    );
    let proposal = DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(crate::session::DefinitionPreparation::revision_fixture(
            &edited,
        )),
        source_document_files: None,
        projection_metadata: Some("schema: spec-driven\n".into()),
        source_documents_fingerprint: "source-plan".into(),
        description: Some("Proposed target".into()),
        documents: Some(DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "proposal".into(),
            specs: vec![],
            design: "design".into(),
            tasks: "tasks".into(),
        }),
        spec_impacts: vec![],
        requirements: vec![],
    };
    let mut invalid = proposal.clone();
    invalid.description = Some("   ".into());
    assert!(
        repo.update_change(&p(), id, &[c("wrong-intent")], &[], |store| {
            (store.propose_definition_revision(
                &p(),
                id,
                running.frozen_definition.as_ref().unwrap().revision,
                invalid,
                c("wrong-intent"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .is_err()
    );
    assert_eq!(repo.change(&p(), id).unwrap(), edited);
    let edit_context = context(&repo).get("definitionChange").cloned();
    assert!(
        edit_context.is_some(),
        "a direct Description save is effective material"
    );
    let proposed = repo
        .update_change(&p(), id, &[c("propose")], &[], |s| {
            (s.propose_definition_revision(
                &p(),
                id,
                edited.frozen_definition.as_ref().unwrap().revision,
                proposal,
                c("propose"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let proposal_revision = proposed.definition_revision.as_ref().unwrap().revision;
    assert_eq!(
        context(&repo).get("definitionChange").cloned(),
        edit_context,
        "proposal registration does not change effective material"
    );
    assert_eq!(proposed.description, edited.description);
    assert!(
        proposed
            .definition_revision
            .as_ref()
            .unwrap()
            .proposal
            .is_some()
    );
    let path = dir.path().join("authority.sqlite3");
    assert_eq!(
        AuthorityReader::open_project(&path, &p())
            .unwrap()
            .change(id.as_str())
            .unwrap()
            .unwrap(),
        proposed
    );
    let approved = repo
        .update_change(&p(), id, &[c("approve-revision")], &[], |s| {
            (s.approve_definition_revision(&p(), id, proposal_revision, c("approve-revision")))
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let delta = context(&repo)["definitionChange"].clone();
    assert_eq!(delta["description"], "Proposed target");
    assert_eq!(
        delta["previousRevision"],
        edited.frozen_definition.as_ref().unwrap().revision
    );
    assert!(delta["eventId"].is_string());
    assert_eq!(approved.description, "Proposed target");
    assert!(approved.definition_revision.is_none());
    assert_eq!(
        repo.definition_workspace_revisions(&p(), id).unwrap().len(),
        1
    );
    drop(repo);
    let mut repo = AuthorityRepository::open(&path).unwrap();
    let restored = repo.change(&p(), id).unwrap();
    assert_eq!(restored, approved);
    repo.finish_definition_workspace_revision(&p(), id, proposal_revision, None)
        .unwrap();
    let completed = repo.change(&p(), id).unwrap();
    assert!(
        repo.definition_workspace_revisions(&p(), id)
            .unwrap()
            .is_empty()
    );
    assert!(completed.definition_revision.is_none());
    assert_eq!(completed.stage, Stage::Running);
    assert_eq!(completed.attempt_id, running.attempt_id);
    assert!(
        repo.update_change(&p(), id, &[c("stale-confirm")], &[], |s| {
            (s.approve_definition_revision(&p(), id, proposal_revision, c("stale-confirm")))
                .map_err(crate::error::ErrorInput::from)
        })
        .is_err()
    );
}

#[test]
fn old_schema_is_rejected_without_mutation() {
    let (dir, repo, _change) = repo();
    let path = dir.path().join("authority.sqlite3");
    drop(repo);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA user_version=2;").unwrap();
    assert!(AuthorityRepository::open(&path).is_err());
    assert!(AuthorityReader::open_project(&path, &p()).is_err());
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 2);
}

#[test]
fn a_new_human_edit_rejects_old_proposals_but_does_not_gate_ready() {
    use crate::authority::definition_revision::DefinitionRevisionProposal;
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let id = &running.id;
    let frozen = running.frozen_definition.as_ref().unwrap().revision;
    let proposed = repo
        .update_change(&p(), id, &[c("proposal")], &[], |store| {
            (store.propose_definition_revision(
                &p(),
                id,
                frozen,
                DefinitionRevisionProposal {
                    source_context_files: None,
                    title: None,
                    review: None,
                    source_directory_exists: None,
                    preparation: Some(crate::session::DefinitionPreparation::revision_fixture(
                        &running,
                    )),
                    source_document_files: None,
                    projection_metadata: Some("schema: spec-driven\n".into()),
                    source_documents_fingerprint: "source".into(),
                    description: Some(running.description.clone()),
                    documents: Some(DefinitionDocuments {
                        references: Vec::new(),
                        files: Vec::new(),
                        contexts: Vec::new(),
                        proposal: "proposal".into(),
                        design: "design".into(),
                        tasks: "tasks".into(),
                        specs: vec![],
                    }),
                    requirements: vec![],
                    spec_impacts: vec![],
                },
                c("proposal"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let old = proposed.definition_revision.as_ref().unwrap().revision;
    let edited = repo
        .update_change(&p(), id, &[c("edit-again")], &[], |store| {
            (store.save_definition_description(
                &p(),
                id,
                proposed.revision,
                "new human intent".into(),
                c("edit-again"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(edited.description, "new human intent");
    assert_eq!(edited.revision, proposed.revision + 1);
    assert!(
        edited
            .definition_revision
            .as_ref()
            .unwrap()
            .proposal
            .is_some()
    );
    assert_eq!(edited.definition_revision.as_ref().unwrap().revision, old);
    assert!(
        repo.update_change(&p(), id, &[c("stale-approval")], &[], |store| (store
            .approve_definition_revision(&p(), id, old, c("stale-approval")))
        .map_err(crate::error::ErrorInput::from))
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("stale")
    );
    let formed = ready(&mut repo, &edited);
    assert_eq!(formed.stage, Stage::Ready);
    assert_eq!(formed.definition_revision, edited.definition_revision);
    let discarded = repo
        .update_change(&p(), id, &[c("discard")], &[], |store| {
            (store.discard_definition_revision(
                &p(),
                id,
                edited.definition_revision.as_ref().unwrap().revision,
                c("discard"),
            ))
            .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert!(discarded.definition_revision.is_none());
    assert_eq!(discarded.frozen_definition, edited.frozen_definition);
    assert_eq!(discarded.stage, Stage::Ready);
}

mod definition_recovery;
mod history_contract;

mod read_projection;

#[test]
fn current_writer_query_tracks_release_and_restart_without_replaying_prepared_receipts() {
    let (dir, mut repo, _) = repo();
    assert!(repo.current_writer_lease(&p()).unwrap().is_none());
    let lease = repo.acquire_writer_lease(&p(), "host:accept").unwrap();
    let receipt = repo
        .update_project_effects(&p(), &[c("effect")], &[], |s| {
            s.prepare_effect(c("effect"), &lease, "pending integration".into())
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        repo.current_writer_lease(&p()).unwrap(),
        Some(lease.clone())
    );
    repo.release_writer_lease(&lease).unwrap();
    assert!(repo.current_writer_lease(&p()).unwrap().is_none());
    assert_eq!(
        repo.effect_receipt(&receipt.id).unwrap().unwrap().state,
        ReceiptState::Prepared
    );
    repo.acquire_writer_lease(&p(), "host:next").unwrap();
    drop(repo);
    let mut restored = AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
    restored.recover_after_restart().unwrap();
    assert!(restored.current_writer_lease(&p()).unwrap().is_none());
    assert_eq!(
        restored.effect_receipt(&receipt.id).unwrap().unwrap().state,
        ReceiptState::Prepared
    );
}

mod query_metadata;

#[test]
fn change_summary_projects_a_startup_executor_wait_without_a_round() {
    use crate::work_round::{EXECUTOR_WAITING_REASON, WorkRoundExecutorWait, WorkflowControl};
    let (_dir, mut repo, draft) = repo();
    let project = p();
    let running = run(&mut repo, &draft);
    assert!(
        repo.current_work_round(&project, &running.id)
            .unwrap()
            .is_none()
    );
    repo.save_workflow_control(
        &project,
        &WorkflowControl::waiting(running.id.clone(), EXECUTOR_WAITING_REASON, 20),
    )
    .unwrap();
    let sessions = repo.session_summary_source(&project);
    let projected = repo
        .change_summaries(&project, &[running.id.clone()], &sessions)
        .unwrap()
        .items
        .remove(0)
        .work_round
        .expect("a waiting Change without a round still projects its startup wait");
    assert!(projected.round.is_none());
    assert!(projected.playing);
    assert_eq!(
        projected.executor_wait,
        Some(WorkRoundExecutorWait::Waiting)
    );
    assert_eq!(projected.pause_reason, None);
    assert!(projected.latest_review.is_none());
    assert!(projected.latest_session_id.is_none());
}

#[test]
fn change_summary_projects_the_compact_work_round_and_pause_facts() {
    use crate::work_round::{WorkRoundOutcome, WorkRoundRole, WorkflowControl};
    let (_dir, mut repo, draft) = repo();
    let project = p();
    let running = run(&mut repo, &draft);
    let attempt = running.attempt_id.clone().unwrap();
    let worker = crate::session::SessionId::from("worker:summary".to_string());
    let round = repo
        .ensure_work_round(&project, &running.id, &attempt, &worker, 10)
        .unwrap();
    let summary = |repo: &AuthorityRepository| {
        let sessions = repo.session_summary_source(&project);
        repo.change_summaries(&project, &[running.id.clone()], &sessions)
            .unwrap()
            .items
            .remove(0)
            .work_round
            .expect("a Change with a round exposes its compact projection")
    };

    let projected = summary(&repo);
    let current = projected.round.as_ref().unwrap();
    assert_eq!(current.round_id, round.round_id);
    assert_eq!(current.role, WorkRoundRole::Worker);
    assert!(current.outcome.is_none());
    assert!(projected.playing);
    assert!(!projected.working, "no worker Turn was started");
    assert!(!projected.awaiting_human);
    assert_eq!(projected.latest_session_id.as_ref(), Some(&worker));
    assert_eq!(projected.bound_session_ids, vec![worker.clone()]);

    repo.save_workflow_control(
        &project,
        &WorkflowControl::paused(running.id.clone(), "noProgress", 11),
    )
    .unwrap();
    let projected = summary(&repo);
    assert!(!projected.playing);
    assert!(!projected.working);
    assert!(!projected.awaiting_human);
    assert_eq!(projected.pause_reason.as_deref(), Some("noProgress"));

    repo.close_work_round(
        &project,
        &running.id,
        &round.round_id,
        WorkRoundOutcome::Incomplete,
        12,
    )
    .unwrap();
    let projected = summary(&repo);
    assert_eq!(
        projected.round.as_ref().unwrap().outcome,
        Some(WorkRoundOutcome::Incomplete)
    );
    assert_eq!(
        projected.round.as_ref().unwrap().role,
        WorkRoundRole::Closed
    );
    assert!(!projected.working);
    assert!(!projected.awaiting_human);
    assert_eq!(projected.bound_session_ids, vec![worker]);
}

#[test]
fn failed_description_save_rolls_back_body_and_material_version() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    repo.configure_test_writer("CREATE TRIGGER reject_description_save BEFORE INSERT ON authority_command_receipts WHEN NEW.command_id='description-save' BEGIN SELECT RAISE(ABORT,'injected description save failure'); END;").unwrap();
    assert!(
        repo.update_change(&p(), &running.id, &[c("description-save")], &[], |store| {
            store.save_definition_description(
                &p(),
                &running.id,
                running.revision,
                "Uncommitted description".into(),
                c("description-save"),
            )
        })
        .is_err()
    );
    assert_eq!(repo.change(&p(), &running.id).unwrap(), running);
}

fn insert_initiative_fixture(
    repo: &mut AuthorityRepository,
    change: &ChangeId,
    initiative: &str,
    sequence: i64,
    queue: Option<(&str, i64)>,
) {
    repo.db
        .execute(
            "INSERT INTO initiatives
               (initiative_id,creation_sequence,title,description,status,source_json)
             VALUES(?1,?2,'Goal','','Active',
                    '{\"initiativePlanId\":\"plan\",\"versionId\":\"version\",\"fingerprint\":\"fingerprint\"}')",
            (initiative, sequence),
        )
        .unwrap();
    repo.db
        .execute(
            "INSERT INTO initiative_members(initiative_id,change_id,depends_json)
             VALUES(?1,?2,'[]')",
            (initiative, change.as_str()),
        )
        .unwrap();
    repo.db
        .execute(
            "INSERT INTO initiative_membership(change_id,initiative_id)
             VALUES(?1,?2)",
            (change.as_str(), initiative),
        )
        .unwrap();
    if let Some((state, position)) = queue {
        repo.db
            .execute(
                "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
                 VALUES(?1,'initiative',?2,?3,?4)",
                (p().as_str(), initiative, position, state),
            )
            .unwrap();
    }
}

#[test]
fn board_card_projects_the_registered_initiative_name_with_its_stable_number() {
    let (_dir, mut repository, change) = repo();
    insert_initiative_fixture(&mut repository, &change.id, "initiative:board", 12, None);
    let batch = repository.read_change_cards(&p(), &[change.id]).unwrap();
    assert_eq!(
        serde_json::to_value(&batch.items[0].initiative).unwrap(),
        serde_json::json!({"initiativeId": "initiative:board", "number": 12, "title": "Goal"})
    );
}

fn mark_done(repo: &mut AuthorityRepository, change: &ChangeId, command: &str) -> bool {
    repo.update_change(&p(), change, &[c(command)], &[], |store| {
        store.changes.get_mut(change).unwrap().stage = Stage::Done;
        Ok(())
    })
    .is_ok()
}

#[test]
fn entering_done_settles_the_owning_initiative_in_the_same_transaction() {
    let (_dir, mut repo, waiting_change) = repo();
    let removed_change = repo
        .create_change(
            &p(),
            c("create-removed"),
            CreateChangeInput {
                title: "Removed queue member".into(),
                description: "Second member".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    insert_initiative_fixture(
        &mut repo,
        &waiting_change.id,
        "initiative:waiting",
        1,
        Some(("waiting", 1)),
    );
    insert_initiative_fixture(
        &mut repo,
        &removed_change.id,
        "initiative:removed",
        2,
        Some(("removed", 0)),
    );
    assert!(mark_done(&mut repo, &waiting_change.id, "done-waiting"));
    assert!(mark_done(&mut repo, &removed_change.id, "done-removed"));
    let (statuses, membership, queued): (String, i64, i64) = repo
        .db
        .query_row(
            "SELECT (SELECT group_concat(status,',') FROM initiatives),
                    (SELECT count(*) FROM initiative_membership),
                    (SELECT count(*) FROM orchestration_queue_entries
                     WHERE object_kind='initiative')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(statuses, "Done,Done");
    assert_eq!(membership, 0);
    assert_eq!(queued, 0);
    crate::orchestration::queue::rebuild(&repo.db, &p()).unwrap();
    let read = crate::orchestration::queue::read(&repo.db, &p()).unwrap();
    assert!(
        read.iter()
            .all(|object| object.id != "initiative:waiting" && object.id != "initiative:removed")
    );
}

#[test]
fn failed_done_settlement_rolls_back_and_retries_once() {
    let (_dir, mut repo, change) = repo();
    insert_initiative_fixture(&mut repo, &change.id, "initiative:rollback", 1, None);
    repo.configure_test_writer(
        "CREATE TEMP TRIGGER reject_settlement BEFORE DELETE ON main.initiative_membership
         BEGIN SELECT RAISE(ABORT, 'settlement failed'); END;",
    )
    .unwrap();
    let failure = repo.update_change(&p(), &change.id, &[c("done-fail")], &[], |store| {
        store.changes.get_mut(&change.id).unwrap().stage = Stage::Done;
        Ok(())
    });
    assert!(failure.is_err());
    assert_eq!(repo.change(&p(), &change.id).unwrap().stage, Stage::Draft);
    let active: String = repo
        .db
        .query_row(
            "SELECT status FROM initiatives WHERE initiative_id='initiative:rollback'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(active, "Active");
    repo.configure_test_writer("DROP TRIGGER reject_settlement")
        .unwrap();
    assert!(mark_done(&mut repo, &change.id, "done-retry"));
    assert_eq!(repo.change(&p(), &change.id).unwrap().stage, Stage::Done);
    let settled: String = repo
        .db
        .query_row(
            "SELECT status FROM initiatives WHERE initiative_id='initiative:rollback'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(settled, "Done");
}
