use super::*;
use std::os::unix::fs::PermissionsExt;

pub(super) fn run(app: &tauri::AppHandle, state: &RegistryState, fixture: &Fixture, node: &Path) {
    let project = &fixture.project.id;
    let root = fixture.project.source_path.parent().unwrap();
    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let (origin, mut turn, tools) = launch(app, state, project, "plan-origin", false);
    let create = tool(&tools, agents::SdableTool::CreateDefinitionPlan);
    let mut arguments = json!({"review":plan()});
    let first = accepted(call(&create, &origin, "plan-first", arguments.clone()));
    arguments["review"]["title"] = json!("Independent marker plan");
    let other = accepted(call(&create, &origin, "plan-other", arguments.clone()));
    let id = first["planId"].as_str().unwrap();
    let other_id = other["planId"].as_str().unwrap();
    assert_ne!(id, other_id);

    let command = "plan-lifecycle-confirm";
    let save = tauri::async_runtime::block_on(
        crate::commands::definition_confirmation::confirm_definition_review(
            app.clone(),
            project.as_str().into(),
            id.into(),
            first["versionId"].as_str().unwrap().into(),
            first["fingerprint"].as_str().unwrap().into(),
            command.into(),
            OutputLocale::EnUs,
        ),
    );
    let save = json!(save);
    assert_eq!(save["data"]["kind"], "accepted", "{save}");
    let confirmation = json!(repo.project_plan_confirmation(command).unwrap().unwrap());
    {
        state
            .sessions
            .with_session_owned(&origin.id, |current| {
                let mut next = current.clone();
                next.finish_turn(
                    turn.turn_id(),
                    AgentTurnStatus::Completed,
                    None,
                    None,
                    control_plane::now_ms()?,
                )
                .map_err(sdable_core::error::ErrorInput::source)?;
                current.persist(next)
            })
            .unwrap();
        turn.mark_terminal_persisted_for_test();
    }
    drop(turn);
    let current = state.sessions.read_session(&origin.id).unwrap();
    let archived = crate::commands::session_context::archive_agent_session(
        app.state(),
        origin.id.as_str().into(),
        "archive-plan-origin".into(),
        current.session(&origin.id).unwrap().revision,
    )
    .unwrap();
    assert_eq!(
        archived.status,
        sdable_core::session::SessionStatus::Archived
    );

    let (reader, _turn, tools) = launch(app, state, project, "plan-reader", false);
    let read = tool(&tools, agents::SdableTool::ReadContext);
    let read_version = |plan: &Value| {
        let result = call(
            &read,
            &reader,
            "read-after-archive",
            json!({"ref":plan["planId"]}),
        );
        assert!(!result.is_error, "{}", result.message);
        let stored = result.data.unwrap()["storedVersion"].clone();
        for field in ["planId", "versionId", "fingerprint"] {
            assert_eq!(stored[field], plan[field]);
        }
        stored
    };
    let saved = read_version(&first);
    let independent = read_version(&other);
    let abandon = tauri::async_runtime::block_on(
        crate::commands::definition_plan_abandon::abandon_definition_plan(
            app.state(),
            project.as_str().into(),
            id.into(),
        ),
    )
    .unwrap_err();
    let abandon = json!(abandon);
    assert_eq!(abandon["code"], 40141, "{abandon}");
    assert!(
        abandon
            .to_string()
            .contains("This plan cannot be abandoned"),
        "{abandon}"
    );
    assert_eq!(read_version(&first), saved);
    assert_eq!(read_version(&other), independent);

    let foreign = Fixture::new(state, &root.join("foreign-project"));
    let (foreign_session, _turn, tools) =
        launch(app, state, &foreign.project.id, "foreign-reader", false);
    let read_foreign = tool(&tools, agents::SdableTool::ReadContext);
    let denial = agents::with_tool_invocation(
        Some(probe_invocation(&foreign_session, "foreign-plan-id")),
        || (read_foreign.handler)(json!({"ref":id})),
    );
    let denial = match denial {
        Ok(outcome) => {
            assert!(outcome.is_error, "{outcome:?}");
            json!({"message":outcome.message,"data":outcome.data})
        }
        Err(error) => json!({"message":error.as_error().to_string()}),
    };
    assert!(
        denial.to_string().contains("unavailable in this Project"),
        "{denial}"
    );
    assert_eq!(read_version(&other), independent);
    print_record(
        "independent_plans_after_session_archive",
        json!({
            "originStatus":archived.status,"save":save,"abandonmentRejection":abandon,
            "savedPlan":saved,"independentPlan":independent,"otherProjectRead":denial,
        }),
    );

    let project_plan_count = || {
        rusqlite::Connection::open(&fixture.database)
            .unwrap()
            .query_row("SELECT count(*) FROM definition_plan_projects", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    let original_plan_count = project_plan_count();
    let mut interruptions = Vec::new();
    for (label, target, stop_turn) in [
        ("stop-before-create", None, true),
        ("stop-before-edit", Some(id), true),
        ("cancel-request-before-edit", Some(id), false),
    ] {
        let (caller, turn, tools) = launch(app, state, project, label, false);
        let operation = if target.is_some() {
            agents::SdableTool::EditDefinitionPlan
        } else {
            agents::SdableTool::CreateDefinitionPlan
        };
        let entry = tool(&tools, operation);
        let mut arguments = json!({"review":plan()});
        arguments["review"]["title"] = json!("Plan paused before registration");
        if let Some(target) = target {
            arguments["planId"] = json!(target);
        }
        let interruption = interrupt_during_validation(
            state,
            &caller,
            &entry,
            arguments.clone(),
            &root.join(label),
            node,
            |cancellation| {
                if stop_turn {
                    state.sessions.cancel_turn(caller.id.as_str()).unwrap();
                } else {
                    cancellation.cancel();
                }
                let snapshot = state.sessions.read_turn(turn.turn_id()).unwrap();
                let turn_status = snapshot.turn(turn.turn_id()).unwrap().status;
                assert_eq!(cancellation.is_cancelled(), !stop_turn);
                assert_eq!(
                    turn_status,
                    if stop_turn {
                        AgentTurnStatus::Cancelling
                    } else {
                        AgentTurnStatus::Running
                    }
                );
                json!({"turnStatus":turn_status,"mcpCancelled":cancellation.is_cancelled()})
            },
        );
        let rejection = &interruption["result"];
        if stop_turn {
            assert_eq!(
                rejection["data"]["reason"], "plan-turn-not-active",
                "{rejection}"
            );
            assert_eq!(rejection["data"]["turnStatus"], "cancelling");
        } else {
            assert!(
                rejection["message"]
                    .as_str()
                    .unwrap()
                    .contains("MCP request was cancelled"),
                "{rejection}"
            );
        }
        let replay = agents::with_tool_invocation(
            Some(probe_invocation(&caller, caller.id.as_str())),
            || {
                crate::commands::project_plan_submission::replay(
                    &state.sessions,
                    &caller,
                    operation.as_str(),
                    arguments,
                )
            },
        )
        .unwrap();
        assert!(
            replay.is_none(),
            "the interrupted request has no successful receipt"
        );
        assert_eq!(project_plan_count(), original_plan_count);
        assert_eq!(repo.project_plan_versions(id).unwrap().1.len(), 1);
        interruptions.push(json!({"case":label,"interruption":interruption,"receipt":null,"projectPlans":original_plan_count,"targetVersions":1}));
    }
    assert_eq!(repo.project_plan_versions(id).unwrap().1.len(), 1);
    assert_eq!(repo.project_plan_versions(other_id).unwrap().1.len(), 1);
    assert_eq!(
        json!(repo.project_plan_confirmation(command).unwrap().unwrap()),
        confirmation
    );
    let original_replay = accepted(call(
        &create,
        &origin,
        "plan-first",
        json!({"review":plan()}),
    ));
    assert_eq!(original_replay, first);
    assert_eq!(read_version(&first), saved);
    assert_eq!(read_version(&other), independent);
    print_record(
        "plan_admission_after_validation",
        json!({
            "cases":interruptions,
            "versionCount":1,"otherVersionCount":1,"originalReplay":original_replay,"confirmationUnchanged":true,
        }),
    );
}

fn interrupt_during_validation(
    state: &RegistryState,
    editor: &AgentSession,
    edit: &agents::DynamicTool,
    arguments: Value,
    gate: &Path,
    node: &Path,
    interrupt: impl FnOnce(&agents::ToolRequestCancellation) -> Value,
) -> Value {
    fs::create_dir(gate).unwrap();
    let wrapper = gate.join("node");
    fs::write(
        &wrapper,
        format!(
            r#"#!/bin/sh
if [ "$2" = validate ] && [ "$3" = definition-plan-review ]; then
    "{node}" "$@"
    status=$?
    : > "{gate}/validated"
    for tick in $(seq 1 150); do
        [ ! -f "{gate}/release" ] || exit "$status"
        sleep 0.1
    done
    exit 70
fi
exec "{node}" "$@"
"#,
            node = node.display(),
            gate = gate.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
    select_node(state, &wrapper);
    let cancellation = agents::ToolRequestCancellation::default();
    let (boundary, outcome) = std::thread::scope(|threads| {
        let request = cancellation.clone();
        let worker = threads.spawn(move || {
            agents::with_tool_request(request, || {
                call(edit, editor, editor.id.as_str(), arguments)
            })
        });
        let deadline = Instant::now() + Duration::from_secs(60);
        while !gate.join("validated").is_file()
            && !worker.is_finished()
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        if !gate.join("validated").is_file() && worker.is_finished() {
            panic!(
                "Plan submission ended before strict validation: {:?}",
                worker.join().unwrap()
            );
        }
        assert!(
            gate.join("validated").is_file(),
            "Plan submission never reached strict validation"
        );
        let boundary = interrupt(&cancellation);
        fs::write(gate.join("release"), "").unwrap();
        (boundary, worker.join().unwrap())
    });
    select_node(state, node);
    assert!(outcome.is_error, "{outcome:?}");
    json!({"strictValidationFinished":true,"boundary":boundary,
        "result":{"message":outcome.message,"data":outcome.data}})
}
