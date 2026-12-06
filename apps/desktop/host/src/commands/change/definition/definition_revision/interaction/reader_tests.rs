#![cfg(test)]
use super::*;
use crate::agent_runtime::capabilities::InteractionPayload;
use crate::commands::{agent_interaction, candidate_gate::read_tests::Fixture};
use sdable_core::session::{DefinitionPreparation, DefinitionRevisionBasis, InteractionKind};

fn fixture() -> (Fixture, sdable_core::session::SessionInteraction) {
    let f = Fixture::new();
    let current = f
        .controller
        .authority
        .write_owned(&f.project, |repository| {
            repository
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let current = f
        .controller
        .authority
        .write_owned(&f.project, |repository| {
            repository
                .update_change_draft(
                    &f.project,
                    &f.change,
                    "prepare-destination".to_owned().into(),
                    current.revision,
                    current.title,
                    current.description,
                    current.spec_keys,
                    vec![],
                    current.principle_keys,
                    Some("main".into()),
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let basis = DefinitionRevisionBasis::from_change(&current).unwrap();
    let proposal = sdable_core::authority::definition_revision::DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(DefinitionPreparation {
            turn_id: "proposal-source".to_owned().into(),
            request_id: Some("proposal-source".into()),
            source_ref: Some("main".into()),
            material_commit: "fixed".into(),
            revision_basis: Some(basis.clone()),
        }),
        source_document_files: None,
        source_documents_fingerprint: String::new(),
        projection_metadata: None,
        description: Some("Proposed description".into()),
        documents: None,
        requirements: vec![],
        spec_impacts: vec![],
    };
    let mut previous = f.sessions.lock_family(&f.session).unwrap();
    let command = CommandId::from("proposal".to_owned());
    let (item, next) = f
        .controller
        .authority
        .write_owned(&f.project, |repository| {
            repository
                .update_change_with_sessions(
                    &f.project,
                    &f.change,
                    &[command.clone()],
                    &previous,
                    |authority, next| {
                        let proposed = authority.propose_definition_revision(
                            &f.project,
                            &f.change,
                            basis.frozen_revision,
                            proposal,
                            command,
                        )?;
                        let pending = proposed.definition_revision.as_ref().unwrap();
                        let reference = agent_runtime::capabilities::DefinitionRevisionArgs {
                            proposal_revision: pending.revision,
                            proposal_fingerprint: format!(
                                "{:x}",
                                Sha256::digest(
                                    serde_json::to_vec(pending.proposal.as_ref().unwrap()).unwrap()
                                )
                            ),
                            submission_fingerprint: "proposal-source".into(),
                            plan_id: None,
                            version_id: None,
                        };
                        next.submit_interaction(
                            "definition-reader",
                            &f.session,
                            None,
                            InteractionKind::DefinitionRevision,
                            serde_json::to_value(InteractionPayload::DefinitionRevision(
                                reference,
                            ))?,
                            true,
                        )
                        .map_err(ErrorInput::source)
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    previous.adopt_committed(next).unwrap();
    drop(previous);
    (f, item)
}

#[derive(Clone, Copy)]
enum Consumer {
    Proposal,
    Session,
    Change,
}
fn read(
    consumer: Consumer,
    f: &Fixture,
    item: &sdable_core::session::SessionInteraction,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    if matches!(consumer, Consumer::Proposal) {
        return f.controller.authority.read_owned(&f.project, |authority| {
            proposal_content(authority, item, None)
        });
    }
    let mut requests = vec![agent_runtime::InteractionRequest {
        source_anchor: None,
        request_id: item.interaction_id.clone(),
        project_id: Some(f.project.as_str().into()),
        processed: false,
        expired: false,
        parent_session_id: None,
        source_title: None,
        source_agent: None,
        history_text: None,
        result: None,
        continuation: None,
        session_id: f.session.as_str().into(),
        turn_id: String::new(),
        turn_started_at_ms: None,
        created_sequence: None,
        payload: serde_json::from_value(item.payload.clone())?,
        revision: item.revision,
        presentation: "test".into(),
        definition_proposal: None,
    }];
    match consumer {
        Consumer::Session => agent_interaction::enrich_session_definition_proposals(
            &f.sessions,
            &f.controller,
            None,
            &mut requests,
        )?,
        Consumer::Change => agent_interaction::enrich_change_definition_proposals(
            &f.sessions,
            &f.controller,
            None,
            &f.project,
            &f.change,
            &mut requests,
        )?,
        Consumer::Proposal => unreachable!(),
    }
    Ok(requests.remove(0).definition_proposal)
}
fn concurrent(consumer: Consumer) {
    let (f, item) = fixture();
    let before = read(consumer, &f, &item).unwrap().unwrap();
    assert_eq!(before["actionable"], true);
    let shared = std::sync::Arc::new(f);
    let reader = shared.clone();
    let selected = item.clone();
    let observed = shared.while_writers_wait(move || read(consumer, &reader, &selected));
    assert_eq!(observed.unwrap().unwrap(), before);
    let after = read(consumer, &shared, &item).unwrap().unwrap();
    assert_eq!(after["actionable"], false);
    assert_eq!(
        shared
            .controller
            .authority
            .read_owned(&shared.project, |authority| {
                authority
                    .change(&shared.project, &shared.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .title,
        "After"
    );
}
#[test]
fn proposal_consumer_bypasses_authority_and_session_writers_with_complete_facts() {
    concurrent(Consumer::Proposal)
}
#[test]
fn session_enrichment_bypasses_authority_and_session_writers_with_complete_facts() {
    concurrent(Consumer::Session)
}
#[test]
fn change_enrichment_bypasses_authority_and_session_writers_with_complete_facts() {
    concurrent(Consumer::Change)
}
#[test]
fn proposal_consumers_preserve_missing_and_closed_refusals_without_changing_writers() {
    for consumer in [Consumer::Proposal, Consumer::Session, Consumer::Change] {
        let (f, mut missing) = fixture();
        if matches!(consumer, Consumer::Proposal) {
            missing.change_id = Some("missing".to_owned().into());
        } else {
            missing.interaction_id = "missing".into();
        }
        let shared = std::sync::Arc::new(f);
        let reader = shared.clone();
        let failure = shared.while_writers_wait(move || read(consumer, &reader, &missing));
        assert!(failure.is_err());
        assert_eq!(
            shared
                .controller
                .authority
                .read_owned(&shared.project, |authority| {
                    authority
                        .change(&shared.project, &shared.change)
                        .map_err(ErrorInput::from)
                })
                .unwrap()
                .title,
            "After"
        );
    }
    let (f, mut item) = fixture();
    item.interaction_id = "missing".into();
    assert!(read(Consumer::Session, &f, &item).is_err());
    assert!(read(Consumer::Change, &f, &item).is_err());
    item.change_id = Some("missing".to_owned().into());
    assert!(read(Consumer::Proposal, &f, &item).is_err());
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .change(&f.project, &f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .title,
        "Before"
    );
    item.change_id = Some(f.change.clone());
    item.interaction_id = "definition-reader".into();
    f.sessions.remove(&f.project).unwrap();
    assert!(read(Consumer::Session, &f, &item).is_err());
    assert!(read(Consumer::Change, &f, &item).is_err());
    f.controller.remove(&f.project).unwrap();
    assert!(read(Consumer::Proposal, &f, &item).is_err());
}

#[test]
fn definition_view_session_reader_retains_exact_revision_after_starting() {
    use sdable_core::authority::{AttemptId, Stage};

    let (f, item) = fixture();
    let original = read(Consumer::Session, &f, &item).unwrap().unwrap();
    assert_eq!(original["description"], "Proposed description");
    assert_eq!(original["actionable"], true);
    f.controller
        .authority
        .write_owned(&f.project, |repository| {
            let current = repository.change(&f.project, &f.change)?;
            let running = repository.begin_running_with_basis(
                &f.project,
                &f.change,
                CommandId::from("start".to_owned()),
                current.revision,
                AttemptId::from("attempt".to_owned()),
                current.workspace.id.unwrap(),
                "main".into(),
                "head".into(),
                "fingerprint".into(),
                vec![],
            )?;
            assert_eq!(running.stage, Stage::Running);
            Ok(())
        })
        .unwrap();

    let history = read(Consumer::Session, &f, &item).unwrap().unwrap();
    assert_eq!(history["description"], original["description"]);
    assert_eq!(history["comparison"], original["comparison"]);
    assert_eq!(history["actionable"], false);
}

#[test]
fn settling_definition_display_creates_no_session_receipt_or_continuation() {
    for action in ["accept", "decline", "cancel"] {
        let (f, item) = fixture();
        let revision = item.payload["arguments"]["proposalRevision"]
            .as_u64()
            .unwrap();
        let fingerprint = item.payload["arguments"]["proposalFingerprint"]
            .as_str()
            .unwrap();
        let before = f.sessions.read_session(&f.session).unwrap();
        let queue = before.message_queue(&f.session).unwrap();
        let turns = before.turns_for_session(&f.session);
        drop(before);
        for _ in 0..2 {
            settle_proposal_interaction(
                &f.sessions,
                &f.project,
                &f.change,
                revision,
                fingerprint,
                action,
            )
            .unwrap();
            let store = f.sessions.read_session(&f.session).unwrap();
            let processed = store.interaction(&item.interaction_id).unwrap();
            let expected = match action {
                "cancel" => sdable_core::session::InteractionResult::Ignored,
                _ => sdable_core::session::InteractionResult::Answered {
                    response: serde_json::json!({"action": action, "content": null}),
                },
            };
            assert_eq!(processed.result, Some(expected));
            assert!(!f.sessions.has_committed_human_gate(&f.project, &f.change));
            assert!(processed.continuation.is_none());
            assert_eq!(store.message_queue(&f.session).unwrap(), queue);
            assert_eq!(store.turns_for_session(&f.session), turns);
            assert!(
                store.interaction_response(&item.interaction_id).is_none(),
                "{action} wrote a generic answer receipt"
            );
        }
    }
}

#[test]
fn only_an_adopted_draft_with_a_recorded_source_can_continue() {
    use sdable_core::authority::Stage;

    let (f, mut item) = fixture();
    let reference = &item.payload["arguments"];
    let revision = reference["proposalRevision"].as_u64().unwrap();
    let original = read(Consumer::Proposal, &f, &item).unwrap().unwrap();
    assert_eq!(original["stage"], "Draft");
    assert_ne!(original["canContinueDraft"], true);
    f.controller
        .authority
        .write_owned(&f.project, |repo| {
            let command =
                sdable_core::authority_storage::AuthorityRepository::definition_decision_command(
                    &f.change, revision, "accept",
                );
            let saved = repo.update_change(
                &f.project,
                &f.change,
                std::slice::from_ref(&command),
                &[],
                |store| {
                    store.approve_definition_revision(
                        &f.project,
                        &f.change,
                        revision,
                        command.clone(),
                    )
                },
            )?;
            assert_eq!(saved.stage, Stage::Draft);
            assert!(saved.attempt_id.is_none());
            Ok(())
        })
        .unwrap();
    let fingerprint = reference["proposalFingerprint"]
        .as_str()
        .unwrap()
        .to_owned();
    settle_proposal_interaction(
        &f.sessions,
        &f.project,
        &f.change,
        revision,
        &fingerprint,
        "accept",
    )
    .unwrap();
    item = f
        .sessions
        .read_session(&f.session)
        .unwrap()
        .interaction(&item.interaction_id)
        .unwrap();
    let accepted = read(Consumer::Proposal, &f, &item).unwrap().unwrap();
    assert_eq!(accepted["resultStage"], "Draft");
    assert_eq!(accepted["canContinueDraft"], true);
    item.source_session_id = None;
    assert_eq!(
        read(Consumer::Proposal, &f, &item).unwrap().unwrap()["canContinueDraft"],
        false
    );
}

#[test]
fn a_legacy_interaction_keeps_its_proposal_beside_a_same_numbered_plan_version() {
    let (f, item) = fixture();
    let plans = sdable_core::session::DefinitionPlanRepository::open(
        &f.directory.path().join("project.sqlite3"),
        &f.project,
    )
    .unwrap();
    let content = sdable_core::session::RevisionPlanContent {
        intent: sdable_core::session::RevisionIntent::Revision,
        change_id: f.change.clone(),
        locale: "zh-CN".into(),
        proposal: sdable_core::authority::definition_revision::DefinitionRevisionProposal {
            source_context_files: None,
            preparation: None,
            source_document_files: None,
            projection_metadata: None,
            source_documents_fingerprint: String::new(),
            description: Some("Plan content".into()),
            documents: None,
            spec_impacts: Vec::new(),
            requirements: Vec::new(),
            title: None,
            review: None,
            source_directory_exists: None,
        },
    };
    let version = plans
        .publish_revision_submission(
            sdable_core::session::RevisionPlanSubmission {
                request_id: "same-number-plan",
                request_digest: "same-number-digest",
                content: &content,
                material_commit: "fixed",
                source_ref: "main",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(version.sequence, 1);
    assert!(plan_version_for(Some(&plans), &item).unwrap().is_none());

    let content = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            proposal_content(authority, &item, None)
        })
        .unwrap()
        .unwrap();
    assert_eq!(content["description"], "Proposed description");
    assert_eq!(content["actionable"], true);
}

#[test]
fn a_pending_plan_supersedes_the_embedded_projection() {
    let (f, _item) = fixture();
    let mut change = f
        .controller
        .authority
        .read_owned(&f.project, |repository| {
            repository
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert!(
        change
            .definition_revision
            .as_ref()
            .is_some_and(|pending| pending.proposal.is_some())
    );
    let plans = sdable_core::session::DefinitionPlanRepository::open(
        &f.directory.path().join("project.sqlite3"),
        &f.project,
    )
    .unwrap();
    let content = sdable_core::session::RevisionPlanContent {
        intent: sdable_core::session::RevisionIntent::Revision,
        change_id: f.change.clone(),
        locale: "zh-CN".into(),
        proposal: sdable_core::authority::definition_revision::DefinitionRevisionProposal {
            source_context_files: None,
            preparation: None,
            source_document_files: None,
            projection_metadata: None,
            source_documents_fingerprint: String::new(),
            description: Some("Plan content".into()),
            documents: None,
            spec_impacts: Vec::new(),
            requirements: Vec::new(),
            title: None,
            review: None,
            source_directory_exists: None,
        },
    };
    let version = plans
        .publish_revision_submission(
            sdable_core::session::RevisionPlanSubmission {
                request_id: "superseding-plan",
                request_digest: "superseding-digest",
                content: &content,
                material_commit: "fixed",
                source_ref: "main",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(version.sequence, 1);

    super::super::enrich_pending_revision_with(&plans, &mut change).unwrap();
    let pending = change.definition_revision.as_ref().unwrap();
    assert_eq!(pending.revision, u64::try_from(version.sequence).unwrap());
    assert_eq!(pending.plan_id.as_deref(), Some(version.plan_id.as_str()));
    assert_eq!(
        pending.version_id.as_deref(),
        Some(version.version_id.as_str())
    );
    assert_eq!(
        pending
            .proposal
            .as_ref()
            .and_then(|proposal| proposal.description.as_deref()),
        Some("Plan content")
    );
}
