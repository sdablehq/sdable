#![cfg(test)]

use super::*;

#[test]
fn first_message_commits_session_placement_and_queue_together() {
    dispatch(true);
}

#[test]
fn fresh_edits_do_not_require_space_or_create_one() {
    dispatch(false);
}

fn dispatch(linked: bool) {
    let (_temp, project, first, db) = setup();
    let source = if linked {
        change(
            &db,
            &project,
            &first,
            "create",
            create("Space", None),
            false,
        )
        .unwrap()
    } else {
        first
    };
    let path = std::path::Path::new(db.path().unwrap());
    let command = "turn:annotation:open";
    let turn = TurnId::from("turn:annotation".to_owned());
    let scope = SessionReadScope::FirstMessageAdmission {
        command: command.into(),
        source: Some(source.clone()),
    };
    let read = || SessionStore::read_project_scope(path, &project, &scope).unwrap();
    let before = read();
    assert_eq!(before.sessions_for_project(&project).len(), 1);
    let placement = |space: &str| SessionPlacement::Exploration {
        source: source.clone(),
        space: space.into(),
        title: "Edit layout".into(),
    };
    let prepare = |placement: &SessionPlacement| {
        let mut next = before.clone();
        let id = next
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "codex".into(),
                command.into(),
            )
            .unwrap()
            .id;
        next.bind_intent(&id, AgentTrigger::ChangesNewSession)
            .unwrap();
        next.record_model_selection(
            &id,
            format!("{command}:model-selection"),
            0,
            "selected".into(),
            Some("high".into()),
            None,
        )
        .unwrap();
        next.place_new_session(command, &id, placement).unwrap();
        next.enqueue_message(
            &id,
            turn.clone(),
            QueuedMessageInput {
                intent_snapshot: Some(IntentPromptSnapshot {
                    intent: AgentIntent::Discuss,
                    configuration_revision: 1,
                    prompt: "Discuss".into(),
                    subagent_model_preference: None,
                }),
                model: "selected".into(),
                reasoning_effort: Some("high".into()),
                service_tier: None,
                content: "Resize".into(),
                images: vec![],
                image_offsets: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
        (next, id)
    };

    // The Space check runs during persistence, after the queue row has been written.
    let invalid = placement("another-space");
    let (failed, target) = prepare(&invalid);
    assert!(
        failed
            .persist_project_delta(path, &project, &before)
            .is_err()
    );
    assert!(read().session_for_open_command(command).is_none());
    let identity = || {
        SessionStore::read_project_scope(
            path,
            &project,
            &SessionReadScope::Identity(target.clone()),
        )
        .unwrap()
    };
    assert!(identity().session(&target).is_none());

    let valid = placement(if linked { source.as_str() } else { "" });
    let (next, id) = prepare(&valid);
    assert_eq!(id, target);
    next.persist_project_delta(path, &project, &before).unwrap();
    let reopened = read();
    let session = reopened.session_for_open_command(command).unwrap();
    assert_eq!(session.id, id);
    assert_eq!(session.title.as_deref(), Some("Edit layout"));
    assert_eq!(reopened.navigation_facts(&session).event_count, 1);
    assert!(reopened.queued_message(&id, &turn).is_some());
    assert!(identity().queued_message(&id, &turn).is_none());
    assert!(
        reopened
            .verify_session_placement(command, &id, Some(&valid))
            .is_ok()
    );
    assert!(
        reopened
            .verify_session_placement(command, &id, Some(&invalid))
            .is_err()
    );
    assert!(
        reopened
            .verify_session_placement(command, &id, None)
            .is_err()
    );
    let origin: String = db
        .query_row(
            "SELECT origin FROM exploration_dispatches WHERE session=?1",
            [id.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(origin, source.as_str());
    let index = read::query(&db, ExplorationQuery::Catalog).unwrap();
    let worker = index["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id.as_str())
        .unwrap();
    assert_eq!(worker["dispatchOrigin"], source.as_str());
    if !linked {
        assert!(worker["space"].is_null());
        assert_eq!(
            read::query(&db, ExplorationQuery::Index).unwrap()["spaces"],
            json!([])
        );
    }
    let page = SessionStore::project_session_list_in(&db, &project, None).unwrap();
    let row = page.sessions.iter().find(|r| r.session.id == id).unwrap();
    assert_eq!(row.session.dispatch_origin.as_ref(), Some(&source));
    assert!(
        page.sessions
            .iter()
            .all(|r| { r.session.id == id || r.session.dispatch_origin.is_none() })
    );
}
