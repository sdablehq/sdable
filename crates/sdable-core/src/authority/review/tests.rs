#![cfg(test)]
use super::*;
fn ready() -> (AuthorityStore, ProjectId, ChangeId) {
    let mut store = AuthorityStore::default();
    let project = ProjectId::from("review-project".to_string());
    let created = store
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            "Review".into(),
        )
        .unwrap();
    let change = store.changes.get_mut(&created.id).unwrap();
    change.stage = Stage::Ready;
    change.candidate_basis = Some("candidate-1".into());
    for key in ["r1", "r2"] {
        change.requirements.push(RequirementRecord {
            id: RequirementId::from(key.to_string()),
            change_id: created.id.clone(),
            kind: RequirementKind::VisualResult,
            spec: String::new(),
            operation: RequirementOperation::Added,
            content: key.into(),
            scenarios: vec![],
            content_fingerprint: key.into(),
        });
    }
    (store, project, created.id)
}
fn comments() -> ReviewComments {
    ReviewComments {
        observations: Vec::new(),
        requirements: BTreeMap::from([
            ("r1".into(), "missing failure case".into()),
            ("r2".into(), "unreadable proof".into()),
        ]),
        overall: String::new(),
    }
}

#[test]
fn saved_review_survives_restart_and_rework_submits_all_once() {
    let (mut store, project, id) = ready();
    let initial = store.review_draft(&project, &id).unwrap().unwrap();
    let saved = store
        .save_review_draft(
            &project,
            &id,
            "candidate-1",
            initial.revision,
            comments(),
            CommandId::from("save".to_string()),
        )
        .unwrap();
    assert_eq!(store.changes[&id].stage, Stage::Ready);
    let mut restored: AuthorityStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    assert_eq!(
        restored.review_draft(&project, &id).unwrap(),
        Some(saved.clone())
    );
    assert!(restored.has_pending_review(&id));
    let result = restored
        .transition(
            &project,
            &id,
            CommandId::from("rework".to_string()),
            saved.revision,
            Stage::Running,
            TransitionOwner::W1,
        )
        .unwrap();
    assert_eq!(
        restored.latest_rework_review(&id).unwrap().comments,
        comments()
    );
    assert!(!restored.has_pending_review(&id));
    assert_eq!(
        restored
            .transition(
                &project,
                &id,
                CommandId::from("rework".to_string()),
                saved.revision,
                Stage::Running,
                TransitionOwner::W1
            )
            .unwrap(),
        result
    );
    assert_eq!(restored.reviews.submitted[&id].len(), 1);
}

#[test]
fn concurrent_review_draft_save_is_rejected_and_input_is_preserved() {
    let (mut store, project, id) = ready();
    let initial = store.review_draft(&project, &id).unwrap().unwrap();
    assert!(
        save(
            &mut store,
            &project,
            &id,
            "other",
            initial.draft_version,
            comments(),
            "stale"
        )
        .is_err(),
        "a different Candidate is not the reviewed one"
    );
    let saved = save(
        &mut store,
        &project,
        &id,
        "candidate-1",
        initial.draft_version,
        comments(),
        "save",
    )
    .unwrap();
    assert_eq!(
        save(
            &mut store,
            &project,
            &id,
            "candidate-1",
            initial.draft_version,
            comments(),
            "save"
        )
        .unwrap(),
        saved,
        "the same command replays its original draft"
    );
    let concurrent = ReviewComments {
        observations: Vec::new(),
        overall: "concurrent".into(),
        ..Default::default()
    };
    assert!(
        save(
            &mut store,
            &project,
            &id,
            "candidate-1",
            initial.draft_version,
            concurrent.clone(),
            "second",
        )
        .is_err(),
        "a save from the pre-save version cannot overwrite the first input"
    );
    assert_eq!(
        store.review_draft(&project, &id).unwrap().unwrap().comments,
        comments(),
        "the rejected request leaves the first input intact"
    );
    let reloaded = store.review_draft(&project, &id).unwrap().unwrap();
    let corrected = save(
        &mut store,
        &project,
        &id,
        "candidate-1",
        reloaded.draft_version,
        concurrent,
        "second",
    )
    .unwrap();
    assert_eq!(corrected.comments.overall, "concurrent");
    let foreign = ReviewComments {
        observations: Vec::new(),
        requirements: BTreeMap::from([("foreign".into(), "gap".into())]),
        overall: String::new(),
    };
    assert!(
        save(
            &mut store,
            &project,
            &id,
            "candidate-1",
            corrected.draft_version,
            foreign,
            "foreign"
        )
        .is_err()
    );
    assert!(
        save(
            &mut store,
            &project,
            &id,
            "candidate-1",
            corrected.draft_version,
            ReviewComments::default(),
            "save"
        )
        .is_err(),
        "the same command with a different payload conflicts"
    );
    let cleared = save(
        &mut store,
        &project,
        &id,
        "candidate-1",
        corrected.draft_version,
        ReviewComments::default(),
        "clear",
    )
    .unwrap();
    assert!(cleared.comments.is_empty());
    assert!(!store.has_pending_review(&id));
}

fn save(
    store: &mut AuthorityStore,
    project: &ProjectId,
    id: &ChangeId,
    candidate: &str,
    version: Revision,
    comments: ReviewComments,
    command: &str,
) -> Result<ReviewDraft, ErrorInput> {
    store.save_review_draft(
        project,
        id,
        candidate,
        version,
        comments,
        CommandId::from(command.to_string()),
    )
}

#[test]
fn rework_is_rejected_after_an_unrelated_material_revision_advances() {
    let (mut store, project, id) = ready();
    let reviewed = store.changes[&id].revision;
    store.changes.get_mut(&id).unwrap().revision += 1;
    assert_eq!(
        store
            .commit_rework(
                &project,
                &id,
                CommandId::from("rework".to_string()),
                reviewed
            )
            .unwrap_err(),
        AuthorityError::StaleRevision {
            expected: reviewed,
            actual: reviewed + 1,
        }
    );
    assert_eq!(store.changes[&id].stage, Stage::Ready);
    let reworked = store
        .commit_rework(
            &project,
            &id,
            CommandId::from("rework-current".to_string()),
            reviewed + 1,
        )
        .unwrap();
    assert_eq!(reworked.stage, Stage::Running);
}

#[test]
fn saved_review_does_not_block_accept_and_remains_candidate_scoped_after_restart() {
    let (mut store, project, id) = ready();
    let saved = store
        .save_review_draft(
            &project,
            &id,
            "candidate-1",
            store.changes[&id].revision,
            comments(),
            CommandId::from("save".to_string()),
        )
        .unwrap();
    let revision = store.changes[&id].revision;
    let done = store
        .transition(
            &project,
            &id,
            CommandId::from("accept".to_string()),
            revision,
            Stage::Done,
            TransitionOwner::A1,
        )
        .unwrap();
    assert_eq!(done.stage, Stage::Done);
    let mut restored: AuthorityStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    assert_eq!(restored.review_draft(&project, &id).unwrap(), Some(saved));
    assert!(restored.latest_rework_review(&id).is_none());
    assert!(
        restored
            .review_draft(&ProjectId::from("foreign".to_string()), &id)
            .is_err()
    );
    assert!(
        restored
            .save_review_draft(
                &project,
                &id,
                "candidate-1",
                done.revision,
                ReviewComments::default(),
                CommandId::from("edit-done".to_string()),
            )
            .is_err()
    );
}

#[test]
fn absent_review_is_none_outside_editable_ready_without_inventing_history() {
    let (mut store, project, id) = ready();
    assert!(store.review_draft(&project, &id).unwrap().is_some());
    let revision = store.changes[&id].revision;
    let mut progress = AcceptProgress::new(project.clone(), id.clone(), revision, "accept".into());
    store.accept_progress.insert(id.clone(), progress.clone());
    assert_eq!(store.review_draft(&project, &id).unwrap(), None);
    progress.failed = true;
    store.accept_progress.insert(id.clone(), progress);
    assert!(store.review_draft(&project, &id).unwrap().is_some());
    store.accept_progress.remove(&id);
    store
        .transition(
            &project,
            &id,
            CommandId::from("accept".to_string()),
            revision,
            Stage::Done,
            TransitionOwner::A1,
        )
        .unwrap();
    assert_eq!(store.review_draft(&project, &id).unwrap(), None);
    assert!(
        store
            .review_draft(&ProjectId::from("foreign".to_string()), &id)
            .is_err()
    );
    assert!(
        store
            .review_draft(&project, &ChangeId::from("missing".to_string()))
            .is_err()
    );
}

#[test]
fn comments_version_stays_within_javascript_safe_integer_range() {
    for sample in [
        ReviewComments::default(),
        comments(),
        ReviewComments {
            observations: Vec::new(),
            overall: "x".repeat(4096),
            ..Default::default()
        },
    ] {
        assert!(
            comments_version(&sample) <= 9_007_199_254_740_991,
            "the draft version crosses the Tauri IPC as a JSON number"
        );
    }
}

#[test]
fn recorded_rework_replays_after_the_material_revision_advances() {
    let (mut store, project, id) = ready();
    let reviewed = store.changes[&id].revision;
    let first = store
        .commit_rework(
            &project,
            &id,
            CommandId::from("rework".to_string()),
            reviewed,
        )
        .unwrap();
    store.changes.get_mut(&id).unwrap().revision += 1;
    assert_eq!(
        store
            .commit_rework(
                &project,
                &id,
                CommandId::from("rework".to_string()),
                reviewed
            )
            .unwrap(),
        first,
        "an accepted Rework reads back its original receipt"
    );
}

#[test]
fn several_points_on_one_requirement_keep_their_own_scenes() {
    let (mut store, project, id) = ready();
    let initial = store.review_draft(&project, &id).unwrap().unwrap();
    let mut input = ReviewComments::default();
    for name in ["Open detail", "Return to board"] {
        input.observations.push(ReviewObservation {
            id: name.into(),
            requirement: "r1".into(),
            scene: name.into(),
            comment: "Late animation".into(),
            original: None,
        });
    }
    let save = |store: &mut AuthorityStore, comments| {
        store.save_review_draft(
            &project,
            &id,
            "candidate-1",
            initial.draft_version,
            comments,
            CommandId::from("observations".to_owned()),
        )
    };
    let mut repeated = input.clone();
    repeated.observations.push(input.observations[0].clone());
    assert!(save(&mut store, repeated).is_err());
    let mut unknown = input.clone();
    unknown.observations[0].original = Some("unrelated".into());
    assert!(save(&mut store, unknown).is_err());
    let saved = save(&mut store, input.clone()).unwrap();
    assert!(!saved.comments.is_empty());
    assert_eq!(saved, save(&mut store, input.clone()).unwrap());
    store
        .commit_rework(
            &project,
            &id,
            CommandId::from("rework".to_owned()),
            saved.revision,
        )
        .unwrap();
    assert_eq!(store.latest_rework_review(&id).unwrap().comments, input);
}
