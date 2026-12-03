#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    authority::{CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
};

#[test]
fn command_windows_preserve_cursors_and_transport_independent_errors() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("surface:host".to_string());
    let mut authority =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite3"), &project).unwrap();
    for index in 0..4 {
        authority
            .create_change(
                &project,
                CommandId::from(format!("create:{index}")),
                CreateChangeInput {
                    title: format!("Draft {index}"),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let query = ChangeListQuery {
        stage: Some(Stage::Draft),
        limit: 2,
        ..Default::default()
    };
    let first = authority
        .query_change_cards(&project, &query, "test", false)
        .unwrap();
    let cursor = first.next_cursor.clone();
    let next = ChangeListQuery {
        cursor: cursor.clone(),
        ..query.clone()
    };
    let invalid = ChangeListQuery {
        stage: Some(Stage::Ready),
        cursor,
        ..query
    };
    assert_eq!(
        authority
            .query_change_cards(&project, &next, "test", false)
            .unwrap()
            .items
            .len(),
        2
    );
    assert!(
        authority
            .query_change_cards(&project, &invalid, "test", false)
            .is_err()
    );
}

#[test]
fn overall_session_history_transport_pages_from_sql_without_change_hydration() {
    use sdable_core::session::{AgentTurnStatus, SessionAnchorKind, SessionSpace, SessionStore};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("session-page:host".to_owned());
    AuthorityRepository::create_project(&path, &project).unwrap();
    let mut store = SessionStore::default();
    for index in 0..121 {
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                format!("global:{index}"),
            )
            .unwrap();
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            &mut store,
            &session.id,
            &format!("human:{index}"),
            SessionAnchorKind::UserMessage,
        );
        store
            .finish_turn(&turn.id, AgentTurnStatus::Completed, None, None, 20)
            .unwrap();
    }
    store
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let repository = AuthorityRepository::open_project(&path, &project).unwrap();
    let mut cursor = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut sizes = Vec::new();
    loop {
        let page = repository
            .project_session_list(&project, cursor.as_ref())
            .unwrap();
        let json = serde_json::to_value(&page).unwrap();
        let rows = json["sessions"].as_array().unwrap();
        sizes.push(rows.len());
        for row in rows {
            assert!(seen.insert(row["session"]["id"].as_str().unwrap().to_owned()));
            let id = sdable_core::session::SessionId::from(
                row["session"]["id"].as_str().unwrap().to_owned(),
            );
            assert_eq!(
                row["session"]["title"].as_str(),
                store.session(&id).unwrap().title.as_deref()
            );
            assert_eq!(row["session"].as_object().unwrap().len(), 4);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(sizes, [vec![10; 12], vec![1]].concat());
    assert_eq!(seen.len(), 121);
}
