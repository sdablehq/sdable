#![cfg(test)]
use super::*;
use crate::{
    authority::definition_revision::DefinitionRevisionProposal,
    error::ErrorInput,
    session::{
        DefinitionPlanRepository, DefinitionPreparation, DefinitionRevisionBasis, RevisionIntent,
        RevisionPlanContent, RevisionPlanSubmission,
    },
};

fn proposal(
    basis: &DefinitionRevisionBasis,
    title: Option<&str>,
    description: Option<&str>,
) -> DefinitionRevisionProposal {
    DefinitionRevisionProposal {
        source_context_files: None,
        preparation: Some(DefinitionPreparation {
            turn_id: "prepared-turn".to_owned().into(),
            request_id: Some("prepared-request".into()),
            source_ref: Some(basis.destination_ref.clone()),
            material_commit: "fixed".into(),
            revision_basis: Some(basis.clone()),
        }),
        source_document_files: None,
        projection_metadata: None,
        source_documents_fingerprint: String::new(),
        description: description.map(str::to_owned),
        documents: None,
        spec_impacts: Vec::new(),
        requirements: Vec::new(),
        title: title.map(str::to_owned),
        review: None,
        source_directory_exists: None,
    }
}

fn apply(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    revision: u64,
    plan: Option<(&str, &str)>,
    proposal: DefinitionRevisionProposal,
) -> Result<ChangeRecord, ErrorInput> {
    repo.update_change(&p(), &change.id, &[c("accept")], &[], |store| {
        store.apply_revision_plan_decision(
            &p(),
            &change.id,
            revision,
            plan.map(|(plan, _)| plan),
            plan.map(|(_, version)| version),
            Some(proposal),
            "accept",
            c("accept"),
        )
    })
}

#[test]
fn proposal_prepared_while_draft_still_applies_after_the_same_material_is_frozen() {
    let (_dir, mut repo, draft) = repo();
    let basis = DefinitionRevisionBasis::from_change(&draft).unwrap();
    let running = run(&mut repo, &draft);
    assert_eq!(running.stage, Stage::Running);

    let saved = apply(
        &mut repo,
        &running,
        1,
        None,
        proposal(&basis, Some("Frozen revision"), Some("Revised description")),
    )
    .unwrap();

    assert_eq!(saved.title, "Frozen revision");
    assert_eq!(saved.description, "Revised description");
    assert_eq!(saved.stage, Stage::Running);
    assert!(saved.revision > running.revision);
}

#[test]
fn a_title_change_after_preparation_requires_repreparation() {
    let (_dir, mut repo, draft) = repo();
    let basis = DefinitionRevisionBasis::from_change(&draft).unwrap();
    let edited = repo
        .update_change(&p(), &draft.id, &[c("edit")], &[], |store| {
            store
                .update_change_draft(
                    &p(),
                    &draft.id,
                    c("edit"),
                    draft.revision,
                    "Changed title".into(),
                    draft.description.clone(),
                    draft.spec_keys.clone(),
                    Vec::new(),
                    draft.principle_keys.clone(),
                    draft.destination_ref.clone(),
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let running = run(&mut repo, &edited);

    let error = apply(
        &mut repo,
        &running,
        1,
        None,
        proposal(&basis, Some("Prepared revision"), None),
    )
    .unwrap_err();
    assert!(
        error.as_error().to_string().contains("material advanced"),
        "{:?}",
        error
    );
    let current = repo.change(&p(), &running.id).unwrap();
    assert_eq!(current.title, "Changed title");
    assert_eq!(current.stage, Stage::Running);
}

#[test]
fn a_title_only_proposal_preserves_documents_across_the_freeze() {
    let (_dir, mut repo, draft) = repo();
    let with_documents = repo
        .update_change(&p(), &draft.id, &[c("docs")], &[], |store| {
            store
                .record_definition(
                    &p(),
                    &draft.id,
                    c("docs"),
                    draft.revision,
                    "main".into(),
                    "basis".into(),
                    "documents".into(),
                    crate::authority::DefinitionDocuments {
                        references: Vec::new(),
                        files: Vec::new(),
                        contexts: Vec::new(),
                        proposal: "P".into(),
                        design: "D".into(),
                        tasks: "T".into(),
                        specs: Vec::new(),
                    },
                    Vec::new(),
                    Vec::new(),
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let basis = DefinitionRevisionBasis::from_change(&with_documents).unwrap();
    let running = run(&mut repo, &with_documents);

    let saved = apply(
        &mut repo,
        &running,
        1,
        None,
        proposal(&basis, Some("Title only"), None),
    )
    .unwrap();
    assert_eq!(saved.title, "Title only");
    assert!(saved.definition_documents.is_some());
    assert_eq!(saved.stage, Stage::Running);
}

#[test]
fn a_stored_plan_version_is_the_exact_proposal_applied_to_its_target_change() {
    let (dir, mut repo, draft) = repo();
    let database = dir.path().join("authority.sqlite3");
    let plans = DefinitionPlanRepository::open(&database, &p()).unwrap();
    let basis = DefinitionRevisionBasis::from_change(&draft).unwrap();
    let content = RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: draft.id.clone(),
        locale: "en-US".into(),
        proposal: proposal(&basis, Some("Plan title"), Some("Plan description")),
    };
    let version = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "submission",
                request_digest: "digest",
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
    let running = run(&mut repo, &draft);

    let pending = plans
        .has_undecided_revision_plan(&running.id)
        .unwrap()
        .unwrap();
    assert_eq!(pending.version_id, version.version_id);
    assert_eq!(
        repo.human_decision_wait(&p(), &running.id)
            .unwrap()
            .definition_revision,
        Some(u64::try_from(pending.sequence).unwrap())
    );
    let eligible = plans
        .eligible_revision_plan_version(
            &running.id,
            &version.plan_id,
            &version.version_id,
            &version.fingerprint,
        )
        .unwrap()
        .unwrap();
    let saved = apply(
        &mut repo,
        &running,
        u64::try_from(eligible.sequence).unwrap(),
        Some((&version.plan_id, &version.version_id)),
        eligible.content.proposal.clone(),
    )
    .unwrap();
    plans
        .record_revision_plan_decision(
            "decision",
            &version.plan_id,
            &version.version_id,
            "accept",
            None,
            |_| {},
        )
        .unwrap();

    assert_eq!(saved.title, "Plan title");
    assert_eq!(saved.description, "Plan description");
    assert!(
        plans
            .has_undecided_revision_plan(&running.id)
            .unwrap()
            .is_none()
    );
    assert!(
        repo.human_decision_wait(&p(), &running.id)
            .unwrap()
            .definition_revision
            .is_none()
    );
}

#[test]
fn document_plan_acceptance_releases_exactly_one_workspace_projection() {
    let (_dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let basis = DefinitionRevisionBasis::from_change(&running).unwrap();
    let mut proposal = proposal(&basis, None, Some("Documented revision"));
    proposal.documents = Some(crate::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "P".into(),
        design: "D".into(),
        tasks: "T".into(),
        specs: Vec::new(),
    });
    proposal.projection_metadata = Some("schema: spec-driven\n".into());
    proposal.source_documents_fingerprint = "observed".into();

    let saved = apply(
        &mut repo,
        &running,
        1,
        Some(("plan:documents", "version:documents")),
        proposal,
    )
    .unwrap();
    assert!(saved.definition_documents.is_some());
    assert_eq!(saved.description, "Documented revision");

    let revisions = repo
        .definition_workspace_revisions(&p(), &running.id)
        .unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].revision, 1);
    assert!(revisions[0].approved);
    assert!(revisions[0].proposal.is_some());
    assert!(
        repo.definition_proposal_review_at_revision(&p(), &running.id, 1)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_legacy_receipt_at_the_same_number_does_not_decide_the_plan_version() {
    let (dir, mut repo, draft) = repo();
    let legacy_basis = DefinitionRevisionBasis::from_change(&draft).unwrap();
    let proposed = repo
        .update_change(&p(), &draft.id, &[c("legacy-proposal")], &[], |store| {
            store.propose_definition_revision(
                &p(),
                &draft.id,
                None,
                proposal(&legacy_basis, Some("Legacy title"), None),
                c("legacy-proposal"),
            )
        })
        .unwrap();
    let legacy_command = AuthorityRepository::definition_decision_command(&draft.id, 1, "accept");
    let legacy = repo
        .update_change(&p(), &draft.id, &[legacy_command.clone()], &[], |store| {
            store.approve_definition_revision(&p(), &draft.id, 1, legacy_command)
        })
        .unwrap();
    assert_eq!(legacy.title, "Legacy title");
    assert_eq!(
        repo.definition_decision(&p(), &legacy.id, 1)
            .unwrap()
            .map(|(action, _)| action),
        Some("accept")
    );

    let database = dir.path().join("authority.sqlite3");
    let plans = DefinitionPlanRepository::open(&database, &p()).unwrap();
    let plan_basis = DefinitionRevisionBasis::from_change(&legacy).unwrap();
    let content = RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: proposed.id.clone(),
        locale: "en-US".into(),
        proposal: proposal(&plan_basis, Some("Plan title"), None),
    };
    let version = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "plan-submission",
                request_digest: "plan-digest",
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
    assert!(
        plans
            .revision_plan_decision(&version.version_id)
            .unwrap()
            .is_none()
    );
    assert!(
        repo.definition_plan_decision(&p(), &legacy.id, &version.plan_id, &version.version_id)
            .unwrap()
            .is_none()
    );

    let command = AuthorityRepository::definition_plan_decision_command(
        &legacy.id,
        &version.plan_id,
        &version.version_id,
        "accept",
    );
    let saved = repo
        .update_change(&p(), &legacy.id, &[command.clone()], &[], |store| {
            store.apply_revision_plan_decision(
                &p(),
                &legacy.id,
                1,
                Some(&version.plan_id),
                Some(&version.version_id),
                Some(version.content.proposal.clone()),
                "accept",
                command,
            )
        })
        .unwrap();
    assert_eq!(saved.title, "Plan title");
    assert_eq!(
        repo.definition_plan_decision(&p(), &legacy.id, &version.plan_id, &version.version_id)
            .unwrap()
            .map(|(action, _)| action),
        Some("accept")
    );
}

#[test]
fn a_historical_legacy_projection_does_not_consume_the_same_numbered_plan_projection() {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let legacy_basis = DefinitionRevisionBasis::from_change(&running).unwrap();
    let mut legacy_proposal = proposal(&legacy_basis, None, Some("Legacy documents"));
    legacy_proposal.documents = Some(crate::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "P".into(),
        design: "D".into(),
        tasks: "T".into(),
        specs: Vec::new(),
    });
    legacy_proposal.projection_metadata = Some(
        "schema: spec-driven
"
        .into(),
    );
    legacy_proposal.source_documents_fingerprint = "observed".into();
    repo.update_change(&p(), &running.id, &[c("legacy-proposal")], &[], |store| {
        store.propose_definition_revision(
            &p(),
            &running.id,
            legacy_basis.frozen_revision,
            legacy_proposal,
            c("legacy-proposal"),
        )
    })
    .unwrap();
    repo.update_change(&p(), &running.id, &[c("legacy-accept")], &[], |store| {
        store.approve_definition_revision(&p(), &running.id, 1, c("legacy-accept"))
    })
    .unwrap();
    repo.finish_definition_workspace_revision(&p(), &running.id, 1, None)
        .unwrap();
    assert!(
        repo.definition_workspace_revisions(&p(), &running.id)
            .unwrap()
            .is_empty()
    );

    let current = repo.change(&p(), &running.id).unwrap();
    let plans =
        DefinitionPlanRepository::open(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let basis = DefinitionRevisionBasis::from_change(&current).unwrap();
    let mut proposal = proposal(&basis, None, Some("Plan documents"));
    proposal.documents = Some(crate::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "P2".into(),
        design: "D2".into(),
        tasks: "T2".into(),
        specs: Vec::new(),
    });
    proposal.projection_metadata = Some("schema: spec-driven\n".into());
    proposal.source_documents_fingerprint = "observed".into();
    let content = RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: running.id.clone(),
        locale: "en-US".into(),
        proposal,
    };
    let version = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "projection-plan",
                request_digest: "projection-digest",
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

    let saved = apply(
        &mut repo,
        &current,
        1,
        Some((&version.plan_id, &version.version_id)),
        version.content.proposal.clone(),
    )
    .unwrap();
    assert!(saved.definition_documents.is_some());
    let revisions = repo
        .definition_workspace_revisions(&p(), &running.id)
        .unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!(
        revisions[0].plan_id.as_deref(),
        Some(version.plan_id.as_str())
    );

    repo.finish_definition_workspace_revision(
        &p(),
        &running.id,
        1,
        Some((&version.plan_id, &version.version_id)),
    )
    .unwrap();
    assert!(
        repo.definition_workspace_revisions(&p(), &running.id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn human_decisions_keep_legacy_and_plan_identity_apart() {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let basis = DefinitionRevisionBasis::from_change(&running).unwrap();
    repo.update_change(&p(), &running.id, &[c("legacy-proposal")], &[], |store| {
        store.propose_definition_revision(
            &p(),
            &running.id,
            basis.frozen_revision,
            proposal(&basis, None, Some("Legacy pending")),
            c("legacy-proposal"),
        )
    })
    .unwrap();

    let plans =
        DefinitionPlanRepository::open(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let content = RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: running.id.clone(),
        locale: "en-US".into(),
        proposal: proposal(&basis, None, Some("Plan pending")),
    };
    let version = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "identity-plan",
                request_digest: "identity-digest",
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
    let mut later = content.clone();
    later.proposal.description = Some("Plan later".into());
    let later = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "identity-plan-2",
                request_digest: "identity-digest-2",
                content: &later,
                material_commit: "fixed",
                source_ref: "main",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(later.sequence, 2);

    let projection = repo.human_decisions(&p(), &running.id).unwrap();
    let identities: Vec<_> = projection
        .items
        .iter()
        .filter_map(|item| match item {
            crate::authority::HumanDecisionItem::DefinitionRevision {
                proposal_revision,
                plan_id,
                version_id,
                ..
            } => Some((*proposal_revision, plan_id.clone(), version_id.clone())),
            _ => None,
        })
        .collect();
    assert!(
        identities
            .iter()
            .any(|(revision, plan, version)| *revision == 1 && plan.is_none() && version.is_none())
    );
    assert!(identities.iter().any(|(revision, plan, version_ref)| {
        *revision == 2
            && plan.as_deref() == Some(later.plan_id.as_str())
            && version_ref.as_deref() == Some(later.version_id.as_str())
    }));
    assert_eq!(projection.waiting.definition_revision, Some(2));
    assert_eq!(
        projection.waiting.definition_plan_id.as_deref(),
        Some(later.plan_id.as_str())
    );
    assert_eq!(
        projection.waiting.definition_version_id.as_deref(),
        Some(later.version_id.as_str())
    );
    let pending = |revision: u64, plan: Option<&str>| {
        projection.items.iter().any(|item| {
            matches!(
                item,
                crate::authority::HumanDecisionItem::DefinitionRevision {
                    proposal_revision,
                    plan_id,
                    pending: true,
                    ..
                } if *proposal_revision == revision && plan_id.as_deref() == plan
            )
        })
    };
    assert!(pending(2, Some(later.plan_id.as_str())));
    assert!(!pending(1, None));

    let json = serde_json::to_value(&projection).unwrap();
    let items = json["items"].as_array().unwrap();
    let plan_item = items
        .iter()
        .find(|item| item["planId"].as_str() == Some(later.plan_id.as_str()))
        .expect("plan identity must be serialized as planId");
    assert_eq!(plan_item["versionId"], later.version_id);
    assert!(plan_item.get("plan_id").is_none());
    assert!(plan_item.get("version_id").is_none());
    let legacy_item = items
        .iter()
        .find(|item| item["proposalRevision"] == 1 && item.get("planId").is_none())
        .expect("legacy identity must not carry a plan");
    assert!(legacy_item.get("versionId").is_none());
    assert_eq!(json["waiting"]["definitionPlanId"], later.plan_id);
    assert_eq!(json["waiting"]["definitionVersionId"], later.version_id);
}

#[test]
fn decided_plan_revision_stays_readable_in_human_decisions() {
    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    let basis = DefinitionRevisionBasis::from_change(&running).unwrap();
    let plans =
        DefinitionPlanRepository::open(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let content = RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: running.id.clone(),
        locale: "en-US".into(),
        proposal: proposal(&basis, None, Some("Plan decision")),
    };
    let version = plans
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "decided-plan",
                request_digest: "decided-digest",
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
    let revision = u64::try_from(version.sequence).unwrap();
    let item = |projection: &crate::authority::HumanDecisionProjection| {
        projection.items.iter().find_map(|item| match item {
            crate::authority::HumanDecisionItem::DefinitionRevision {
                proposal_revision,
                plan_id,
                version_id,
                pending,
                ..
            } if *proposal_revision == revision
                && plan_id.as_deref() == Some(version.plan_id.as_str())
                && version_id.as_deref() == Some(version.version_id.as_str()) =>
            {
                Some(*pending)
            }
            _ => None,
        })
    };
    let before = repo.human_decisions(&p(), &running.id).unwrap();
    assert_eq!(before.waiting.definition_revision, Some(revision));
    assert_eq!(item(&before), Some(true));

    apply(
        &mut repo,
        &running,
        revision,
        Some((&version.plan_id, &version.version_id)),
        version.content.proposal.clone(),
    )
    .unwrap();
    plans
        .record_revision_plan_decision(
            "decided-plan",
            &version.plan_id,
            &version.version_id,
            "accept",
            Some(&serde_json::json!({"stage": "Running"}).to_string()),
            |_| {},
        )
        .unwrap();

    let after = repo.human_decisions(&p(), &running.id).unwrap();
    assert!(!after.waiting.is_waiting());
    assert_eq!(
        item(&after),
        Some(false),
        "a decided plan revision remains as readable history"
    );
}
