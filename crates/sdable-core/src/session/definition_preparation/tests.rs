#![cfg(test)]
use super::*;
use crate::authority::definition_revision::DefinitionRevisionProposal;
use crate::authority::{CreateChangeInput, DefinitionDocuments};
use crate::authority_storage::AuthorityRepository;

struct Fixture {
    dir: tempfile::TempDir,
    repo: AuthorityRepository,
    change: ChangeRecord,
    sessions: SessionStore,
    session: SessionId,
    turn: TurnId,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("prepared".to_owned());
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite"), &project).unwrap();
    let draft = repo
        .create_change(
            &project,
            "create".to_owned().into(),
            CreateChangeInput {
                title: "Prepared revision".into(),
                description: "Original intent".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let change = repo
        .update_change(
            &project,
            &draft.id,
            &["run".to_owned().into()],
            &[],
            |store| {
                store
                    .begin_running_with_basis(
                        &project,
                        &draft.id,
                        "run".to_owned().into(),
                        draft.revision,
                        "attempt".to_owned().into(),
                        draft.workspace.id.clone().unwrap(),
                        "main".into(),
                        "initial-head".into(),
                        "frozen-fingerprint".into(),
                        vec![],
                    )
                    .map_err(ErrorInput::from)
            },
        )
        .unwrap();
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_change_session(
            &project,
            change.id.clone(),
            vec![],
            Stage::Running,
            change.attempt_id.clone(),
            "agent".into(),
            "source".into(),
        )
        .unwrap()
        .id;
    let turn = TurnId::from("actual-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &session,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    sessions
        .persist_project_delta(
            &dir.path().join("project.sqlite"),
            &project,
            &SessionStore::default(),
        )
        .unwrap();
    Fixture {
        dir,
        repo,
        change,
        sessions,
        session,
        turn,
    }
}

fn preparation(f: &Fixture, request: &str) -> DefinitionPreparation {
    let mut preparation = DefinitionPreparation::revision_fixture(&f.change);
    preparation.turn_id = f.turn.clone();
    preparation.request_id = Some(request.into());
    preparation
}

fn proposal(preparation: DefinitionPreparation, description: &str) -> DefinitionRevisionProposal {
    DefinitionRevisionProposal {
        source_context_files: None,
        title: None,
        review: None,
        source_directory_exists: None,
        preparation: Some(preparation),
        source_document_files: Some(BTreeMap::new()),
        projection_metadata: Some("schema: spec-driven\n".into()),
        source_documents_fingerprint: "observed-target-files".into(),
        description: Some(description.into()),
        documents: Some(DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
            contexts: Vec::new(),
            proposal: "proposal".into(),
            design: "design".into(),
            tasks: "tasks".into(),
            specs: vec![],
        }),
        spec_impacts: vec![],
        requirements: vec![],
    }
}

fn record(
    f: &mut Fixture,
    preparation: DefinitionPreparation,
    prior: Option<&DefinitionPreparation>,
) {
    let previous = f.sessions.clone();
    f.sessions
        .record_definition_preparation_binding(&f.session, &f.turn, preparation, prior)
        .unwrap();
    f.sessions
        .persist_project_delta(
            &f.dir.path().join("project.sqlite"),
            &f.change.project_id,
            &previous,
        )
        .unwrap();
}

#[test]
fn revision_request_is_reserved_before_completion_and_keeps_its_original_basis() {
    let mut f = fixture();
    let original = preparation(&f, "revision-request");
    let prior = f.sessions.clone();
    f.sessions
        .reserve_definition_revision_preparation(&f.session, &f.turn, original.clone(), None)
        .unwrap();
    let path = f.dir.path().join("project.sqlite");
    f.sessions
        .persist_project_delta(&path, &f.change.project_id, &prior)
        .unwrap();
    let pending = SessionStore::read_project_scope(
        &path,
        &f.change.project_id,
        &SessionReadScope::Session(f.session.clone()),
    )
    .unwrap();
    let reserved = pending
        .definition_revision_preparation_reservation(&f.session, &f.turn, "revision-request")
        .unwrap()
        .unwrap();
    assert!(!reserved.completed);
    assert_eq!(reserved.preparation, original);
    assert!(pending.definition_preparation_binding(&f.turn).is_none());
    assert!(
        pending
            .ensure_definition_revision_preparation(&f.session, &f.turn, &original)
            .is_err()
    );
    let mut complete = pending.clone();
    complete
        .record_definition_revision_preparation(&f.session, &f.turn, original.clone(), None)
        .unwrap();
    complete
        .persist_project_delta(&path, &f.change.project_id, &pending)
        .unwrap();
    let reopened = SessionStore::read_project_scope(
        &path,
        &f.change.project_id,
        &SessionReadScope::Session(f.session.clone()),
    )
    .unwrap();
    assert_eq!(
        reopened.definition_preparation_binding(&f.turn),
        Some(original.clone())
    );
    assert!(
        reopened
            .ensure_definition_revision_preparation(&f.session, &f.turn, &original)
            .is_ok()
    );
    assert!(
        reopened
            .definition_revision_preparation_reservation(&f.session, &f.turn, "revision-request")
            .unwrap()
            .unwrap()
            .completed
    );

    let mut refreshed = reopened.clone();
    let mut advanced = preparation(&f, "new-revision-request");
    advanced.material_commit = "advanced-ref-head".into();
    refreshed
        .reserve_definition_revision_preparation(
            &f.session,
            &f.turn,
            advanced.clone(),
            Some(&original),
        )
        .unwrap();
    refreshed
        .persist_project_delta(&path, &f.change.project_id, &reopened)
        .unwrap();
    let mut completed = refreshed.clone();
    completed
        .record_definition_revision_preparation(
            &f.session,
            &f.turn,
            advanced.clone(),
            Some(&original),
        )
        .unwrap();
    completed
        .persist_project_delta(&path, &f.change.project_id, &refreshed)
        .unwrap();
    let mut loaded = SessionStore::read_project_snapshot(&path, &f.change.project_id).unwrap();
    let replay = loaded
        .record_definition_revision_preparation(&f.session, &f.turn, original.clone(), None)
        .unwrap();
    assert_eq!(replay, original);
    assert_eq!(
        loaded.definition_preparation_binding(&f.turn),
        Some(advanced)
    );
}

#[test]
fn explicit_prepare_cas_survives_reload_and_preserves_request_identity() {
    let mut f = fixture();
    let original = preparation(&f, "prepare-1");
    record(&mut f, original.clone(), None);
    assert_eq!(
        f.sessions
            .record_definition_preparation_binding(&f.session, &f.turn, original.clone(), None)
            .unwrap(),
        original
    );
    let path = f.dir.path().join("project.sqlite");
    let scoped = SessionStore::read_project_scope(
        &path,
        &f.change.project_id,
        &crate::session::SessionReadScope::Turn(f.turn.clone()),
    )
    .unwrap();
    assert_eq!(
        scoped.definition_preparation_binding(&f.turn),
        Some(original.clone())
    );
    let mut drift = original.clone();
    drift.material_commit = "advanced-ref-head".into();
    assert!(
        f.sessions
            .record_definition_preparation_binding(
                &f.session,
                &f.turn,
                drift.clone(),
                Some(&original)
            )
            .is_err()
    );
    f.change = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["edit".to_owned().into()],
            &[],
            |store| {
                store.save_definition_description(
                    &f.change.project_id,
                    &f.change.id,
                    f.change.revision,
                    "Explicit new effective description".into(),
                    "edit".to_owned().into(),
                )
            },
        )
        .unwrap();
    assert!(
        original
            .revision_basis
            .as_ref()
            .unwrap()
            .check_current(&f.change)
            .is_err()
    );
    drift.request_id = Some("prepare-2".into());
    drift.revision_basis = Some(DefinitionRevisionBasis::from_change(&f.change).unwrap());
    assert!(
        f.sessions
            .record_definition_preparation_binding(&f.session, &f.turn, drift.clone(), None)
            .is_err()
    );
    record(&mut f, drift.clone(), Some(&original));
    assert!(
        f.sessions
            .ensure_definition_revision_preparation(&f.session, &f.turn, &original)
            .is_err()
    );
    assert_eq!(
        SessionStore::read_project_snapshot(&path, &f.change.project_id)
            .unwrap()
            .definition_preparation_binding(&f.turn),
        Some(drift)
    );
}

#[test]
fn prepared_revision_rejects_material_advance_but_allows_workspace_change() {
    let mut f = fixture();
    let original = preparation(&f, "prepare");
    record(&mut f, original.clone(), None);
    f.repo
        .db
        .execute(
            "UPDATE changes SET revision=revision+1 WHERE id=?1",
            [f.change.id.as_str()],
        )
        .unwrap();
    let actual = f.repo.change(&f.change.project_id, &f.change.id).unwrap();
    assert_ne!(actual.revision, f.change.revision);
    assert!(
        original
            .revision_basis
            .as_ref()
            .unwrap()
            .check_current(&actual)
            .is_err(),
        "a material revision advance requires re-preparation"
    );
    for mutate in 0..2 {
        let mut changed = f.change.clone();
        match mutate {
            0 => changed.destination_ref = Some("another-target".into()),
            _ => changed.workspace.id = Some("other-workspace".to_owned().into()),
        }
        assert_eq!(
            original
                .revision_basis
                .as_ref()
                .unwrap()
                .check_current(&changed)
                .is_ok(),
            mutate == 1,
            "only an execution workspace change leaves the prepared Host material applicable",
        );
    }
    let mut missing_metadata = proposal(original.clone(), &f.change.description);
    missing_metadata.projection_metadata = None;
    assert!(
        f.repo
            .update_change(
                &f.change.project_id,
                &f.change.id,
                &["missing-metadata".to_owned().into()],
                &[],
                |store| {
                    store.propose_definition_revision(
                        &f.change.project_id,
                        &f.change.id,
                        original.revision_basis.as_ref().unwrap().frozen_revision,
                        missing_metadata,
                        "missing-metadata".to_owned().into(),
                    )
                }
            )
            .is_err()
    );
    let mut unbound = proposal(original.clone(), &f.change.description);
    unbound.preparation = None;
    assert!(
        f.repo
            .update_change(
                &f.change.project_id,
                &f.change.id,
                &["unbound".to_owned().into()],
                &[],
                |store| {
                    store.propose_definition_revision(
                        &f.change.project_id,
                        &f.change.id,
                        original.revision_basis.as_ref().unwrap().frozen_revision,
                        unbound,
                        "unbound".to_owned().into(),
                    )
                }
            )
            .is_err()
    );
    let refreshed_preparation = {
        let mut preparation = DefinitionPreparation::revision_fixture(&actual);
        preparation.turn_id = f.turn.clone();
        preparation.request_id = Some("after-bump".into());
        preparation
    };
    record(&mut f, refreshed_preparation.clone(), Some(&original));
    let proposed = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["propose".to_owned().into()],
            &[],
            |store| {
                store.propose_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    refreshed_preparation
                        .revision_basis
                        .as_ref()
                        .unwrap()
                        .frozen_revision,
                    proposal(refreshed_preparation.clone(), &f.change.description),
                    "propose".to_owned().into(),
                )
            },
        )
        .unwrap();
    assert_eq!(proposed.description, f.change.description);
    let approved = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["approve".to_owned().into()],
            &[],
            |store| {
                store.approve_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    proposed.definition_revision.as_ref().unwrap().revision,
                    "approve".to_owned().into(),
                )
            },
        )
        .unwrap();
    assert!(approved.definition_revision.is_none());
    let pending = f
        .repo
        .definition_workspace_revisions(&f.change.project_id, &f.change.id)
        .unwrap();
    assert_eq!(
        pending[0].revision,
        proposed.definition_revision.unwrap().revision
    );
}

#[test]
fn clearing_or_withdrawing_a_proposal_never_revives_an_older_preparation() {
    let mut f = fixture();
    let original = preparation(&f, "original-prepare");
    record(&mut f, original.clone(), None);
    let proposed = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["first-proposal".to_owned().into()],
            &[],
            |store| {
                store.propose_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    original.revision_basis.as_ref().unwrap().frozen_revision,
                    proposal(original.clone(), &f.change.description),
                    "first-proposal".to_owned().into(),
                )
            },
        )
        .unwrap();
    f.change = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["discard".to_owned().into()],
            &[],
            |store| {
                store.discard_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    proposed.definition_revision.as_ref().unwrap().revision,
                    "discard".to_owned().into(),
                )
            },
        )
        .unwrap();
    assert!(f.change.definition_revision.is_none());
    assert_eq!(f.change.frozen_definition, proposed.frozen_definition);
    assert_ne!(
        f.change.definition_edit_revision,
        original
            .revision_basis
            .as_ref()
            .unwrap()
            .definition_edit_revision
    );
    assert!(
        original
            .revision_basis
            .as_ref()
            .unwrap()
            .check_current(&f.change)
            .is_ok(),
        "discarding a proposal does not advance effective material"
    );
    let refreshed = preparation(&f, "after-discard");
    record(&mut f, refreshed.clone(), Some(&original));
    let proposed = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["new-output".to_owned().into()],
            &[],
            |store| {
                store.propose_definition_revision(
                    &f.change.project_id,
                    &f.change.id,
                    refreshed.revision_basis.as_ref().unwrap().frozen_revision,
                    proposal(refreshed.clone(), &f.change.description),
                    "new-output".to_owned().into(),
                )
            },
        )
        .unwrap();
    f.change = f
        .repo
        .update_change(
            &f.change.project_id,
            &f.change.id,
            &["withdraw".to_owned().into()],
            &[],
            |store| {
                store.withdraw_definition_proposal(
                    &f.change.project_id,
                    &f.change.id,
                    proposed.definition_revision.as_ref().unwrap().revision,
                    "withdraw".to_owned().into(),
                )
            },
        )
        .unwrap();
    assert!(f.change.definition_revision.is_none());
    assert!(
        refreshed
            .revision_basis
            .as_ref()
            .unwrap()
            .check_current(&f.change)
            .is_ok(),
        "withdrawing a proposal does not advance effective material"
    );
    let latest = preparation(&f, "after-withdraw");
    record(&mut f, latest.clone(), Some(&refreshed));
    latest
        .revision_basis
        .as_ref()
        .unwrap()
        .check_current(&f.change)
        .unwrap();
    let restored = f.repo.change(&f.change.project_id, &f.change.id).unwrap();
    assert_eq!(
        restored.definition_edit_revision,
        f.change.definition_edit_revision
    );
}
