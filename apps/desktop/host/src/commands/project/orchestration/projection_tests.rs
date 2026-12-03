#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{ChangeId, CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
};

#[test]
fn managed_titles_read_outside_board_page_and_follow_actual_title_updates() {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("title-projection".to_owned());
    let mut repo =
        AuthorityRepository::create_project(&directory.path().join("project.sqlite"), &project)
            .unwrap();
    let change = repo
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Original title".into(),
                description: "Saved description".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let change =
        crate::commands::definition_recovery::test_support::qualify(&mut repo, &project, &change);
    repo.set_change_prepared(&project, &change.id, 0, true, "mark")
        .unwrap();
    repo.orchestration()
        .play_orchestration(
            &project,
            0,
            Delegation {
                id: "human-play".into(),
                policy: POLICY.into(),
                granted_at_ms: 1,
            },
        )
        .unwrap();
    repo.orchestration()
        .admit_next_prepared(&project, "start", |_| Ok(serde_json::json!({})))
        .unwrap()
        .unwrap();
    let snapshot = repo
        .orchestration_read()
        .orchestration_snapshot(&project)
        .unwrap()
        .projection();
    assert_eq!(snapshot.tasks.len(), 1);
    let titles = task_titles(&repo, &project, &snapshot).unwrap();
    assert_eq!(
        titles[change.id.as_str()].title.as_deref(),
        Some("Original title")
    );
    assert!(!titles[change.id.as_str()].can_retry_acceptance);
    repo.update_change(&project, &change.id, &[], &[], |store| {
        store
            .update_change_draft(
                &project,
                &change.id,
                CommandId::from("rename".to_owned()),
                change.revision,
                "Renamed title".into(),
                "Saved description".into(),
                vec![],
                vec![],
                vec![],
                None,
            )
            .map_err(ErrorInput::source)
    })
    .unwrap();
    let titles = task_titles(&repo, &project, &snapshot).unwrap();
    assert_eq!(
        titles[change.id.as_str()].title.as_deref(),
        Some("Renamed title")
    );
    assert!(titles[change.id.as_str()].error.is_none());

    let mut missing = snapshot;
    missing.tasks[0].change_id = ChangeId::from("deleted".to_owned());
    let titles = task_titles(&repo, &project, &missing).unwrap();
    assert!(titles["deleted"].title.is_none());
    assert!(titles["deleted"].error.is_some());
    assert!(!titles["deleted"].can_retry_acceptance);
}
