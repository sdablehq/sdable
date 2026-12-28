use super::*;
use control_plane::preview_target::PreviewControlTarget;
use sdable_core::error::ErrorInput;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

struct Connection {
    lease: Option<PreviewCaptureLease>,
    cleanup: Option<(
        crate::preview_provider::PreviewProviderRegistry,
        std::path::PathBuf,
    )>,
    target: PreviewControlTarget,
}

impl Connection {
    fn close(mut self) -> Result<(), ErrorInput> {
        match (self.lease.take(), self.cleanup.take()) {
            (Some(lease), Some((provider, node))) => lease.close_native(provider, node),
            _ => Ok(()),
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let (Some(lease), Some((provider, node))) = (self.lease.take(), self.cleanup.take()) {
            lease.defer_native_release(provider, node);
        }
    }
}

#[derive(Default)]
struct PreviewSession {
    closed: AtomicBool,
    interrupt: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    connection: Mutex<Option<Connection>>,
}

impl PreviewSession {
    fn with_state<T>(
        &self,
        operation: impl FnOnce(&mut Option<Connection>) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        if self.closed.load(Ordering::Acquire) {
            return Err(agents::tool_rejection("Preview Turn has ended"));
        }
        let mut slot = self.connection.try_lock().map_err(|error| match error {
            std::sync::TryLockError::WouldBlock => {
                agents::tool_rejection("Preview session is busy; retry after the current operation")
            }
            std::sync::TryLockError::Poisoned(_) => {
                ErrorInput::from("Preview session lock poisoned")
            }
        })?;
        if self.closed.load(Ordering::Acquire) {
            slot.take();
            return Err(agents::tool_rejection("Preview Turn has ended"));
        }
        let result = operation(&mut slot);
        {
            let mut interrupt = self.interrupt.lock().unwrap_or_else(|e| e.into_inner());
            if self.closed.load(Ordering::Acquire) && interrupt.is_some() {
                if let Some(cancel) = interrupt.take() {
                    cancel();
                }
                drop(interrupt);
                slot.take();
                return result.and_then(|_| {
                    Err(ErrorInput::from(
                        "Preview Turn ended during native operation; effects may be unknown",
                    ))
                });
            }
            if slot.is_none() {
                interrupt.take();
            }
        }
        if self.closed.load(Ordering::Acquire) {
            slot.take();
        }
        result
    }
}

pub(super) struct PreviewTurnGuard(Arc<PreviewSession>);

impl Drop for PreviewTurnGuard {
    fn drop(&mut self) {
        self.0.closed.store(true, Ordering::Release);
        if let Some(cancel) = self
            .0
            .interrupt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            cancel();
        }
        match self.0.connection.try_lock() {
            Ok(mut slot) => {
                slot.take();
            }
            Err(std::sync::TryLockError::Poisoned(error)) => {
                error.into_inner().take();
            }
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
    }
}

fn connect(
    session: &PreviewSession,
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    slot: &mut Option<Connection>,
    service_id: Option<&str>,
    owner: &control_plane::preview::PreviewAgentOwner,
) -> Result<agents::ToolOutcome, ErrorInput> {
    if let Some(previous) = slot.take() {
        previous.close()?;
    }
    replace_connection(slot, || {
        let (mut lease, target) = preview_agent_operations::begin_preview_computer_for_agent(
            app,
            project_id,
            change_id,
            service_id,
            owner.clone(),
        )?;
        let state = app.state::<RegistryState>();
        let cleanup = target
            .is_native()
            .then(|| {
                Ok::<_, ErrorInput>((
                    state
                        .project_preview_providers(project_id)
                        .map_err(sdable_core::error::ErrorInput::message)?,
                    preview_provider_node(&state)?,
                ))
            })
            .transpose()?;
        if let Some((provider, node)) = &cleanup {
            let (binding, service, scope, manifest, change_name) = state
                .runtime
                .with_instance_operation(&target.instance(), || {
                    state.runtime.validate_control(&target)?;
                    lease.retain_native(provider.clone(), node.clone())?;
                    {
                        let mut interrupt = session
                            .interrupt
                            .lock()
                            .map_err(|_| "Preview interrupt lock poisoned")?;
                        *interrupt = lease.turn_interrupt();
                        if session.closed.load(Ordering::Acquire) {
                            return Err(agents::tool_rejection("Preview Turn has ended"));
                        }
                    }
                    provider.release_native_control_blocking(
                        &target.instance(),
                        node,
                        target.lease_id(),
                        true,
                    )?;
                    let (runtime, binding) = preview_agent_operations::bound_preview_for_agent(
                        &state, project_id, change_id, &target,
                    )?;
                    let service = basis_service(&runtime, &binding)?;
                    let (scope, manifest) =
                        provider.native_policy_blocking(&binding, &service, node)?;
                    let change_name =
                        state.change.authority.read_owned(project_id, |authority| {
                            authority
                                .change(project_id, change_id)
                                .map(|change| change.title)
                                .map_err(ErrorInput::from)
                        })?;
                    lease.check_native_release()?;
                    Ok((binding, service, scope, manifest, change_name))
                })?;
            // The user may take over or stop the Turn while deciding. Never
            // wait for the native prompt while holding the instance lock.
            let approval = crate::native_preview::confirm_connection(
                app,
                &session.closed,
                target.lease_id(),
                &scope,
                &manifest,
                &change_name,
                || {
                    lease.check_native_release()?;
                    state.runtime.validate_control(&target)?;
                    Ok(())
                },
            )?;
            state
                .runtime
                .with_instance_operation(&target.instance(), || {
                    state.runtime.validate_control(&target)?;
                    lease.check_native_release()?;
                    provider.authorize_native(
                        &binding,
                        &service,
                        node,
                        approval,
                        lease.indicator_release(),
                    )?;
                    lease.check_native_release()?;
                    Ok(())
                })?;
        }
        if session.closed.load(Ordering::Acquire) {
            return Err(agents::tool_rejection("Preview Turn has ended"));
        }
        state.runtime.validate_control(&target)?;
        let connection = Connection {
            lease: Some(lease),
            target,
            cleanup,
        };
        let observation = preview_agent_operations::preview_computer_for_agent(
            app,
            project_id,
            change_id,
            &connection.target,
            serde_json::json!({"action": "screenshot", "inputMode": "background"}),
        )?;
        Ok((connection, observation))
    })
}

fn replace_connection<T, R>(
    slot: &mut Option<T>,
    open: impl FnOnce() -> Result<(T, R), ErrorInput>,
) -> Result<R, ErrorInput> {
    slot.take();
    let (connection, observation) = open()?;
    *slot = Some(connection);
    Ok(observation)
}

fn list(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    slot: &Option<Connection>,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    let attempt_id = state.change.authority.read_owned(project_id, |authority| {
        authority
            .change(project_id, change_id)
            .map(|change| change.attempt_id)
            .map_err(ErrorInput::from)
    })?;
    let Some(attempt_id) = attempt_id else {
        return Ok(serde_json::json!({"previews": [], "reason": "Change has no active Attempt"}));
    };
    let runtime = state.runtime.snapshot(project_id)?;
    let previews = preview_runtime::current_preview_bindings(&runtime, &attempt_id).into_iter()
        .filter(|binding| &binding.project_id == project_id && &binding.change_id == change_id && binding.preview.is_some())
        .map(|binding| {
            let instance = sdable_core::runtime::ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
            serde_json::json!({
                "serviceId": binding.service_id,
                "name": basis_service(&runtime, &binding).map(|service| service.name.clone()).unwrap_or_else(|_| binding.service_id.as_str().to_string()),
                "state": binding.state,
                "selected": slot.as_ref().is_some_and(|connection| connection.target.instance() == instance),
                "automation": state.runtime.activity(&instance).automation,
                "error": binding.last_error,
            })
        }).collect::<Vec<_>>();
    Ok(serde_json::json!({"previews": previews}))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConnectArguments {
    service_id: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyArguments {}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    session: &sdable_core::session::AgentSession,
    change_id: &sdable_core::authority::ChangeId,
    turn_id: &sdable_core::session::TurnId,
    dynamic_tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) -> Option<PreviewTurnGuard> {
    let has = |name: &str| selected.iter().any(|item| item.as_str() == name);
    preview_lifecycle_tools::append_tools(app, session, dynamic_tools, selected);
    let needs_connection = selected.iter().any(|name| {
        name.as_str() == agents::SdableTool::ReadPreviewServices.as_str()
            || name.as_str() == agents::SdableTool::ConnectPreview.as_str()
            || name.as_str() == agents::SdableTool::DisconnectPreview.as_str()
            || name.as_str() == agents::SdableTool::PreviewComputer.as_str()
            || name.as_str() == agents::SdableTool::PreviewCapture.as_str()
            || crate::preview_browser::tools().iter().any(|tool| {
                agents::ToolName::preview_browser(&tool.name).is_ok_and(|id| id == *name)
            })
            || crate::native_preview::capabilities::tools()
                .iter()
                .any(|tool| {
                    agents::ToolName::preview_native(&tool.name).is_ok_and(|id| id == *name)
                })
    });
    if !needs_connection {
        return None;
    }
    let connection = Arc::new(PreviewSession::default());
    let owner = control_plane::preview::PreviewAgentOwner {
        session_id: session.id.clone(),
        turn_id: turn_id.clone(),
    };
    if has(agents::SdableTool::ReadPreviewServices.as_str()) {
        let list_connection = connection.clone();
        let list_app = app.clone();
        let list_project = session.project_id.clone();
        let list_change = change_id.clone();

        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::read_only(Some(false)),
            name: agents::SdableTool::ReadPreviewServices.into(),
            description: ("List this Change's current Preview services with their actual state, selection and automation facts. This read does not connect, start, stop or capture anything. No Change, Attempt, port or window identifiers are needed; Host binds the current Attempt and Change.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                let _: EmptyArguments = serde_json::from_value(arguments).map_err(|error| agents::tool_rejection(format!("Invalid Preview service read: {error}")))?;
                list_connection.with_state(|slot| list(&list_app, &list_project, &list_change, slot).map(agents::ToolOutcome::from))
            }),
        });
    }
    if has(agents::SdableTool::ConnectPreview.as_str()) {
        let connect_connection = connection.clone();
        let connect_app = app.clone();
        let connect_project = session.project_id.clone();
        let connect_change = change_id.clone();
        let connect_owner = owner.clone();

        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
            name: agents::SdableTool::ConnectPreview.into(),
            description: ("Connect to one of this Change's Preview services. Supply serviceId only when selection is needed. Connecting releases the old connection and returns a fresh screenshot; failure leaves you disconnected. Use connect explicitly to recover a stale runtime. If connection fails, inspect the service list and the returned error before retrying. Capture target identity missing is a provider identity failure, not proof of missing permission; repeated connect cannot repair unchanged provider output. Do not capture until connection and observation succeed. No Change, Attempt, port or window identifiers are needed.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{"serviceId":{"type":"string","minLength":1}}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                let arguments: ConnectArguments = serde_json::from_value(arguments).map_err(|error| agents::tool_rejection(format!("Invalid Preview connect request: {error}")))?;
                if connect_connection.closed.load(Ordering::Acquire) { return Err(agents::tool_rejection("Preview Turn has ended")); }
                connect_connection.with_state(|slot| connect(&connect_connection, &connect_app, &connect_project, &connect_change, slot, arguments.service_id.as_deref(), &connect_owner))
            }),
        });
    }
    if has(agents::SdableTool::DisconnectPreview.as_str()) {
        let disconnect_connection = connection.clone();

        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(false), None, Some(false)),
            name: agents::SdableTool::DisconnectPreview.into(),
            description: ("Release this Turn's Preview control connection without stopping the Preview or changing its runtime state. The connection is also released when the Turn ends. No Change, Attempt, service, port or window identifiers are needed.").to_string(),
            input_schema: serde_json::json!({"type":"object","additionalProperties":false,"properties":{}}),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                let _: EmptyArguments = serde_json::from_value(arguments).map_err(|error| agents::tool_rejection(format!("Invalid Preview disconnect request: {error}")))?;
                disconnect_connection.with_state(|slot| {
                    if let Some(previous) = slot.take() { previous.close()?; }
                    Ok(agents::ToolOutcome::success("Preview disconnected", serde_json::json!({"connected":false})))
                })
            }),
        });
    }
    if has(agents::SdableTool::PreviewComputer.as_str()) {
        let computer_app = app.clone();
        let computer_project_id = session.project_id.clone();
        let computer_connection = connection.clone();
        let computer_change_id = change_id.clone();

        let (computer_description, computer_schema) = computer_tool_definition();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::new(false, Some(true), Some(false), None),
            name: COMPUTER_PREVIEW_TOOL.into(),
            description: computer_description,
            input_schema: computer_schema,
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                if computer_connection.closed.load(Ordering::Acquire) {
                    return Err(agents::tool_rejection("Preview Turn has ended"));
                }
                let action = arguments
                    .get("action")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("screenshot")
                    .to_string();
                if action != "screenshot"
                    || arguments
                        .as_object()
                        .is_none_or(|o| o.keys().any(|key| key != "action"))
                {
                    return Err(agents::tool_rejection(
                        "Retired Preview action; use original Cua or browser tools",
                    ));
                }
                computer_connection.with_state(|slot| {
                    if slot.is_none() {
                        return connect(
                            &computer_connection,
                            &computer_app,
                            &computer_project_id,
                            &computer_change_id,
                            slot,
                            None,
                            &owner,
                        );
                    }
                    let result = preview_agent_operations::preview_computer_for_agent(
                        &computer_app,
                        &computer_project_id,
                        &computer_change_id,
                        &slot.as_ref().expect("connected").target,
                        arguments,
                    );
                    if result.as_ref().is_err_and(|error| !error.is_rejection()) {
                        slot.take();
                    }
                    result
                })
            }),
        });
    }
    if has(agents::SdableTool::PreviewCapture.as_str()) {
        let capture_app = app.clone();
        let capture_connection = connection.clone();
        let capture_project_id = session.project_id.clone();
        let capture_change_id = change_id.clone();

        let capture_turn_id = turn_id.clone();
        dynamic_tools.push(agents::DynamicTool {
                    effects: agents::ToolEffects::new(false, Some(true), Some(false), None),
                    name: CAPTURE_PREVIEW_TOOL.into(),
                    description: ("Create the final governed Capture only after a successful Preview connection and fresh observation have reached the intended scene. If asked to connect and observe first, use sdable_connect_preview and sdable_preview_computer screenshot successfully before retrying. A failed connection is not an observed scene. Bind it to one or more exact current Requirement keys and explain in evidenceRationale what is visible and why that image supports those Requirements. A Capture remains observation material until submitted and independently reviewed. Set includeWindowState only when application Webview diagnostics are needed; those facts are distinct from the actual native screenshot target and diagnostic failure does not discard the image.").to_string(),
                    input_schema: serde_json::json!({ "type": "object", "additionalProperties": false, "required": ["requirementKeys", "evidenceRationale"], "properties": {
                        "requirementKeys": { "type": "array", "items": { "type": "string", "minLength": 1 } },
                        "evidenceRationale": { "type": "string", "minLength": 1 },
                        "includeWindowState": { "type": "boolean" }
                    } }),
                    action_execution_id: None,
                    handler: agents::tool_handler(move |arguments| {
                        if capture_connection.closed.load(Ordering::Acquire) { return Err(agents::tool_rejection("Preview Turn has ended")); }
                        capture_connection.with_state(|slot| {
                            let target = &slot.as_ref().ok_or_else(|| agents::tool_rejection("Connect and observe the Preview before Capture"))?.target;
                            preview_agent_operations::capture_preview_evidence_for_agent(&capture_app, &capture_project_id, &capture_change_id, &capture_turn_id, target, arguments)
                        })
                    }),
                });
    }
    for tool in crate::preview_browser::tools() {
        if !selected.contains(
            &agents::ToolName::preview_browser(&tool.name)
                .expect("validated Preview browser catalog"),
        ) {
            continue;
        }
        let browser_app = app.clone();
        let browser_connection = connection.clone();
        let project_id = session.project_id.clone();
        let change_id = change_id.clone();

        let name = tool.name.clone();
        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::unknown(),
            name: agents::ToolName::preview_browser(&tool.name).expect("validated Preview browser catalog"),
            description: format!("{}\nOperates only the Web Preview selected by sdable_connect_preview. Connect first. These browser tools cannot inspect a native Tauri Preview; connect the native Preview and use its Cua tools for observation and input.", tool.description),
            input_schema: tool.input_schema,
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| {
                if browser_connection.closed.load(Ordering::Acquire) { return Err(agents::tool_rejection("Preview Turn has ended")); }
                browser_connection.with_state(|slot| {
                    let target = &slot.as_ref().ok_or_else(|| agents::tool_rejection("Connect a Web Preview using sdable_connect_preview before browser tools"))?.target;
                    preview_agent_operations::browser_tool_for_agent(&browser_app, &project_id, &change_id, target, &name, arguments)
                })
            }),
        });
    }
    for tool in crate::native_preview::capabilities::tools() {
        if !selected
            .contains(&agents::ToolName::preview_native(&tool.name).expect("pinned Cua catalog"))
        {
            continue;
        }
        let app = app.clone();
        let connection = connection.clone();
        let project_id = session.project_id.clone();
        let change_id = change_id.clone();
        let name = tool.name.clone();

        dynamic_tools.push(agents::DynamicTool {
            effects: agents::ToolEffects::unknown(),
            name: agents::ToolName::preview_native(&tool.name).expect("pinned Cua catalog"),
            description: format!("{}\nBound to the native Preview connected through sdable_connect_preview. Host supplies the connected PID when omitted and rejects any different PID. Use only the approved target and the arguments in this schema. Calls return the original MCP result. Observe explicitly after input; never replay unknown effects. File output is limited to the connection's output directory.",tool.description),
            input_schema: tool.agent_schema(),
            action_execution_id: None,
            handler: agents::tool_handler(move |arguments| connection.with_state(|slot| {
                let target = &slot.as_ref().ok_or_else(|| agents::tool_rejection("Connect a native Preview before using Cua tools"))?.target;
                let result = preview_agent_operations::native_tool_for_agent(&app,&project_id,&change_id,target,&name,arguments);
                if result.as_ref().is_err_and(|error| !error.is_rejection()) { slot.take(); }
                result
            })),
        });
    }
    Some(PreviewTurnGuard(connection))
}

#[cfg(test)]
mod tests;

pub(crate) fn computer_tool_definition() -> (String, serde_json::Value) {
    (
        ("Observe the connected Preview. The first screenshot connects only when exactly one Preview is available. Native connection requires review of its generated Cua capability manifest. For native input use only the advertised Cua tools with the returned target identity; for Web input use browser_* tools. The retired native action aliases are not accepted. A screenshot is observation material, not governed Capture or task completion.").to_string(),
        serde_json::json!({"type":"object","additionalProperties":false,"required":["action"],
            "properties":{"action":{"type":"string","enum":["screenshot"]}}}),
    )
}
