#![cfg(test)]
use super::*;

#[test]
fn context_changes_are_directional_revisioned_and_cleaned_on_delete() {
    let mut authority = AuthorityStore::default();
    let first = authority
        .create_change(
            &project(),
            CommandId::from("context-first".to_string()),
            "First".into(),
        )
        .unwrap();
    let second = authority
        .create_change_with_description(
            &project(),
            CommandId::from("context-second".to_string()),
            "Second".into(),
            "Second material".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let linked = authority
        .set_context_changes(
            &project(),
            &first.id,
            CommandId::from("context-link".to_string()),
            first.revision,
            vec![second.id.clone()],
        )
        .unwrap();
    assert_eq!(linked.context_change_ids, vec![second.id.clone()]);
    assert_eq!(linked.revision, first.revision + 1);
    let replay = authority
        .set_context_changes(
            &project(),
            &first.id,
            CommandId::from("context-link".to_string()),
            first.revision,
            vec![second.id.clone()],
        )
        .unwrap();
    assert_eq!(replay, linked);
    let same_values = authority
        .set_context_changes(
            &project(),
            &first.id,
            CommandId::from("context-link-again".to_string()),
            linked.revision,
            vec![second.id.clone()],
        )
        .unwrap();
    assert_eq!(same_values.revision, linked.revision);
    let second_running = authority
        .begin_running_with_basis(
            &project(),
            &second.id,
            CommandId::from("context-run".to_string()),
            second.revision,
            AttemptId::from("attempt:context".to_string()),
            second.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "basis".into(),
            vec![],
        )
        .unwrap();
    authority
        .stop_change(
            &project(),
            &second.id,
            CommandId::from("context-stop".to_string()),
            second_running.revision,
        )
        .unwrap();
    assert_eq!(
        authority
            .changes_for_project(&project())
            .into_iter()
            .find(|change| change.id == first.id)
            .unwrap()
            .revision,
        linked.revision,
        "a paused referenced Change does not advance its referencing material"
    );
    assert!(
        authority
            .set_context_changes(
                &project(),
                &linked.id,
                CommandId::from("context-self".to_string()),
                linked.revision,
                vec![linked.id.clone()]
            )
            .is_err()
    );
    let _cleared = authority.delete_change(&project(), &second.id).unwrap();
    assert_eq!(
        authority
            .changes_for_project(&project())
            .into_iter()
            .find(|change| change.id == first.id)
            .unwrap()
            .context_change_ids,
        linked.context_change_ids
    );
    authority.remove_change(&project(), &second.id).unwrap();
    let cleaned = authority
        .changes_for_project(&project())
        .into_iter()
        .find(|change| change.id == first.id)
        .unwrap();
    assert!(cleaned.context_change_ids.is_empty());
    assert_eq!(cleaned.revision, linked.revision + 1);
}
