#![cfg(test)]
use super::{tests::*, *};
use crate::authority_storage::AuthorityRepository;

#[test]
fn project_open_retires_legacy_links_without_rewriting_original_operations() {
    for retired_kind in ["advance", "continue"] {
        let (dir, mut repo, project) = repository();
        for name in ["legacy", "current"] {
            let change = draft(&mut repo, &project, name);
            repo.set_change_prepared(&project, &change.id, 0, true, name)
                .unwrap();
        }
        enable(&mut repo, &project);
        for id in ["legacy", "current"] {
            repo.orchestration()
                .admit_next_prepared(&project, id, |_| Ok(serde_json::json!({})))
                .unwrap()
                .unwrap();
            repo.orchestration()
                .settle_orchestration_operation(
                    &project,
                    id,
                    OperationState::Unknown,
                    Some(serde_json::json!({ "outcome": "unknown" })),
                )
                .unwrap();
        }
        repo.db
            .execute(
                "UPDATE orchestration_operations
                 SET record_json=json_set(record_json, '$.kind', ?1) WHERE id='legacy'",
                [retired_kind],
            )
            .unwrap();
        let read_operation = |repo: &AuthorityRepository, id: &str| {
            repo.orchestration_read()
                .orchestration_operation(id)
                .unwrap()
                .unwrap()
        };
        let original = read_operation(&repo, "legacy");
        let current = read_operation(&repo, "current");
        drop(repo);

        let mut repo =
            AuthorityRepository::open_project(&dir.path().join("project.sqlite"), &project)
                .unwrap();
        repo.orchestration()
            .prepare_after_restart(&project)
            .unwrap();
        let read_snapshot = |repo: &AuthorityRepository| {
            repo.orchestration_read()
                .orchestration_snapshot(&project)
                .unwrap()
        };
        let snapshot = read_snapshot(&repo);
        assert!(snapshot.configuration.paused);
        assert_eq!(snapshot.configuration.pause_reason, "restart");
        let legacy = snapshot
            .subscriptions
            .iter()
            .find(|task| task.id == "legacy")
            .unwrap();
        assert!(legacy.active_operation_id.is_none());
        assert_eq!(legacy.last_operation_id.as_deref(), Some("legacy"));
        let task = snapshot
            .subscriptions
            .iter()
            .find(|task| task.id == "current")
            .unwrap();
        assert_eq!(task.active_operation_id.as_deref(), Some("current"));
        assert_eq!(read_operation(&repo, "legacy"), original);
        assert_eq!(read_operation(&repo, "current"), current);

        repo.orchestration()
            .prepare_after_restart(&project)
            .unwrap();
        assert_eq!(
            read_snapshot(&repo).configuration.revision,
            snapshot.configuration.revision
        );
    }
}
