#![cfg(test)]
use super::*;

#[test]
fn action_and_ready_diagnostic_ids_survive_work_sql_close_reopen_without_rewrite() {
    use std::collections::BTreeSet;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let p = project();
    let mut owner =
        crate::authority_storage::AuthorityRepository::create_project(&path, &p).unwrap();
    let created = owner
        .create_change(
            &p,
            CommandId::from("create-diagnostic-work".to_string()),
            CreateChangeInput {
                title: "Diagnostic persistence".into(),
                description: "Persist existing diagnostic metadata unchanged".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let c = created.id;
    let old_change = owner
        .create_change(
            &p,
            CommandId::from("create-historical-diagnostic-work".to_string()),
            CreateChangeInput {
                title: "Historical diagnostic persistence".into(),
                description: "Preserve the historical diagnostic envelope".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let scope = FixtureSelection::Project;

    let error = crate::error::ErrorScope::named("agentToolFailed").message("Ready check failed");
    let error_id = error
        .error_id()
        .expect("source errors have identity")
        .to_owned();
    let new_envelope = serde_json::json!({
        "code": error.code,
        "data": error.diagnostic_data(),
        "message": error.technical_detail,
    });
    let old_envelope = serde_json::json!({
        "code": error.code,
        "data": {"sources": [], "technicalDetail": "historical failure"},
        "message": "historical failure",
    });
    let user_version: i64 = owner
        .db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(user_version, crate::project_storage::PROJECT_LAYOUT_VERSION);
    owner
        .seed_domains_for_test(&p, &scope, |after| {
            let mut current_action = action(&p, Some(&c), "action:new", ActionKey::ImplementChange);
            current_action.result_summary = Some(new_envelope.clone());
            let current_id = current_action.id.clone();
            after
                .actions
                .put(current_action)
                .map_err(crate::error::ErrorInput::from)?;
            after
                .actions
                .submit_ready_request(
                    &current_id,
                    "request:new",
                    &"worker:request".to_string().into(),
                    &"turn:request".to_string().into(),
                    "fix: test ready message",
                    12,
                )
                .map_err(crate::error::ErrorInput::message)?;
            after
                .actions
                .finish_submission(
                    &current_id,
                    "request:new",
                    Err(crate::error::ErrorInput::from(error.clone())),
                    14,
                )
                .map_err(crate::error::ErrorInput::message)?;

            let mut old_action = action(
                &p,
                Some(&old_change.id),
                "action:old",
                ActionKey::ImplementChange,
            );
            old_action.result_summary = Some(old_envelope.clone());
            let old_id = old_action.id.clone();
            after
                .actions
                .put(old_action)
                .map_err(crate::error::ErrorInput::from)?;
            after
                .actions
                .submit_ready_request(
                    &old_id,
                    "request:old",
                    &"worker:old".to_string().into(),
                    &"turn:old".to_string().into(),
                    "fix: test ready message",
                    15,
                )
                .map_err(crate::error::ErrorInput::message)?;
            after
                .actions
                .finish_submission(&old_id, "request:old", Ok(old_envelope.clone()), 16)
                .map_err(crate::error::ErrorInput::message)?;
            Ok(())
        })
        .unwrap();
    let raw_records = |db: &Connection, table: &str| -> Vec<(String, String)> {
        let mut statement = db
            .prepare(&format!(
                "SELECT id,record_json FROM {table} ORDER BY id"
            ))
            .unwrap();
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    let action_json_before = raw_records(&owner.db, "work_actions");
    let ready_json_before = raw_records(&owner.db, "work_ready_requests");
    drop(owner);

    let reopened = crate::authority_storage::AuthorityRepository::open_project(&path, &p).unwrap();
    let loaded = reopened.read_fixture_domains(&p, &scope).unwrap();
    let restored_action = loaded
        .actions
        .execution(&"action:new".to_string().into())
        .unwrap()
        .clone();
    assert_eq!(restored_action.status, ActionStatus::Active);
    assert_eq!(restored_action.kind, ActionKey::ImplementChange);
    let restored_diagnostic = restored_action.result_summary.unwrap();
    assert_eq!(restored_diagnostic, new_envelope);
    assert_eq!(restored_diagnostic["data"]["errorId"], error_id);
    assert_eq!(
        restored_diagnostic["data"]["technicalDetail"],
        "Ready check failed"
    );
    let current_root = restored_diagnostic.as_object().unwrap();
    assert_eq!(
        current_root
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        ["code", "data", "message"].into_iter().collect()
    );

    let ready = loaded
        .actions
        .submission(&"action:new".to_string().into(), "request:new")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&ready.status).unwrap(),
        serde_json::json!("failed")
    );
    let ready_result = ready.result.unwrap();
    assert_eq!(ready_result["data"]["errorId"], error_id);
    assert_eq!(
        ready_result["data"]["technicalDetail"],
        "Ready check failed"
    );
    let ready_root = ready_result.as_object().unwrap();
    assert_eq!(
        ready_root
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        ["code", "data", "message"].into_iter().collect()
    );

    let old_action = loaded
        .actions
        .execution(&"action:old".to_string().into())
        .unwrap()
        .clone();
    assert_eq!(old_action.status, ActionStatus::Active);
    let old_action_diagnostic = old_action.result_summary.unwrap();
    assert_eq!(old_action_diagnostic, old_envelope);
    assert!(old_action_diagnostic["data"].get("errorId").is_none());
    let old_ready = loaded
        .actions
        .submission(&"action:old".to_string().into(), "request:old")
        .unwrap();
    assert_eq!(old_ready.result.as_ref(), Some(&old_envelope));
    assert!(old_ready.result.unwrap()["data"].get("errorId").is_none());

    let action_json_after = raw_records(&reopened.db, "work_actions");
    let ready_json_after = raw_records(&reopened.db, "work_ready_requests");
    assert_eq!(
        action_json_after, action_json_before,
        "load must not rewrite Action rows"
    );
    assert_eq!(
        ready_json_after, ready_json_before,
        "load must not rewrite Ready rows"
    );
    let reopened_version: i64 = reopened
        .db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(reopened_version, user_version);
}

#[test]
fn pending_only_commit_and_ready_request_survive_real_database_reload() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("authority.sqlite3");
    let mut db = Connection::open(&path).unwrap();
    initialize_schema(&db).unwrap();
    crate::project_storage::bind_new_database_owner(&mut db, &project()).unwrap();
    authority_fixture(&db);
    let p = project();
    let c = change();
    let scope = FixtureSelection::Change(c.clone());
    {
        let tx = db.transaction().unwrap();
        let before = read_fixture_domains(&tx, &p, &scope).unwrap();
        let mut after = before.clone();
        let pending = action(&p, Some(&c), "pending", ActionKey::DefineChange);
        after
            .actions
            .prepare_commit(ActionCommit {
                execution: pending,
                postcondition: ActionPostcondition::DefinitionTurn {
                    turn_id: TurnId::from("turn".to_string()),
                },
            })
            .unwrap();
        let goal = action(&p, Some(&c), "goal", ActionKey::ImplementChange);
        let id = goal.id.clone();
        after.actions.put(goal).unwrap();
        after
            .actions
            .submit_ready_request(
                &id,
                "request",
                &"worker:request".to_string().into(),
                &"turn:request".to_string().into(),
                "fix: test ready message",
                12,
            )
            .unwrap();
        after
            .actions
            .finish_submission(&id, "request", Err("incomplete proof".into()), 14)
            .unwrap();
        write_fixture_domains(&tx, &p, &scope, &before, &after).unwrap();
        tx.commit().unwrap();
    }
    drop(db);
    let mut reopened = Connection::open(&path).unwrap();
    let tx = reopened.transaction().unwrap();
    let loaded = read_fixture_domains(&tx, &p, &scope).unwrap();
    assert!(
        loaded
            .actions
            .execution(&"pending".to_string().into())
            .is_none()
    );
    assert_eq!(loaded.actions.pending_commits().len(), 1);
    let receipt = loaded
        .actions
        .submission(&"goal".to_string().into(), "request")
        .unwrap();
    assert_eq!(receipt.error.as_deref(), Some("incomplete proof"));
    assert_eq!(receipt.updated_at_ms, 14);
    assert!(matches!(
        loaded.actions.pending_commits()[0].postcondition,
        ActionPostcondition::DefinitionTurn { .. }
    ));
}
