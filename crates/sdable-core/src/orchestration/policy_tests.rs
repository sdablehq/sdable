#![cfg(test)]
use super::{tests::*, *};
use crate::authority_storage::AuthorityRepository;

const STALE_POLICY: &str = "change-orchestration-v2";

fn save_authorization_policy(repo: &AuthorityRepository, project: &ProjectId, policy: &str) {
    repo.db
        .execute(
            "UPDATE orchestration_projects
             SET record_json=json_set(record_json,'$.authorization.policy',?2)
             WHERE project_id=?1",
            (project.as_str(), policy),
        )
        .unwrap();
}

fn configuration(repo: &AuthorityRepository, project: &ProjectId) -> ProjectOrchestration {
    repo.orchestration_read()
        .orchestration_snapshot(project)
        .unwrap()
        .configuration
}

#[test]
fn play_requires_the_formal_policy_identity() {
    let (_dir, mut repo, project) = repository();
    let revision = configuration(&repo, &project).revision;
    assert!(
        repo.orchestration()
            .play_orchestration(
                &project,
                revision,
                Delegation {
                    id: "stale-play".into(),
                    policy: STALE_POLICY.into(),
                    granted_at_ms: 1,
                },
            )
            .is_err()
    );
    let configuration = configuration(&repo, &project);
    assert!(configuration.authorization.is_none());
}

#[test]
fn reopen_with_a_stale_authorization_never_admits_automatic_work() {
    let (directory, mut repo, project) = repository();
    let managed = draft(&mut repo, &project, "managed");
    repo.set_change_prepared(&project, &managed.id, 0, true, "managed-mark")
        .unwrap();
    enable(&mut repo, &project);
    repo.orchestration()
        .admit_next_prepared(&project, "managed-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&project, "managed-start", OperationState::Succeeded, None)
        .unwrap();
    let next = draft(&mut repo, &project, "next");
    repo.set_change_prepared(&project, &next.id, 0, true, "next-mark")
        .unwrap();
    save_authorization_policy(&repo, &project, STALE_POLICY);

    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    repo.orchestration()
        .prepare_after_restart(&project)
        .unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(
        snapshot
            .configuration
            .authorization
            .as_ref()
            .map(|authorization| authorization.policy.as_str()),
        Some(STALE_POLICY)
    );
    assert!(!snapshot.can_observe_prepared_draft());
    assert!(
        repo.orchestration()
            .admit_next_prepared(&project, "reopen-automatic", |_| panic!(
                "a stale authorization must not observe or admit automatic work"
            ))
            .unwrap()
            .is_none()
    );

    let revision = configuration(&repo, &project).revision;
    repo.orchestration()
        .play_orchestration(
            &project,
            revision,
            Delegation {
                id: "formal-play".into(),
                policy: POLICY.into(),
                granted_at_ms: 2,
            },
        )
        .unwrap();
    let resumed = repo
        .orchestration()
        .admit_next_prepared(&project, "formal-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    assert_eq!(resumed.change(), &next.id);
    assert_eq!(
        configuration(&repo, &project)
            .authorization
            .as_ref()
            .map(|authorization| authorization.policy.as_str()),
        Some(POLICY)
    );
}

#[test]
fn stale_saved_authorization_blocks_acceptance_admission_without_pausing() {
    let (directory, mut repo, project) = repository();
    let managed = draft(&mut repo, &project, "managed");
    repo.set_change_prepared(&project, &managed.id, 0, true, "managed-mark")
        .unwrap();
    enable(&mut repo, &project);
    repo.orchestration()
        .admit_next_prepared(&project, "managed-start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&project, "managed-start", OperationState::Succeeded, None)
        .unwrap();
    save_authorization_policy(&repo, &project, STALE_POLICY);
    drop(repo);

    let mut repo =
        AuthorityRepository::open_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    let before = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert!(
        repo.orchestration()
            .admit_orchestration_operation(
                &project,
                "managed-start",
                "accept-after-switch",
                OperationKind::Accept,
                serde_json::json!({}),
            )
            .unwrap()
            .is_none()
    );
    let after = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap();
    assert_eq!(after.operations, before.operations);
    assert_eq!(
        after
            .configuration
            .authorization
            .as_ref()
            .map(|authorization| authorization.policy.as_str()),
        Some(STALE_POLICY)
    );

    let revision = after.configuration.revision;
    repo.orchestration()
        .play_orchestration(
            &project,
            revision,
            Delegation {
                id: "formal-play".into(),
                policy: POLICY.into(),
                granted_at_ms: 3,
            },
        )
        .unwrap();
    assert!(
        repo.orchestration()
            .admit_orchestration_operation(
                &project,
                "managed-start",
                "accept-after-play",
                OperationKind::Accept,
                serde_json::json!({}),
            )
            .unwrap()
            .is_some()
    );
}

#[test]
fn wait_for_human_survives_restart_and_blocks_both_automatic_acceptance_steps() {
    let (dir, mut repo, project) = repository();
    let managed = draft(&mut repo, &project, "managed");
    repo.set_change_prepared(&project, &managed.id, 0, true, "mark")
        .unwrap();
    enable(&mut repo, &project);
    let revision = configuration(&repo, &project).revision;
    repo.orchestration()
        .configure_delivery(&project, revision, 2, 2, Some(true))
        .unwrap();
    repo.orchestration()
        .admit_next_prepared(&project, "start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    repo.orchestration()
        .settle_orchestration_operation(&project, "start", OperationState::Succeeded, None)
        .unwrap();
    drop(repo);
    let mut repo =
        AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &project).unwrap();
    let cfg = configuration(&repo, &project);
    assert!(cfg.wait_for_human && cfg.valid_authorization().is_some());
    for kind in [OperationKind::PrepareAccept, OperationKind::Accept] {
        assert!(
            repo.orchestration()
                .admit_orchestration_operation(
                    &project,
                    "start",
                    "held",
                    kind,
                    serde_json::json!({})
                )
                .unwrap()
                .is_none()
        );
    }
    repo.orchestration()
        .configure_delivery(&project, cfg.revision, 2, 2, Some(false))
        .unwrap();
    assert!(
        repo.orchestration()
            .admit_orchestration_operation(
                &project,
                "start",
                "resume",
                OperationKind::PrepareAccept,
                serde_json::json!({})
            )
            .unwrap()
            .is_some()
    );
}
