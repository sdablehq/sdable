#![cfg(test)]
use super::*;
use sdable_core::{
    authority::{ChangeListQuery, CommandId, CreateChangeInput, Stage},
    authority_storage::AuthorityRepository,
    session::{
        AgentTurnStatus, ChangeSessionRead, SessionAnchorKind, SessionReadScope,
        SessionSummarySource,
    },
};

fn no_history(store: &SessionStore, count: usize) {
    let value = serde_json::to_value(store).unwrap();
    assert_eq!(value["sessions"].as_object().unwrap().len(), count);
    for field in [
        "turns",
        "anchors",
        "definition_proposals",
        "definition_save_commands",
        "message_queues",
        "command_outcomes",
    ] {
        assert!(
            value[field].as_object().unwrap().is_empty(),
            "unexpected loaded relation {field}"
        );
    }
}

#[test]
fn project_surface_projection_and_related_load_only_page_session_summaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let project = ProjectId::from("bounded-host".to_owned());
    let mut authority = AuthorityRepository::create_project(&path, &project).unwrap();
    let mut canonical = SessionStore::default();
    let mut ids = Vec::new();
    for i in 0..125 {
        let change = authority
            .create_change(
                &project,
                CommandId::from(format!("change:{i}")),
                CreateChangeInput {
                    title: format!("change:{i}"),
                    ..Default::default()
                },
            )
            .unwrap();
        let session = canonical
            .open_change_session(
                &project,
                change.id.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                format!("session:{i}"),
            )
            .unwrap();
        for n in 0..5 {
            let turn = crate::commands::definition_recovery::test_support::human_turn(
                &mut canonical,
                &session.id,
                &format!("turn:{i}:{n}"),
                SessionAnchorKind::UserMessage,
            );
            canonical
                .finish_turn(&turn.id, AgentTurnStatus::Completed, None, None, 20)
                .unwrap();
        }
        ids.push((change.id, session.id));
    }
    canonical
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let controller = crate::agent_runtime::SessionController::new();
    controller.register(&project, path.clone()).unwrap();
    let owner = controller.lock_change_summaries(&project, &[]).unwrap();
    no_history(&owner, 0);
    let rail = ChangeListQuery {
        active_only: true,
        limit: 50,
        ..Default::default()
    };
    let first = authority
        .query_change_cards(&project, &rail, "host-bounds", true)
        .unwrap();
    let first_ids: Vec<_> = first.items.iter().map(|p| p.change.id.clone()).collect();
    authority
        .with_read_snapshot(|repository| {
            let source = repository.session_summary_source(&project);
            assert!(source.has_established_change_session(&project, &first_ids[0])?);
            let empty = source.read_change_activity(&project, &[], ChangeSessionRead::Card)?;
            assert!(empty.active_turns.is_empty());
            let page = repository
                .query_change_cards(&project, &rail, "host-bounds", true)?;
            assert_eq!(
                page.items
                    .iter()
                    .map(|p| p.change.id.clone())
                    .collect::<Vec<_>>(),
                first_ids
            );
            Ok(())
        })
        .unwrap();
    let second_query = ChangeListQuery {
        cursor: first.next_cursor,
        ..rail.clone()
    };
    let second = authority
        .query_change_cards(&project, &second_query, "host-bounds", true)
        .unwrap();
    let second_ids: Vec<_> = second.items.iter().map(|p| p.change.id.clone()).collect();
    assert!(first_ids.iter().all(|id| !second_ids.contains(id)));
    for selected in [&first_ids, &second_ids] {
        let snapshot = owner.read_navigation(selected).unwrap();
        no_history(&snapshot, 50);
        let expected: std::collections::BTreeSet<_> = ids
            .iter()
            .filter(|(c, _)| selected.contains(c))
            .map(|(_, s)| s.clone())
            .collect();
        assert_eq!(
            snapshot
                .sessions_for_project(&project)
                .into_iter()
                .map(|s| s.id)
                .collect::<std::collections::BTreeSet<_>>(),
            expected
        );
        let related = read_sessions(&project, &snapshot, &authority, selected).unwrap();
        assert_eq!(related.len(), 50);
        for row in serde_json::to_value(related).unwrap().as_array().unwrap() {
            assert_eq!(row["eventCount"], 5);
        }
    }
    let db = rusqlite::Connection::open(&path).unwrap();
    let outside = ids
        .iter()
        .find(|(c, _)| !first_ids.contains(c) && !second_ids.contains(c))
        .unwrap();
    db.execute(
        "UPDATE sessions SET status='unselected-broken-session' WHERE id=?",
        [outside.1.as_str()],
    )
    .unwrap();
    db.execute("UPDATE turns SET intent_snapshot='unreadable-history'", [])
        .unwrap();
    let page = authority
        .query_change_cards(&project, &rail, "host-bounds", true)
        .unwrap();
    assert_eq!(page.items.len(), 50);
    let navigation = owner.read_navigation(&first_ids).unwrap();
    let related = read_related(
        ProjectRelatedDomain::Session,
        first_ids.iter().map(|id| id.as_str().to_owned()).collect(),
        |selected| read_sessions(&project, &navigation, &authority, selected).map(|rows| (rows, 1)),
        || panic!("Session must not read Preview"),
    )
    .unwrap();
    assert_eq!(related.sessions.unwrap().len(), 50);
    assert!(SessionStore::read_project_scope(&path, &project, &SessionReadScope::Project).is_err());
}
