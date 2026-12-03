use super::*;

pub(super) fn read(app: &tauri::AppHandle, input: &Value) -> Option<Value> {
    let args = &input["args"];
    let project = || args["projectId"].as_str().unwrap().to_owned();
    let change = || args["changeId"].as_str().unwrap().to_owned();
    let command = input["command"].as_str().unwrap();
    let output = match command {
        "get_change_projection" => serde_json::to_value(
            tauri::async_runtime::block_on(crate::commands::candidate_gate::get_change_projection(
                app.clone(),
                project(),
                change(),
            ))
            .unwrap(),
        )
        .unwrap(),
        "get_change_history" => serde_json::to_value(
            tauri::async_runtime::block_on(crate::commands::change_history::get_change_history(
                app.clone(),
                project(),
                change(),
                serde_json::from_value(args["query"].clone()).unwrap(),
            ))
            .unwrap(),
        )
        .unwrap(),
        "get_change_history_nodes" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::change_history::get_change_history_nodes(
                    app.clone(),
                    project(),
                    change(),
                    serde_json::from_value(args["query"].clone()).unwrap(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_history_nodes_by_id" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::change_history::get_change_history_nodes_by_id(
                    app.clone(),
                    project(),
                    change(),
                    args["historyVersion"].as_u64().unwrap(),
                    serde_json::from_value(args["nodeIds"].clone()).unwrap(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_history_detail" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::change_history::get_change_history_detail(
                    app.clone(),
                    project(),
                    change(),
                    args["eventId"].as_str().unwrap().into(),
                    args["historyVersion"].as_u64().unwrap(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_history_steps" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::change_history::get_change_history_steps(
                    app.clone(),
                    project(),
                    change(),
                    serde_json::from_value(args["query"].clone()).unwrap(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_history_members" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::change_history::get_change_history_members(
                    app.clone(),
                    project(),
                    change(),
                    serde_json::from_value(args["query"].clone()).unwrap(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_human_decisions" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::work_round::blocker_decisions::get_change_human_decisions(
                    app.clone(), project(), change(),
                ),
            ).unwrap(),
        ).unwrap(),
        "get_work_round_blockers" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::work_round::blocker_decisions::get_work_round_blockers(
                    app.clone(),
                    project(),
                    change(),
                    args["roundId"].as_str().map(str::to_owned),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_change_interactions" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::agent_interaction::get_change_interactions(
                    app.clone(),
                    project(),
                    change(),
                    args["includeDefinitionProposals"].as_bool(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "get_attempt_resource_metrics" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::attempt_runtime_lifecycle::get_attempt_resource_metrics(
                    app.state::<RegistryState>(),
                    project(),
                    args["attemptId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        "inspect_attempt_workspace_usage" => serde_json::to_value(
            tauri::async_runtime::block_on(
                crate::commands::attempt_workspace_usage::inspect_attempt_workspace_usage(
                    app.clone(),
                    project(),
                    args["attemptId"].as_str().unwrap().into(),
                ),
            )
            .unwrap(),
        )
        .unwrap(),
        _ => return None,
    };
    Some(output)
}
