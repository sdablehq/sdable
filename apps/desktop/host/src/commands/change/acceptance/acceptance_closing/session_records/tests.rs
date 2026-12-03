#![cfg(test)]
use super::*;
use crate::control_plane::managed_execution::accept_tests::AcceptFixture;
use sdable_core::action::ActionExecution;

#[test]
fn original_command_history_survives_new_action_and_batch_reconciliation() {
    let context = AcceptFixture::new();
    let fixture = &context.domain;
    let old: ActionExecution = serde_json::from_value(serde_json::json!({
        "id":"historical-accept", "projectId":fixture.project, "changeId":fixture.change,
        "domain":"acceptance", "actor":{"kind":"human"}, "kind":"acceptChange",
        "title":"Original Accept", "presentation":"dialog", "status":"failed",
        "errorCode":sdable_core::error::ErrorScope::named("acceptFailed").message("historical failure").code,
        "startedAtMs":1, "updatedAtMs":9, "deadlineAtMs":100,
        "resultSourceTurnId":null,"sourceCommandId":"original-command",
        "resultSummary":{"acceptCommandId":"original-command"}, "recoverable":true,
        "steps":[
            {"key":"archiveOpenSpec","status":"completed"},
            {"key":"commitWorktree","status":"completed"},
            {"key":"fastForwardDestination","status":"completed"},
            {"key":"stopChangeSessions","status":"failed","startedAtMs":1,"finishedAtMs":9},
            {"key":"cleanupWorktree","status":"pending"},
            {"key":"acceptSessionRecord:completed","parentKey":"stopChangeSessions","status":"completed","startedAtMs":2,"finishedAtMs":3},
            {"key":"acceptSessionRecord:failed","parentKey":"stopChangeSessions","status":"failed","startedAtMs":4,"finishedAtMs":5,"diagnostic":{"code":40001,"message":"original failure","data":{"errorId":"original-error"}}},
            {"key":"acceptSessionRecord:pending","parentKey":"stopChangeSessions","status":"pending"}
        ], "outputs":[],"revision":0
    })).unwrap();
    old.validate().unwrap();
    let old = fixture.controller.fixture_put_action(old).unwrap();
    let mut recovery = old.clone();
    recovery.id = "old-recovery-action".to_string().into();
    recovery.source_command_id = Some("old-explicit-recovery".into());
    for step in &mut recovery.steps {
        if step.key.starts_with("acceptSessionRecord:") {
            step.key = step
                .key
                .replace("acceptSessionRecord:", "acceptSessionRecord:recovery-");
        }
    }
    recovery.revision = 0;
    fixture
        .controller
        .fixture_put_action(recovery.clone())
        .unwrap();
    let mut current = old.clone();
    current.id = "new-recovery-action".to_string().into();
    current.source_command_id = Some("explicit-recovery".into());
    current.steps = sdable_core::action::ActionDefinition::registered(
        sdable_core::action::ActionKey::AcceptChange,
    )
    .initial_steps();
    current.revision = 0;
    fixture.controller.fixture_put_action(current).unwrap();
    let mut unrelated = old.clone();
    unrelated.id = "unrelated-accept-action".to_string().into();
    unrelated.source_command_id = Some("other-command".into());
    unrelated.result_summary = Some(serde_json::json!({"acceptCommandId":"other-command"}));
    unrelated.revision = 0;
    fixture.controller.fixture_put_action(unrelated).unwrap();
    let path = fixture._root.path().join("closing-sessions.sqlite3");
    let mut sessions = sdable_core::session::SessionStore::default();
    let ids: Vec<_> = (0..6)
        .map(|n| {
            sessions
                .open_change_session(
                    &fixture.project,
                    fixture.change.clone(),
                    vec![],
                    sdable_core::authority::Stage::Ready,
                    None,
                    "codex".into(),
                    format!("open:{n}"),
                )
                .unwrap()
                .id
        })
        .collect();
    sdable_core::session::SessionStore::create_project_database(&path, &fixture.project, &sessions)
        .unwrap();
    let controller = Arc::new(agent_runtime::SessionController::new());
    controller.register(&fixture.project, path.clone()).unwrap();
    {
        let mut guard = controller
            .lock_change(&fixture.project, &fixture.change)
            .unwrap();
        let mut next = guard.clone();
        for n in [1, 4] {
            let current = next.session(&ids[n]).unwrap();
            next.record_connection(
                &ids[n],
                format!("connected:{n}"),
                current.revision,
                sdable_core::session::SessionStatus::Connected,
                None,
            )
            .unwrap();
        }
        guard.persist(next).unwrap();
    }
    for (action, offset) in [(old.clone(), 0), (recovery.clone(), 3)] {
        let mut action = action;
        for (step, id) in action
            .steps
            .iter_mut()
            .filter(|step| step.key.starts_with("acceptSessionRecord:"))
            .zip(&ids[offset..offset + 3])
        {
            step.key = format!("acceptSessionRecord:{}", id.as_str());
        }
        fixture.controller.fixture_put_action(action).unwrap();
    }
    let mut progress = sdable_core::acceptance::AcceptProgress::new(
        fixture.project.clone(),
        fixture.change.clone(),
        fixture.read().revision,
        "original-command".into(),
    );
    progress.presented_basis = Some(fixture.presented.clone());
    progress
        .step_mut(sdable_core::acceptance::AcceptStep::StopChangeSessions)
        .unwrap()
        .state = sdable_core::acceptance::AcceptStepState::Active;
    fixture
        .controller
        .update_authority(&fixture.project, &fixture.change, &[], &[], |authority| {
            authority.set_accept_progress(progress.clone())?;
            Ok(())
        })
        .unwrap();
    let history = || {
        fixture
            .controller
            .authority
            .read_owned(&fixture.project, |authority| {
                authority.actions_for_accept(&fixture.project, &fixture.change, "original-command")
            })
            .unwrap()
            .into_iter()
            .filter(|action| action.id == old.id || action.id == recovery.id)
            .collect::<Vec<_>>()
    };
    let before = history();
    let mut invalidations = 0;
    for (request, updated) in [
        ("new-explicit-request", true),
        ("next-explicit-request", false),
    ] {
        let mut observed = None;
        context
            .execute_with_owner(request, "original-command", |owner| {
                save(
                    owner,
                    &fixture.controller,
                    &controller,
                    &fixture.project,
                    &fixture.change,
                    &ids,
                    Some(&sdable_core::acceptance::AcceptClosing {
                        remaining: vec![],
                        observed_at_ms: 10,
                    }),
                    None,
                    || invalidations += 1,
                )
                .map_err(|error| ErrorScope::named("acceptFailed").capture(error))?;
                observed = Some(tauri::async_runtime::block_on(owner.startup_snapshot_off_worker()).unwrap());
                Ok(progress.clone())
            })
            .unwrap();
        let action = observed.unwrap();
        assert_eq!(action.source_command_id.as_deref(), Some(request));
        assert_eq!(action.accept_command_id(), Some("original-command"));
        let summary = action
            .steps
            .iter()
            .find(|step| step.key == "acceptSessionRecords")
            .unwrap();
        assert_eq!(summary.status, ActionStepStatus::Completed);
        let detail = summary.detail.as_deref().unwrap();
        assert!(
            detail.contains(if updated {
                "实际更新 2；无需更新 4"
            } else {
                "实际更新 0；无需更新 6"
            }),
            "{detail}"
        );
        for (action_id, offset) in [(&old.id, 0), (&recovery.id, 3)] {
            for n in 1..3 {
                let outcome = if n == 1 && updated {
                    "本次批量已保存"
                } else {
                    "本次回读无需更新"
                };
                let status = if n == 1 { "Failed" } else { "Pending" };
                assert!(
                    detail.contains(&format!(
                        "{}/acceptSessionRecord:{}（原状态 {status}）：{outcome}",
                        action_id.as_str(),
                        ids[offset + n].as_str()
                    )),
                    "{detail}"
                );
            }
            assert!(!detail.contains(&format!(
                "{}/acceptSessionRecord:{}",
                action_id.as_str(),
                ids[offset].as_str()
            )));
        }
        assert!(!detail.contains("unrelated-accept-action"));
        assert_eq!(
            before,
            history(),
            "old identity/status/time/diagnostic must remain exact"
        );
    }
    assert_eq!(invalidations, 1);
    let saved = sdable_core::session::SessionStore::read_project_scope(
        &path,
        &fixture.project,
        &sdable_core::session::SessionReadScope::Project,
    )
    .unwrap();
    for id in ids {
        assert_eq!(
            saved.session(&id).unwrap().status,
            sdable_core::session::SessionStatus::Disconnected
        );
    }
}

#[test]
fn failure_reports_known_scope_and_unknown_writes_with_database_time_boundary() {
    let detail = failure_detail(25, 3, Duration::from_millis(17));
    assert!(detail.contains("检查范围 25"));
    assert!(detail.contains("保存前未确认关闭 3"));
    assert!(detail.contains("实际更新未知；无需更新未知"));
    assert!(detail.contains("批次数据库工作用时 17 ms（不含进度接纳与结果发布）"));
}
