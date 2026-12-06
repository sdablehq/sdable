#![cfg(test)]
use super::*;
use crate::authority::definition_revision::DefinitionRevisionProposal;
use crate::session::{DefinitionPreparation, DefinitionRevisionBasis};
use crate::work_round::{HumanBlockerInput, WorkRoundBlockerDecision, WorkflowControl};

pub(crate) fn propose(repo: &mut AuthorityRepository, change: &ChangeRecord) -> ChangeRecord {
    propose_with_command(repo, change, "decision-proposal".to_owned().into())
}

fn propose_with_command(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    command: CommandId,
) -> ChangeRecord {
    let basis = DefinitionRevisionBasis::from_change(change).unwrap();
    repo.update_change(
        &change.project_id,
        &change.id,
        std::slice::from_ref(&command),
        &[],
        |store| {
            store.propose_definition_revision(
                &change.project_id,
                &change.id,
                basis.frozen_revision,
                DefinitionRevisionProposal {
                    source_context_files: None,
                    title: None,
                    description: Some("Revised scope".into()),
                    documents: None,
                    preparation: Some(DefinitionPreparation::revision_fixture(change)),
                    source_document_files: None,
                    projection_metadata: None,
                    source_documents_fingerprint: String::new(),
                    spec_impacts: vec![],
                    requirements: vec![],
                    review: None,
                    source_directory_exists: None,
                },
                command.clone(),
            )
        },
    )
    .unwrap()
}

#[test]
fn decision_sources_share_waiting_and_keep_history_after_reopen() {
    for accept in [false, true] {
        let (directory, mut repo, draft) = super::super::tests::repo();
        let change = super::super::tests::run(&mut repo, &draft);
        let project = &change.project_id;
        let round = repo
            .ensure_work_round(
                project,
                &change.id,
                change.attempt_id.as_ref().unwrap(),
                &"worker".to_owned().into(),
                1,
            )
            .unwrap();
        let blocker = repo
            .report_round_blockers(
                project,
                &(&round).into(),
                &round.worker_session_id,
                &"turn".to_owned().into(),
                "report",
                &[HumanBlockerInput {
                    title: "Input".into(),
                    explanation: "Missing input".into(),
                    human_action: "Provide it".into(),
                }],
            )
            .unwrap()
            .remove(0);
        let proposed = propose(&mut repo, &change);
        let revision = proposed.definition_revision.as_ref().unwrap().revision;
        let projection = repo.human_decisions(project, &change.id).unwrap();
        assert!(projection.waiting.work_round_blocker);
        assert_eq!(projection.waiting.definition_revision, Some(revision));
        assert_eq!(projection.items.len(), 2);
        assert!(
            repo.read_work_round_summary(project, &change.id, |_| false)
                .unwrap()
                .unwrap()
                .awaiting_human
        );
        assert!(
            repo.work_round_card_statuses(
                project,
                std::slice::from_ref(&change.id),
                |_| true,
                |_| false,
                false
            )
            .unwrap()[&change.id]
                .awaiting_human
        );
        assert!(
            require_no_pending(&repo.db, &change.id)
                .unwrap_err()
                .find_source::<HumanDecisionPending>()
                .is_some()
        );
        assert!(
            repo.record_round_progress(project, &change.id, &round.round_id, "incomplete", 2)
                .is_err()
        );
        assert!(
            repo.close_work_round(
                project,
                &change.id,
                &round.round_id,
                crate::work_round::WorkRoundOutcome::Incomplete,
                2
            )
            .is_err()
        );
        let held = repo
            .current_work_round(project, &change.id)
            .unwrap()
            .unwrap();
        assert!(held.is_open() && held.progress_fingerprint.is_none());

        let paused = WorkflowControl::paused(change.id.clone(), "humanPaused", 2);
        repo.save_workflow_control(project, &paused).unwrap();
        repo.decide_round_blocker(
            project,
            &blocker.scope,
            &blocker.id,
            0,
            "answer",
            WorkRoundBlockerDecision::Ignored,
        )
        .unwrap();
        assert!(
            repo.human_decision_wait(project, &change.id)
                .unwrap()
                .is_waiting()
        );
        let command = CommandId::from("definition-decision".to_owned());
        let decide = |store: &mut AuthorityStore| {
            if accept {
                store.approve_definition_revision(
                    project,
                    &change.id,
                    revision,
                    command.clone(),
                )?;
            } else {
                store.discard_definition_revision(
                    project,
                    &change.id,
                    revision,
                    command.clone(),
                )?;
            }
            Ok(())
        };
        repo.configure_test_writer("CREATE TEMP TRIGGER refuse_decision BEFORE UPDATE ON changes BEGIN SELECT RAISE(ABORT,'refuse decision'); END;").unwrap();
        assert!(
            repo.update_change(
                project,
                &change.id,
                std::slice::from_ref(&command),
                &[],
                decide
            )
            .is_err()
        );
        assert!(
            repo.human_decision_wait(project, &change.id)
                .unwrap()
                .is_waiting()
        );
        repo.configure_test_writer("DROP TRIGGER refuse_decision")
            .unwrap();
        repo.update_change(
            project,
            &change.id,
            std::slice::from_ref(&command),
            &[],
            decide,
        )
        .unwrap();
        drop(repo);
        let repo =
            AuthorityRepository::open_project(&directory.path().join("authority.sqlite3"), project)
                .unwrap();
        let projection = repo.human_decisions(project, &change.id).unwrap();
        assert!(!projection.waiting.is_waiting());
        assert_eq!(projection.items.len(), 2);
        assert_eq!(
            repo.read_workflow_control(project, &change.id).unwrap(),
            Some(paused)
        );
        assert!(
            repo.current_work_round(project, &change.id)
                .unwrap()
                .unwrap()
                .is_open()
        );
        assert!(
            !repo
                .read_work_round_summary(project, &change.id, |_| false)
                .unwrap()
                .unwrap()
                .awaiting_human
        );
    }
}

#[test]
fn worker_revision_decision_stays_out_of_blocker_handoff() {
    use crate::work_round::{RoundHandoff, WorkRoundOutcome, handoff_identity};
    let (_directory, mut repo, draft) = super::super::tests::repo();
    let change = super::super::tests::run(&mut repo, &draft);
    let project = &change.project_id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let worker = "worker".to_owned().into();
    let round = repo
        .ensure_work_round(project, &change.id, attempt, &worker, 1)
        .unwrap();
    let scope = (&round).into();
    let submit = format!(
        "definition-submit:{}:{}:review",
        change.id.as_str(),
        round.worker_session_id.as_str()
    )
    .into();
    let proposed = propose_with_command(&mut repo, &change, submit);
    let revision = proposed.definition_revision.unwrap().revision;
    let command = AuthorityRepository::definition_decision_command(&change.id, revision, "decline");
    repo.update_change(
        project,
        &change.id,
        std::slice::from_ref(&command),
        &[],
        |store| store.discard_definition_revision(project, &change.id, revision, command.clone()),
    )
    .unwrap();
    assert_eq!(
        repo.definition_decision(project, &change.id, revision)
            .unwrap()
            .unwrap()
            .0,
        "decline"
    );
    assert!(!repo.round_blockers_are_decided(project, &scope).unwrap());

    let blocker = repo
        .report_round_blockers(
            project,
            &scope,
            &worker,
            &"turn".to_owned().into(),
            "report",
            &[HumanBlockerInput {
                title: "Destination".into(),
                explanation: "Choose a destination".into(),
                human_action: "Select one".into(),
            }],
        )
        .unwrap()
        .remove(0);
    repo.decide_round_blocker(
        project,
        &scope,
        &blocker.id,
        0,
        "answer",
        WorkRoundBlockerDecision::Handled {
            resolution: "Use main".into(),
        },
    )
    .unwrap();
    assert!(repo.round_blockers_are_decided(project, &scope).unwrap());
    let handoff = RoundHandoff {
        handoff_id: handoff_identity(&round.round_id),
        round_id: round.round_id.clone(),
        change_id: change.id.clone(),
        attempt_id: attempt.clone(),
        reason: "blockersDecided".into(),
        failed_items: vec![],
        review: None,
        previous_work_report: None,
        material_basis: None,
        delivered: false,
        created_at_ms: 2,
        delivered_at_ms: None,
    };
    repo.reject_round_with_handoff(
        project,
        &change.id,
        &round.round_id,
        WorkRoundOutcome::Superseded,
        handoff,
        None,
        2,
    )
    .unwrap();
    let next = repo
        .ensure_work_round(project, &change.id, attempt, &"next".to_owned().into(), 3)
        .unwrap();
    let input = repo
        .round_dispatch_context(project, &change.id, attempt, &next.worker_session_id, false)
        .unwrap()
        .unwrap();
    assert_eq!(input["reason"], "blockersDecided");
    assert_eq!(input["blockerDecisions"][0]["id"], blocker.id);
    assert!(input.get("definitionDecisions").is_none(), "{input}");
}
