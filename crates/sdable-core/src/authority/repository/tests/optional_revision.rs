#![cfg(test)]
use super::*;
use crate::{
    authority::definition_revision::DefinitionRevisionProposal,
    error::ErrorInput,
    session::{DefinitionPreparation, SessionStore},
};

fn documents(text: &str) -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: text.into(),
        design: "设计".into(),
        tasks: "任务".into(),
        specs: vec![],
    }
}

fn requirement(text: &str) -> RequirementDefinition {
    RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "revision".into(),
        operation: RequirementOperation::Modified,
        content: text.into(),
        scenarios: vec!["- **WHEN** Human confirms\n- **THEN** the change is saved".into()],
    }
}

fn fixture(
    with_documents: bool,
    is_ready: bool,
) -> (tempfile::TempDir, AuthorityRepository, ChangeRecord) {
    let (dir, mut repo, mut draft) = repo();
    if with_documents {
        draft = repo
            .update_change(&p(), &draft.id, &[c("definition")], &[], |store| {
                store
                    .record_definition(
                        &p(),
                        &draft.id,
                        c("definition"),
                        draft.revision,
                        "main".into(),
                        "basis".into(),
                        "documents".into(),
                        documents("原方案"),
                        vec![],
                        vec![requirement("原要求")],
                    )
                    .map_err(ErrorInput::from)
            })
            .unwrap();
    }
    let mut change = run(&mut repo, &draft);
    if is_ready {
        change = ready(&mut repo, &change);
    }
    (dir, repo, change)
}

fn proposal(change: &ChangeRecord, mask: u8) -> DefinitionRevisionProposal {
    DefinitionRevisionProposal {
        source_context_files: None,
        preparation: Some(DefinitionPreparation::revision_fixture(change)),
        source_document_files: (mask & 4 != 0).then(Default::default),
        projection_metadata: (mask & 4 != 0).then(|| "schema: spec-driven\n".into()),
        source_documents_fingerprint: if mask & 4 != 0 {
            "observed".into()
        } else {
            String::new()
        },
        description: (mask & 2 != 0).then(|| "拟议描述".into()),
        documents: (mask & 4 != 0).then(|| documents("拟议方案")),
        spec_impacts: vec![],
        requirements: if mask & 4 != 0 {
            vec![requirement("拟议要求")]
        } else {
            vec![]
        },
        title: (mask & 1 != 0).then(|| "拟议标题".into()),
        review: None,
        source_directory_exists: None,
    }
}

fn submit(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    input: DefinitionRevisionProposal,
) -> Result<ChangeRecord, ErrorInput> {
    repo.update_change(&p(), &change.id, &[c("proposal")], &[], |store| {
        store.propose_definition_revision(
            &p(),
            &change.id,
            change.frozen_definition.as_ref().unwrap().revision,
            input,
            c("proposal"),
        )
    })
}

fn approve(repo: &mut AuthorityRepository, proposed: &ChangeRecord) -> ChangeRecord {
    repo.update_change(&p(), &proposed.id, &[c("approve")], &[], |store| {
        store.approve_definition_revision(
            &p(),
            &proposed.id,
            proposed.definition_revision.as_ref().unwrap().revision,
            c("approve"),
        )
    })
    .unwrap()
}

#[test]
fn draft_partial_revision_preserves_existing_definition_and_requirements_after_reopen() {
    for mask in [1, 2] {
        let (dir, mut repo, draft) = repo();
        let before = repo
            .update_change(
                &p(),
                &draft.id,
                &[c("materialize-definition:original")],
                &[],
                |store| {
                    store
                        .record_definition(
                            &p(),
                            &draft.id,
                            c("materialize-definition:original"),
                            draft.revision,
                            "main".into(),
                            "original-validated-commit".into(),
                            crate::authority::definition_documents_fingerprint(&documents(
                                "原方案",
                            )),
                            documents("原方案"),
                            vec![],
                            vec![requirement("原要求")],
                        )
                        .map_err(ErrorInput::from)
                },
            )
            .unwrap();
        let input = proposal(&before, mask);
        let proposed = repo
            .update_change(&p(), &draft.id, &[c("proposal")], &[], |store| {
                store.propose_definition_revision(
                    &p(),
                    &draft.id,
                    None::<Revision>,
                    input,
                    c("proposal"),
                )
            })
            .unwrap();
        let applied = approve(&mut repo, &proposed);
        assert_eq!(applied.definition_documents, before.definition_documents);
        assert_eq!(
            applied.definition_fingerprint,
            before.definition_fingerprint
        );
        assert_eq!(applied.requirements, before.requirements);
        assert_eq!(applied.requirement_keys, before.requirement_keys);
        assert_eq!(applied.observation, before.observation);
        assert_eq!(applied.stage, Stage::Draft);
        drop(repo);
        let reopened =
            AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
        assert_eq!(reopened.change(&p(), &draft.id).unwrap(), applied);
        let (source, applicable) = reopened
            .definition_execution_receipt("original", &p(), &draft.id)
            .unwrap()
            .unwrap();
        assert_eq!(source, before);
        assert!(applicable);
    }
}

#[test]
fn draft_revision_survives_reopen_and_replays_original_approval() {
    let (dir, mut repo, draft) = repo();
    let input = proposal(&draft, 7);
    let proposed = repo
        .update_change(&p(), &draft.id, &[c("draft-proposal")], &[], |store| {
            store.propose_definition_revision(
                &p(),
                &draft.id,
                None::<Revision>,
                input.clone(),
                c("draft-proposal"),
            )
        })
        .unwrap();
    let revision = proposed.definition_revision.as_ref().unwrap().revision;
    let applied = repo
        .update_change(&p(), &draft.id, &[c("draft-approve")], &[], |store| {
            store.approve_definition_revision(&p(), &draft.id, revision, c("draft-approve"))
        })
        .unwrap();
    assert_eq!(applied.stage, Stage::Draft);
    assert!(applied.frozen_definition.is_none());
    assert_eq!(
        applied.observation.as_ref().unwrap().commit,
        "prepared-commit"
    );
    drop(repo);
    let mut reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    assert_eq!(reopened.change(&p(), &draft.id).unwrap(), applied);
    let replayed = reopened
        .update_change(&p(), &draft.id, &[c("draft-approve")], &[], |store| {
            store.approve_definition_revision(&p(), &draft.id, revision, c("draft-approve"))
        })
        .unwrap();
    assert_eq!(replayed, applied);
    assert_eq!(
        reopened
            .definition_revision_result(&p(), &draft.id, &c("draft-approve"))
            .unwrap(),
        Some(applied)
    );
}

fn complete(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    revision: Revision,
) -> ChangeRecord {
    repo.finish_definition_workspace_revision(&p(), &change.id, revision, None)
        .unwrap();
    repo.change(&p(), &change.id).unwrap()
}

#[test]
fn optional_revision_combinations_apply_once_after_confirmation() {
    for is_ready in [false, true] {
        for with_documents in [false, true] {
            for mask in 1..8 {
                let (dir, mut repo, before) = fixture(with_documents, is_ready);
                let proposed = submit(&mut repo, &before, proposal(&before, mask)).unwrap();
                assert_eq!(proposed.title, before.title);
                assert_eq!(proposed.description, before.description);
                assert_eq!(proposed.definition_documents, before.definition_documents);
                assert_eq!(proposed.frozen_definition, before.frozen_definition);
                assert_eq!(proposed.candidate_basis, before.candidate_basis);
                assert_eq!(proposed.stage, before.stage);
                let pending = proposed.definition_revision.as_ref().unwrap();
                let original = pending.proposal.as_ref().unwrap();
                let impact = original.impact(&proposed);
                assert_eq!(impact.title_changed, mask & 1 != 0);
                assert_eq!(impact.description_changed, mask & 2 != 0);
                assert_eq!(impact.documents_changed, mask & 4 != 0);
                let approved = approve(&mut repo, &proposed);
                assert_eq!(
                    approved.title,
                    if mask & 1 != 0 {
                        "拟议标题"
                    } else {
                        &before.title
                    }
                );
                assert_eq!(
                    approved.description,
                    if mask & 2 != 0 {
                        "拟议描述"
                    } else {
                        &before.description
                    }
                );
                if mask & 4 == 0 {
                    assert_eq!(approved.definition_documents, before.definition_documents);
                    assert_eq!(
                        approved.definition_fingerprint,
                        before.definition_fingerprint
                    );
                    assert_eq!(approved.requirements, before.requirements);
                    assert_eq!(approved.spec_impacts, before.spec_impacts);
                    assert!(approved.definition_revision.is_none());
                } else {
                    assert_eq!(approved.definition_documents, Some(documents("拟议方案")));
                    assert_eq!(approved.requirements[0].content, "拟议要求");
                    assert!(approved.definition_revision.is_none());
                    assert_eq!(
                        repo.definition_workspace_revisions(&p(), &before.id)
                            .unwrap()
                            .len(),
                        1
                    );
                }
                if mask & 6 == 0 {
                    assert_eq!(approved.stage, before.stage);
                    assert_eq!(approved.stage_entry_times, before.stage_entry_times);
                    assert_eq!(approved.frozen_definition, before.frozen_definition);
                    assert_eq!(approved.candidate_basis, before.candidate_basis);
                } else {
                    assert_eq!(approved.stage, Stage::Running);
                    assert_ne!(approved.frozen_definition, before.frozen_definition);
                    assert!(approved.candidate_basis.is_none());
                }
                assert_eq!(approved.id, before.id);
                assert_eq!(approved.attempt_id, before.attempt_id);
                drop(repo);
                let mut repo =
                    AuthorityRepository::open(&dir.path().join("authority.sqlite3")).unwrap();
                assert_eq!(repo.change(&p(), &before.id).unwrap(), approved);
                assert_eq!(approve(&mut repo, &proposed), approved);
                assert_eq!(
                    repo.definition_proposal_review_at_revision(&p(), &before.id, pending.revision)
                        .unwrap()
                        .map(|review| review.proposal),
                    Some(original.clone()),
                );
                if mask & 4 != 0 {
                    let finished = complete(&mut repo, &approved, pending.revision);
                    assert!(finished.definition_revision.is_none());
                    assert_eq!(finished.title, approved.title);
                    assert_eq!(finished.frozen_definition, approved.frozen_definition);
                }
            }
        }
    }
}

#[test]
fn supplied_unchanged_body_keeps_ready_and_has_no_projection() {
    for is_ready in [false, true] {
        let (_dir, mut repo, before) = fixture(true, is_ready);
        let mut input = proposal(&before, 1);
        input.description = Some(before.description.clone());
        input.documents = before.definition_documents.clone();
        let proposed = submit(&mut repo, &before, input).unwrap();
        let stored = proposed
            .definition_revision
            .as_ref()
            .unwrap()
            .proposal
            .as_ref()
            .unwrap();
        assert!(!stored.requires_projection(&proposed));
        let result = approve(&mut repo, &proposed);
        assert_eq!(result.title, "拟议标题");
        assert_eq!(result.stage, before.stage);
        assert_eq!(result.frozen_definition, before.frozen_definition);
        assert_eq!(result.candidate_basis, before.candidate_basis);
        assert_eq!(result.requirements, before.requirements);
        assert_eq!(result.definition_documents, before.definition_documents);
        assert!(result.definition_revision.is_none());
    }
}

#[test]
fn omitted_description_keeps_saved_description_after_application_and_projection() {
    for mask in [1, 4, 5] {
        let (_dir, mut repo, before) = fixture(true, false);
        let edited = repo
            .update_change(&p(), &before.id, &[c("save")], &[], |store| {
                store.save_definition_description(
                    &p(),
                    &before.id,
                    before.revision,
                    "已保存的人工编辑".into(),
                    c("save"),
                )
            })
            .unwrap();
        assert_eq!(edited.description, "已保存的人工编辑");
        assert_eq!(edited.revision, before.revision + 1);
        let proposed = submit(&mut repo, &edited, proposal(&edited, mask)).unwrap();
        let revision = proposed.definition_revision.as_ref().unwrap().revision;
        let mut applied = approve(&mut repo, &proposed);
        if mask & 4 != 0 {
            applied = complete(&mut repo, &applied, revision);
        }
        assert_eq!(applied.description, "已保存的人工编辑");
        assert!(applied.definition_revision.is_none());
        DefinitionPreparation::revision_fixture(&applied);
    }
}

#[test]
fn a_title_change_after_preparation_requires_repreparation_for_any_proposal() {
    for mask in [1, 2] {
        let (_dir, mut repo, before) = fixture(false, false);
        let input = proposal(&before, mask);
        let updated = repo
            .update_change(&p(), &before.id, &[], &[], |authority| {
                let change = authority.changes.get_mut(&before.id).unwrap();
                change.title = "并发标题".into();
                change.revision += 1;
                Ok(change.clone())
            })
            .unwrap();
        let error = submit(&mut repo, &updated, input).unwrap_err();
        assert!(
            error.as_error().to_string().contains("material advanced"),
            "{error:?}"
        );
        assert_eq!(repo.change(&p(), &before.id).unwrap(), updated);
    }
    for mask in [1, 2] {
        let (_dir, mut repo, before) = fixture(false, false);
        let proposed = submit(&mut repo, &before, proposal(&before, mask)).unwrap();
        let updated = repo
            .update_change(&p(), &before.id, &[], &[], |authority| {
                let change = authority.changes.get_mut(&before.id).unwrap();
                change.title = "确认前改变的标题".into();
                change.revision += 1;
                Ok(change.clone())
            })
            .unwrap();
        let revision = proposed.definition_revision.as_ref().unwrap().revision;
        assert!(
            updated
                .check_definition_revision_confirmation(revision)
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("material advanced")
        );
        let result = repo.update_change(&p(), &before.id, &[c("approve")], &[], |authority| {
            authority.approve_definition_revision(&p(), &before.id, revision, c("approve"))
        });
        assert!(
            result
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("material advanced")
        );
        assert_eq!(repo.change(&p(), &before.id).unwrap(), updated);
    }
}

#[test]
fn replacement_database_rejects_joint_authority_and_session_write() {
    let (dir, mut repo, change) = repo();
    let path = dir.path().join("authority.sqlite3");
    std::fs::rename(&path, path.with_extension("replaced")).unwrap();
    crate::project_storage::ProjectDatabase::create(&path, &p()).unwrap();
    let result: Result<((), SessionStore), ErrorInput> = repo.update_change_with_sessions(
        &p(),
        &change.id,
        &[],
        &SessionStore::default(),
        |_, _| Ok(()),
    );
    assert!(result.is_err());
}

#[test]
fn replacement_database_rejects_each_authority_write_family() {
    let (dir, mut repo, change) = repo();
    let path = dir.path().join("authority.sqlite3");
    std::fs::rename(&path, path.with_extension("replaced")).unwrap();
    crate::project_storage::ProjectDatabase::create(&path, &p()).unwrap();

    assert!(
        repo.orchestration()
            .configure_orchestration(&p(), 0, 2, 2)
            .is_err()
    );
    let preparation = crate::acceptance::preparation_requests::PreparationRequest {
        command_id: "preparation".into(),
        project_id: p(),
        change_id: change.id.clone(),
        revision: change.revision,
        acceptance_basis: "basis".into(),
    };
    assert!(
        repo.accept_preparation_requests()
            .begin(&preparation)
            .is_err()
    );
    assert!(
        repo.create_change(
            &p(),
            "replacement-create".to_owned().into(),
            CreateChangeInput {
                title: "replacement".into(),
                description: "must not write the replacement database".into(),
                ..Default::default()
            },
        )
        .is_err()
    );
}
