#![cfg(test)]
use super::*;
use crate::authority::definition_revision::DefinitionRevisionProposal;
fn proposal(change: &ChangeRecord) -> DefinitionRevisionProposal {
    DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(crate::session::DefinitionPreparation::revision_fixture(
            &change,
        )),
        source_document_files: None,
        projection_metadata: Some("schema: spec-driven\n".into()),
        source_documents_fingerprint: "source".into(),
        description: Some(change.description.clone()),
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
    }
}

#[test]
fn agent_withdrawal_returns_to_no_pending_revision_and_cannot_retract_approval() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let mut input = proposal(&running);
    input.description = Some("Human requested target".into());
    let proposed = repo
        .update_change(&p(), &running.id, &[c("proposal")], &[], |authority| {
            authority.propose_definition_revision(
                &p(),
                &running.id,
                running.frozen_definition.as_ref().unwrap().revision,
                input.clone(),
                c("proposal"),
            )
        })
        .unwrap();
    let revision = proposed.definition_revision.as_ref().unwrap().revision;
    let withdrawn = repo
        .update_change(&p(), &running.id, &[c("withdraw")], &[], |authority| {
            authority.withdraw_definition_proposal(&p(), &running.id, revision, c("withdraw"))
        })
        .unwrap();
    assert!(withdrawn.definition_revision.is_none());
    assert_eq!(withdrawn.description, running.description);
    assert_eq!(withdrawn.frozen_definition, running.frozen_definition);
    let next = repo
        .update_change(&p(), &running.id, &[c("proposal-next")], &[], |authority| {
            authority.propose_definition_revision(
                &p(),
                &running.id,
                running.frozen_definition.as_ref().unwrap().revision,
                input,
                c("proposal-next"),
            )
        })
        .unwrap();
    let revision = next.definition_revision.as_ref().unwrap().revision;
    repo.update_change(&p(), &running.id, &[c("approve")], &[], |authority| {
        authority.approve_definition_revision(&p(), &running.id, revision, c("approve"))
    })
    .unwrap();
    assert!(
        repo.update_change(
            &p(),
            &running.id,
            &[c("withdraw-approved")],
            &[],
            |authority| authority.withdraw_definition_proposal(
                &p(),
                &running.id,
                revision,
                c("withdraw-approved")
            )
        )
        .is_err()
    );
}

#[test]
fn definition_review_preserves_registration_after_approval_and_later_edits() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let mut input = proposal(&running);
    input.description = Some("Agent proposed description".into());
    let proposed = repo
        .update_change(
            &p(),
            &running.id,
            &[c("review-proposal")],
            &[],
            |authority| {
                authority.propose_definition_revision(
                    &p(),
                    &running.id,
                    running.frozen_definition.as_ref().unwrap().revision,
                    input.clone(),
                    c("review-proposal"),
                )
            },
        )
        .unwrap();
    let revision = proposed.definition_revision.as_ref().unwrap().revision;
    let original = repo
        .definition_proposal_review_at_revision(&p(), &running.id, revision)
        .unwrap()
        .unwrap();
    let recorded = proposed
        .definition_revision
        .as_ref()
        .unwrap()
        .proposal
        .clone()
        .unwrap();
    assert_eq!(original.proposal, recorded);
    let approved = repo
        .update_change(
            &p(),
            &running.id,
            &[c("review-approve")],
            &[],
            |authority| {
                authority.approve_definition_revision(
                    &p(),
                    &running.id,
                    revision,
                    c("review-approve"),
                )
            },
        )
        .unwrap();
    assert_eq!(approved.description, "Agent proposed description");
    repo.finish_definition_workspace_revision(&p(), &running.id, revision, None)
        .unwrap();
    let projected = repo.change(&p(), &running.id).unwrap();
    repo.update_change(&p(), &running.id, &[c("later-edit")], &[], |authority| {
        authority.save_definition_description(
            &p(),
            &running.id,
            projected.revision,
            "Later effective description".into(),
            c("later-edit"),
        )
    })
    .unwrap();
    assert_eq!(
        repo.definition_proposal_review_at_revision(&p(), &running.id, revision)
            .unwrap(),
        Some(original)
    );
    repo.db
        .execute(
            "DELETE FROM authority_command_receipts WHERE domain='authority' AND json_extract(outcome_json,'$.Change.definitionRevision.revision')=?1",
            [i64::try_from(revision).unwrap()],
        )
        .unwrap();
    assert!(
        repo.definition_proposal_review_at_revision(&p(), &running.id, revision)
            .unwrap()
            .is_none()
    );
}

#[test]
fn independent_session_saves_two_revisions_without_completing_workspace_updates() {
    let (dir, mut repo, draft) = repo();
    let mut current = run(&mut repo, &draft);
    let path = dir.path().join("authority.sqlite3");
    let mut receipts = Vec::new();
    for body in ["Version one", "Version two"] {
        let proposal_command = c(&format!("submit:{body}"));
        let mut input = proposal(&current);
        input.documents.as_mut().unwrap().proposal = body.into();
        let registered = repo
            .update_change(
                &p(),
                &current.id,
                &[proposal_command.clone()],
                &[],
                |authority| {
                    authority.propose_definition_revision(
                        &p(),
                        &current.id,
                        current.frozen_definition.as_ref().unwrap().revision,
                        input,
                        proposal_command.clone(),
                    )
                },
            )
            .unwrap();
        let revision = registered.definition_revision.as_ref().unwrap().revision;
        let command = c(&format!("confirm:{body}"));
        let saved = repo
            .update_change(&p(), &current.id, &[command.clone()], &[], |authority| {
                authority.approve_definition_revision(&p(), &current.id, revision, command.clone())
            })
            .unwrap();
        assert_eq!(saved.definition_documents.as_ref().unwrap().proposal, body);
        assert_eq!(saved.attempt_id, current.attempt_id);
        assert_eq!(saved.execution_state, current.execution_state);
        assert!(saved.definition_revision.is_none());
        receipts.push((revision, command, saved.clone()));
        current = saved;
        drop(repo);
        repo = AuthorityRepository::open(&path).unwrap();
    }
    let pending = repo
        .definition_workspace_revisions(&p(), &current.id)
        .unwrap();
    assert_eq!(
        pending.iter().map(|item| item.revision).collect::<Vec<_>>(),
        receipts
            .iter()
            .map(|(revision, _, _)| *revision)
            .collect::<Vec<_>>()
    );
    assert!(
        repo.finish_definition_workspace_revision(&p(), &current.id, pending[1].revision, None)
            .is_err()
    );
    let first = pending[0].revision;
    repo.finish_definition_workspace_revision(&p(), &current.id, first, None)
        .unwrap();
    drop(repo);
    repo = AuthorityRepository::open(&path).unwrap();
    assert_eq!(
        repo.definition_workspace_revisions(&p(), &current.id)
            .unwrap(),
        pending[1..]
    );
    repo.finish_definition_workspace_revision(&p(), &current.id, first, None)
        .unwrap();
    repo.finish_definition_workspace_revision(&p(), &current.id, pending[1].revision, None)
        .unwrap();
    assert!(
        repo.definition_workspace_revisions(&p(), &current.id)
            .unwrap()
            .is_empty()
    );

    for (revision, command, original) in receipts {
        let replay = repo
            .update_change(&p(), &current.id, &[command.clone()], &[], |authority| {
                authority.approve_definition_revision(&p(), &current.id, revision, command.clone())
            })
            .unwrap();
        assert_eq!(replay, original);
    }
    assert_eq!(repo.change(&p(), &current.id).unwrap(), current);
}
