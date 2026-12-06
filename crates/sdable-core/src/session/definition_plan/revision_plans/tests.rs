#![cfg(test)]

use super::*;
use crate::authority::ChangeId;
use crate::authority::definition_revision::DefinitionRevisionProposal;

fn content(change: &ChangeId) -> RevisionPlanContent {
    RevisionPlanContent {
        intent: RevisionIntent::Revision,
        change_id: change.clone(),
        locale: "zh-CN".into(),
        proposal: DefinitionRevisionProposal {
            source_context_files: None,
            preparation: None,
            source_document_files: None,
            projection_metadata: None,
            source_documents_fingerprint: String::new(),
            description: Some("New description".into()),
            documents: None,
            spec_impacts: Vec::new(),
            requirements: Vec::new(),
            title: None,
            review: None,
            source_directory_exists: None,
        },
    }
}

#[test]
fn revision_versions_append_to_one_stable_plan_and_read_back() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:revision-plans".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let repository = DefinitionPlanRepository::open(&path, &project).unwrap();
    let change = ChangeId::from("change:one".to_owned());

    let first = content(&change);
    let one = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-1",
                request_digest: "digest-1",
                content: &first,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let mut second = content(&change);
    second.proposal.description = Some("Second description".into());
    let two = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-2",
                request_digest: "digest-2",
                content: &second,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();

    assert_eq!(one.plan_id, two.plan_id);
    assert_eq!(one.sequence, 1);
    assert_eq!(two.sequence, 2);
    let (_, versions) = repository.revision_plan_versions(&one.plan_id).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(
        repository
            .latest_revision_plan_version(&change)
            .unwrap()
            .unwrap()
            .version_id,
        two.version_id
    );
    assert_eq!(
        repository.revision_plans_for_change(&change).unwrap().len(),
        1
    );
}

#[test]
fn only_the_latest_undecided_version_is_eligible_and_decisions_are_exact() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:revision-eligibility".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let repository = DefinitionPlanRepository::open(&path, &project).unwrap();
    let change = ChangeId::from("change:one".to_owned());
    let body = content(&change);
    let version = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-1",
                request_digest: "digest-1",
                content: &body,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();

    assert!(
        repository
            .eligible_revision_plan_version(
                &change,
                &version.plan_id,
                &version.version_id,
                &version.fingerprint
            )
            .unwrap()
            .is_some()
    );
    let mut later = content(&change);
    later.proposal.title = Some("Later title".into());
    let later = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-2",
                request_digest: "digest-2",
                content: &later,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(later.plan_id, version.plan_id);
    assert!(
        repository
            .eligible_revision_plan_version(
                &change,
                &version.plan_id,
                &version.version_id,
                &version.fingerprint
            )
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .eligible_revision_plan_version(
                &change,
                &later.plan_id,
                &later.version_id,
                &later.fingerprint
            )
            .unwrap()
            .is_some()
    );
    repository
        .record_revision_plan_decision(
            "decision-1",
            &later.plan_id,
            &later.version_id,
            "decline",
            None,
            |_| {},
        )
        .unwrap();
    assert!(
        repository
            .eligible_revision_plan_version(
                &change,
                &later.plan_id,
                &later.version_id,
                &later.fingerprint
            )
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .has_undecided_revision_plan(&change)
            .unwrap()
            .is_none()
    );
    assert!(
        repository
            .record_revision_plan_decision(
                "decision-2",
                &later.plan_id,
                &later.version_id,
                "accept",
                None,
                |_| {},
            )
            .is_err()
    );
}

#[test]
fn revision_submission_replays_its_result_and_rejects_changed_content() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:revision-replay".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let repository = DefinitionPlanRepository::open(&path, &project).unwrap();
    let change = ChangeId::from("change:one".to_owned());
    let body = content(&change);
    let first = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-1",
                request_digest: "digest-1",
                content: &body,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    let replay = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-1",
                request_digest: "digest-1",
                content: &body,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(replay.version_id, first.version_id);
    assert_eq!(first.sequence, 1);
    let mut changed = content(&change);
    changed.proposal.title = Some("Changed".into());
    assert!(
        repository
            .publish_revision_submission(
                RevisionPlanSubmission {
                    request_id: "request-1",
                    request_digest: "digest-2",
                    content: &changed,
                    material_commit: "commit-1",
                    source_ref: "HEAD",
                    source_session: None,
                    source_turn: None,
                },
                || Ok(()),
                |_, _| {},
            )
            .is_err()
    );
}

#[test]
fn create_intent_plans_do_not_appear_as_revision_plans() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project:revision-separation".to_owned());
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let repository = DefinitionPlanRepository::open(&path, &project).unwrap();
    let change = ChangeId::from("change:one".to_owned());
    let body = content(&change);
    let version = repository
        .publish_revision_submission(
            RevisionPlanSubmission {
                request_id: "request-1",
                request_digest: "digest-1",
                content: &body,
                material_commit: "commit-1",
                source_ref: "HEAD",
                source_session: None,
                source_turn: None,
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();

    assert!(
        repository
            .project_plan_versions(&version.plan_id)
            .unwrap()
            .1
            .is_empty()
    );
    assert!(
        repository
            .require_create_intent_project_plan(&version.plan_id)
            .is_err()
    );
    assert!(
        repository
            .revision_plan_version(&version.plan_id, &version.version_id)
            .unwrap()
            .is_some()
    );
    assert!(
        repository
            .abandon_project_plan(&version.plan_id, |_| {})
            .is_err()
    );
}
