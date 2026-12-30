use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use sdable_core::error::ErrorInput;
use serde::Deserialize;
use serde_json::{Value, json};
mod results;
mod workspace;
use results::report_result_to_parent;
pub(super) use results::resume_pending_parent_deliveries;
pub(crate) use workspace::require_child_workspace;

// Catalog identity is the user-visible program. Delegation isolation was
// probed on the effective invocation, including its argument and account scope.
fn require_delegation_input(
    state: &RegistryState,
    adapter: &str,
    program: &std::path::Path,
) -> Result<(), ErrorInput> {
    let config = state.agent_configuration.verified()?;
    if !config.enabled(adapter) {
        return Err(agents::tool_rejection(
            "Enable this Agent before delegating",
        ));
    }
    let command = state.sessions.cli_launchers().command(
        adapter,
        &config.selected_cli(adapter),
        program,
        config.uses_api_key(adapter),
    )?;
    state
        .sessions
        .require_initialized_delegation(adapter, &command)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateArgs {
    task: String,
    agent: String,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChildArgs {
    session_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FollowupArgs {
    session_id: String,
    message: String,
}

fn invocation_for(
    session: &sdable_core::session::SessionId,
) -> Result<agents::ToolInvocation, ErrorInput> {
    let invocation = agents::current_tool_invocation()
        .ok_or("This Sdable tool requires an authenticated MCP invocation")?;
    if invocation.session_id != session.as_str() {
        return Err(agents::tool_rejection(
            "Tool invocation belongs to another Session",
        ));
    }
    Ok(invocation)
}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    turn_id: &sdable_core::session::TurnId,
    output_locale: sdable_core::session_context::OutputLocale,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) -> Result<(), ErrorInput> {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    if has(agents::SdableTool::CreateSubagent) {
        let session_id = session.id.clone();
        let source_turn_id = turn_id.clone();
        let app_for_create = app.clone();
        tools.push(agents::DynamicTool {
        name: agents::SdableTool::CreateSubagent.into(),
        description: "Create one directly owned subagent with an explicit available agent and model. First call sdable_list_subagents for the current preference guidance and model choices. Supply a concrete task; Sdable derives the parent scope, workspace and permission. The response records acceptance and stable child Session and Turn identities; execution may still fail.".into(),
        input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["task","agent","model"],"properties":{"task":{"type":"string","minLength":1,"maxLength":20000},"agent":{"type":"string","minLength":1},"model":{"type":"string","minLength":1},"reasoningEffort":{"type":"string"},"serviceTier":{"type":"string"}}}),
        effects: agents::ToolEffects::new(false, None, Some(false), Some(true)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            let invocation = invocation_for(&session_id)?;
            let args: CreateArgs = serde_json::from_value(value).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            create_subagent(
                &app_for_create,
                &session_id,
                &source_turn_id,
                &invocation.invocation_id,
                args,
                output_locale,
            )
        }),
    });
    }
    if has(agents::SdableTool::FollowupSubagent) {
        let session_id = session.id.clone();
        let source_turn_id = turn_id.clone();
        let app_for_followup = app.clone();
        tools.push(agents::DynamicTool {
        name: agents::SdableTool::FollowupSubagent.into(),
        description: "Give a directly owned subagent more work. An idle child starts a Turn with its original Agent/model binding. For an active child, inspect the returned message receipt. Workspace, governance and active-child limits apply.".into(),
        input_schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["sessionId","message"],"properties":{"sessionId":{"type":"string"},"message":{"type":"string","minLength":1,"maxLength":20000}}}),
        effects: agents::ToolEffects::new(false, None, Some(false), Some(true)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            let invocation = invocation_for(&session_id)?;
            let args: FollowupArgs = serde_json::from_value(value).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            followup_subagent(
                &app_for_followup,
                &session_id,
                &source_turn_id,
                &invocation.invocation_id,
                args,
                output_locale,
            )
        }),
    });
    }
    if has(agents::SdableTool::ListSubagents) {
        let session_id = session.id.clone();
        let controller = Arc::clone(&state.sessions);
        let app_for_list = app.clone();
        let preference = state
            .sessions
            .read_session(&session.id)?
            .turn(turn_id)
            .and_then(|turn| turn.intent_snapshot)
            .and_then(|snapshot| snapshot.subagent_model_preference);
        tools.push(agents::DynamicTool {
        name: agents::SdableTool::ListSubagents.into(),
        description: "List this parent Session's subagents or inspect one directly owned child. Reports durable identity, selected model, Turn status and failure facts without starting work.".into(),
        input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{"sessionId":{"type":"string"}}}),
        effects: agents::ToolEffects::read_only(Some(false)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            invocation_for(&session_id)?;
            let args: ChildArgs = serde_json::from_value(value).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            let selection = super::subagent_selection::context(&app_for_list.state::<RegistryState>(), preference)?;
            let sessions = controller.read_family(&session_id)?;
            let detail = args.session_id.is_some();
            let children = match args.session_id {
                Some(id) => vec![sessions
                    .child_for_parent(&session_id, &sdable_core::session::SessionId::from(id))
                    .map_err(ErrorInput::source)?],
                None => sessions.children_of(&session_id),
            };
            let mut results = children.iter().map(|child| {
                let mut item = super::subagent_communication::child_snapshot(&sessions, &session_id, &child.id)?;
                if detail {
                    item["inputFacts"] = json!(super::subagent_communication::message_facts(&sessions, &child.id));
                }
                let task = child.delegated_task.as_deref();
                item["task"] = if detail { json!(task) } else { json!(task.map(|s| s.chars().take(240).collect::<String>())) };
                item["taskTruncated"] = json!(!detail && task.is_some_and(|s| s.chars().count() > 240));
                Ok(item)
            }).collect::<Result<Vec<_>, ErrorInput>>()?;
            drop(sessions);
            if detail {
                super::subagent_communication::attach_child_history(&controller, &children[0].id, &mut results[0])?;
            }
            Ok(serde_json::json!({"selection":selection,"subagents":results}))
        }),
    });
    }
    super::subagent_communication::append_tools(
        app,
        state,
        session,
        turn_id,
        output_locale,
        tools,
        selected,
    )?;
    Ok(())
}

fn create_subagent(
    app: &tauri::AppHandle,
    parent_id: &sdable_core::session::SessionId,
    source_turn_id: &sdable_core::session::TurnId,
    invocation_id: &str,
    args: CreateArgs,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<Value, ErrorInput> {
    if args.task.trim().is_empty() || args.task.len() > 20000 {
        return Err(agents::tool_rejection(
            "Subagent task must contain 1 to 20000 bytes",
        ));
    }
    let state = app.state::<RegistryState>();
    let parent = ensure_registered_session(&state, parent_id)?;
    super::session_capabilities::for_session(&parent)
        .require(super::session_capabilities::RoleGrant::ManageSubagents)?;
    if let Some(existing) = state
        .sessions
        .read_family(parent_id)?
        .delegated_session_receipt(
            parent_id,
            source_turn_id,
            invocation_id,
            &args.task,
            &args.agent,
            &args.model,
            args.reasoning_effort.as_deref(),
            args.service_tier.as_deref(),
        )
        .map_err(ErrorInput::source)?
    {
        return Ok(creation_receipt(&existing, false));
    }
    agent_runtime::require_managed_delegation(&parent.adapter)?;
    agent_runtime::require_managed_delegation(&args.agent)?;
    let parent_cwd = workspace::parent_workspace(&state, &parent, source_turn_id, output_locale)?;
    let (selection, parent_executable, child_executable) = {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        let parent_entry = metadata.usable_entry(&parent.adapter)?;
        let entry = metadata.usable_entry(&args.agent)?;
        let effort = match args.reasoning_effort.clone() {
            Some(explicit) => Some(explicit),
            None => entry
                .models
                .iter()
                .find(|model| model.id == args.model)
                .ok_or_else(|| {
                    agents::tool_rejection(format!(
                        "model {} is not in the current catalog",
                        args.model
                    ))
                })?
                .default_reasoning_effort
                .clone(),
        };
        let selection = agents::intents::validate_selection(
            &agents::intents::IntentSelection {
                agent: args.agent.clone(),
                model: args.model.clone(),
                reasoning_effort: effort,
                service_tier: args.service_tier.clone(),
                managed_execution_permission: None,
                runtime_fingerprint: entry.runtime_fingerprint.clone(),
            },
            &metadata,
        )?;
        (
            selection,
            parent_entry.executable_path.clone(),
            entry.executable_path.clone(),
        )
    };
    require_delegation_input(&state, &parent.adapter, &parent_executable)?;
    require_delegation_input(&state, &args.agent, &child_executable)?;
    let owner = crate::control_plane::task_supervisor::supervisor(app)?;
    let (admitted, permission_mode) = state.sessions.with_family_owned(parent_id, |sessions| {
        let source = sessions
            .turn(source_turn_id)
            .ok_or("Source Turn disappeared")?;
        if source.session_id != *parent_id {
            return Err(agents::tool_rejection(
                "Source Turn belongs to another Session",
            ));
        }
        let permission_mode = source
            .permission_mode
            .as_deref()
            .ok_or("Source Turn has no accepted permission policy")?;
        let permission_mode: agents::AgentPermissionMode =
            serde_json::from_str(&format!("\"{permission_mode}\""))
                .map_err(|_| "Source Turn permission policy is unavailable")?;
        let mut next = sessions.clone();
        let mut admission = next
            .admit_delegated_session_with_requested_effort(
                parent_id,
                source_turn_id,
                invocation_id,
                &args.task,
                &args.agent,
                &selection.model,
                args.reasoning_effort.as_deref(),
                selection.reasoning_effort.clone(),
                selection.service_tier.clone(),
            )
            .map_err(ErrorInput::source)?;
        if admission.created {
            admission.session = next
                .bind_delegated_workspace(
                    &admission.session.id,
                    parent_cwd.to_string_lossy().into_owned(),
                )
                .map_err(ErrorInput::source)?;
            sessions.persist(next)?;
        }
        Ok((admission, permission_mode))
    })?;
    let child = admitted.session;
    if admitted.created {
        crate::control_plane::projection_events::emit_session_subject_projection_invalidation(
            &state.app_handle,
            &state.projection_invalidation_revision,
            &parent,
        );
        let child_id = child.id.clone();
        let parent_id = parent_id.clone();
        let source_turn_id = source_turn_id.clone();
        let app = app.clone();
        let task = args.task;
        let model = selection.model;
        let reasoning_effort = selection.reasoning_effort;
        let service_tier = selection.service_tier;
        let turn_id = sdable_core::session::initial_delegated_turn_id(&child_id);
        let work_child = child_id.clone();
        let work_turn = turn_id.as_str().to_owned();
        let work_app = app.clone();
        let settle_app = app.clone();
        let settle_child = child_id.clone();
        let settle_parent = parent_id.clone();
        let settle_source = source_turn_id.clone();
        let settle_turn = turn_id.clone();
        let submitted = owner.submit(
            "subagent_dispatch",
            crate::control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let result = super::agent_turn_submission::send_agent_message_inner_with_actor(
                    work_app.clone(),
                    work_app.state::<RegistryState>(),
                    work_child.as_str().to_string(),
                    model,
                    reasoning_effort,
                    service_tier,
                    task.clone(),
                    Vec::new(),
                    Vec::new(),
                    output_locale,
                    permission_mode,
                    work_turn.clone(),
                    None,
                    None,
                    Some(sdable_core::session::SessionMessageSource::Delegated),
                    sdable_core::session::SessionEventKind::SystemNotice,
                    Some(task),
                    sdable_core::action::ActionActor::Agent {
                        session_id: work_child.as_str().to_string(),
                    },
                    None,
                    None,
                )
                .await
                .map_err(|error| error.0);
                TaskOutcome::from_scoped_result(result)
            },
            move |outcome| async move {
                settle_delegated_dispatch(
                    &settle_app,
                    &settle_parent,
                    &settle_source,
                    &settle_child,
                    &settle_turn,
                    outcome.and_then(|result| result.map(|_| ())),
                    output_locale,
                )
            },
        );
        if let Err(error) = submitted {
            settle_delegated_dispatch(
                &app,
                &parent_id,
                &source_turn_id,
                &child_id,
                &turn_id,
                Err(error.clone()),
                output_locale,
            )?;
            return Err(error.into());
        }
        let _ = app.emit(
            "sdable-subagent-created",
            serde_json::json!({
                "parentSessionId": parent_id,
                "sessionId": child.id,
            }),
        );
    }
    Ok(creation_receipt(&child, admitted.created))
}

fn creation_receipt(child: &sdable_core::session::AgentSession, created: bool) -> Value {
    serde_json::json!({
        "sessionId": child.id,
        "turnId": sdable_core::session::initial_delegated_turn_id(&child.id),
        "accepted": true,
        "created": created,
        "started": false,
    })
}

fn followup_subagent(
    app: &tauri::AppHandle,
    parent_id: &sdable_core::session::SessionId,
    source_turn_id: &sdable_core::session::TurnId,
    invocation_id: &str,
    args: FollowupArgs,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<Value, ErrorInput> {
    if args.message.trim().is_empty() || args.message.len() > 20000 {
        return Err(agents::tool_rejection(
            "Follow-up must contain 1 to 20000 bytes",
        ));
    }
    let state = app.state::<RegistryState>();
    let child_id = sdable_core::session::SessionId::from(args.session_id.clone());
    if let Some(existing) = state
        .sessions
        .read_family(parent_id)?
        .delegated_followup_receipt(
            parent_id,
            source_turn_id,
            &child_id,
            invocation_id,
            &args.message,
        )
        .map_err(ErrorInput::source)?
    {
        return Ok(serde_json::json!({
            "sessionId": existing.session.id, "turnId": existing.turn_id,
            "accepted": true, "created": false, "started": false,
        }));
    }
    let parent = ensure_registered_session(&state, parent_id)?;
    agent_runtime::require_managed_delegation(&parent.adapter)?;
    let child = state
        .sessions
        .read(&parent.project_id)?
        .child_for_parent(parent_id, &child_id)
        .map_err(ErrorInput::source)?;
    agent_runtime::require_managed_delegation(&child.adapter)?;
    let (selection, parent_executable, child_executable) = {
        let metadata = state
            .agent_metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        let parent_entry = metadata.usable_entry(&parent.adapter)?;
        let entry = metadata.usable_entry(&child.adapter)?;
        let selection = agents::intents::validate_selection(
            &agents::intents::IntentSelection {
                agent: child.adapter.clone(),
                model: child
                    .model
                    .clone()
                    .ok_or("Child model binding is missing")?,
                reasoning_effort: child.reasoning_effort.clone(),
                service_tier: child.service_tier.clone(),
                managed_execution_permission: None,
                runtime_fingerprint: entry.runtime_fingerprint.clone(),
            },
            &metadata,
        )?;
        (
            selection,
            parent_entry.executable_path.clone(),
            entry.executable_path.clone(),
        )
    };
    require_delegation_input(&state, &parent.adapter, &parent_executable)?;
    require_delegation_input(&state, &child.adapter, &child_executable)?;
    let cwd = super::workspace_resolution::session_execution_workspace(&state, &child)?;
    let parent_cwd = workspace::parent_workspace(&state, &parent, source_turn_id, output_locale)?;
    require_child_workspace(&child, &parent_cwd)?;
    require_child_workspace(&child, &cwd)?;
    let owner = crate::control_plane::task_supervisor::supervisor(app)?;
    use std::ops::ControlFlow;
    let followup = state.sessions.with_family_owned(parent_id, |sessions| {
        let source = sessions
            .turn(source_turn_id)
            .ok_or("Source Turn disappeared")?;
        if source.session_id != *parent_id {
            return Err(agents::tool_rejection(
                "Source Turn belongs to another Session",
            ));
        }
        let permission: agents::AgentPermissionMode = serde_json::from_str(&format!(
            "\"{}\"",
            source
                .permission_mode
                .as_deref()
                .ok_or("Source Turn permission is unavailable")?
        ))
        .map_err(|_| "Source Turn permission is invalid")?;
        let mut next = sessions.clone();
        if let Some(message) = next
            .admit_active_delegated_followup(
                parent_id,
                source_turn_id,
                &child_id,
                invocation_id,
                &args.message,
            )
            .map_err(ErrorInput::source)?
        {
            if message.created {
                sessions.persist(next)?;
            }
            return Ok(ControlFlow::Break(message));
        }
        let admitted = next
            .admit_delegated_followup(
                parent_id,
                source_turn_id,
                &child_id,
                invocation_id,
                &args.message,
            )
            .map_err(ErrorInput::source)?;
        if admitted.created {
            sessions.persist(next)?;
        }
        Ok(ControlFlow::Continue((admitted, permission)))
    })?;
    let (admitted, permission_mode) = match followup {
        ControlFlow::Continue((admission, permission)) => (admission, permission),
        ControlFlow::Break(admitted) => {
            let status = super::subagent_communication::steer_fact(
                app,
                &child_id,
                &admitted.fact.id,
                output_locale,
                false,
            )?;
            return Ok(
                json!({"sessionId": child_id, "messageId": admitted.fact.id, "accepted": true, "created": admitted.created,
            "started": false, "status": status}),
            );
        }
    };
    if admitted.created {
        crate::control_plane::projection_events::emit_session_subject_projection_invalidation(
            &state.app_handle,
            &state.projection_invalidation_revision,
            &child,
        );
        let app = app.clone();
        let child_id = child.id;
        let parent_id = parent_id.clone();
        let source_turn_id = source_turn_id.clone();
        let turn_id = admitted.turn_id.clone();
        let content = args.message;
        let work_child = child_id.clone();
        let work_turn = turn_id.as_str().to_owned();
        let work_app = app.clone();
        let settle_app = app.clone();
        let settle_child = child_id.clone();
        let settle_parent = parent_id.clone();
        let settle_source = source_turn_id.clone();
        let settle_turn = turn_id.clone();
        let submitted = owner.submit(
            "subagent_dispatch",
            crate::control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let result = super::agent_turn_submission::send_agent_message_inner_with_actor(
                    work_app.clone(),
                    work_app.state::<RegistryState>(),
                    work_child.as_str().to_string(),
                    selection.model,
                    selection.reasoning_effort,
                    selection.service_tier,
                    content.clone(),
                    Vec::new(),
                    Vec::new(),
                    output_locale,
                    permission_mode,
                    work_turn.as_str().to_string(),
                    None,
                    None,
                    Some(sdable_core::session::SessionMessageSource::Delegated),
                    sdable_core::session::SessionEventKind::SystemNotice,
                    Some(content),
                    sdable_core::action::ActionActor::Agent {
                        session_id: work_child.as_str().to_string(),
                    },
                    None,
                    None,
                )
                .await
                .map_err(|error| error.0);
                TaskOutcome::from_scoped_result(result)
            },
            move |outcome| async move {
                settle_delegated_dispatch(
                    &settle_app,
                    &settle_parent,
                    &settle_source,
                    &settle_child,
                    &settle_turn,
                    outcome.and_then(|result| result.map(|_| ())),
                    output_locale,
                )
            },
        );
        if let Err(error) = submitted {
            settle_delegated_dispatch(
                &app,
                &parent_id,
                &source_turn_id,
                &child_id,
                &turn_id,
                Err(error.clone()),
                output_locale,
            )?;
            return Err(error.into());
        }
    }
    Ok(
        serde_json::json!({"sessionId":child_id,"turnId":admitted.turn_id,"accepted":true,"created":admitted.created,"started":false}),
    )
}

fn settle_delegated_dispatch(
    app: &tauri::AppHandle,
    parent: &sdable_core::session::SessionId,
    source: &sdable_core::session::TurnId,
    child: &sdable_core::session::SessionId,
    turn: &sdable_core::session::TurnId,
    outcome: Result<(), sdable_core::error::ScopedError>,
    locale: sdable_core::session_context::OutputLocale,
) -> Result<(), sdable_core::error::ScopedError> {
    use sdable_core::error::ErrorScope;
    let mut primary = outcome.err();
    if let Some(error) = primary.as_mut() {
        let saved = crate::response::unwind::sync(
            "subagent_dispatch:reservation",
            std::panic::AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                let state = app.state::<RegistryState>();
                let project = state.sessions.with_family_owned(child, |sessions| {
                    let mut next = sessions.clone();
                    settle_dispatch_reservation(&mut next, child, turn, error.to_string())?;
                    sessions.persist(next)?;
                    Ok(sessions.project_id().clone())
                })?;
                crate::control_plane::projection_events::emit_domain_projection_invalidation(
                    &state,
                    sdable_core::action::ActionDomain::Session,
                    project,
                    Some(parent.as_str().to_owned()),
                );
                Ok(())
            }),
        )
        .and_then(|result| {
            result.map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
        });
        if let Err(handling) = saved {
            error.handling_failed(handling);
            return Err(error.clone());
        }
    }
    let reported = crate::response::unwind::sync(
        "subagent_dispatch:parent_result",
        std::panic::AssertUnwindSafe(|| {
            report_result_to_parent(app, parent, source, child, turn.as_str(), locale)
        }),
    )
    .and_then(|result| {
        result.map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    });
    if let Err(handling) = reported {
        if let Some(mut error) = primary {
            error.handling_failed(handling);
            return Err(error);
        }
        return Err(handling);
    }
    if let Some(error) = primary {
        crate::control_plane::task_supervisor::report(app, error);
    }
    Ok(())
}

fn settle_dispatch_reservation(
    store: &mut sdable_core::session::SessionStore,
    child: &sdable_core::session::SessionId,
    turn: &sdable_core::session::TurnId,
    summary: String,
) -> Result<(), ErrorInput> {
    if store.turn(turn).is_some() {
        return Ok(());
    }
    if store.pending_delegated_followup_turn(child).as_ref() == Some(turn) {
        store
            .release_delegated_followup(child, turn, summary)
            .map_err(ErrorInput::source)?;
    } else if store.turns_for_session(child).is_empty()
        && *turn == sdable_core::session::initial_delegated_turn_id(child)
        && !store
            .message_queue(child)
            .map_err(sdable_core::error::ErrorInput::message)?
            .paused
    {
        store
            .mark_delegation_start_failed(child, summary)
            .map_err(ErrorInput::source)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
