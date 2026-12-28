use super::*;
use sdable_core::error::ErrorInput;

pub(super) fn begin_preview_computer_for_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    service_id: Option<&str>,
    owner: control_plane::preview::PreviewAgentOwner,
) -> Result<
    (
        PreviewCaptureLease,
        control_plane::preview_target::PreviewControlTarget,
    ),
    ErrorInput,
> {
    let state = app.state::<RegistryState>();
    let attempt_id = state.change.authority.read_owned(project_id, |authority| {
        authority
            .change(project_id, change_id)
            .map_err(ErrorInput::from)?
            .attempt_id
            .ok_or_else(|| agents::tool_rejection("Change has no active Attempt"))
    })?;
    let binding = resolve_preview_binding(
        &state.runtime.snapshot(project_id)?,
        &attempt_id,
        service_id,
    )?;
    if binding.state != sdable_core::runtime::ServiceRuntimeState::Ready {
        return Err(agents::tool_rejection(
            "Preview service is not ready; connection remains disconnected",
        ));
    }
    let instance = sdable_core::runtime::ServiceRuntimeRef::new(
        attempt_id.clone(),
        binding.service_id.clone(),
    );
    state.runtime.with_instance_operation(&instance, || {
        let lease = begin_preview_capture(app, project_id, &attempt_id, &binding.service_id)?;
        lease.assign_agent(owner)?;
        let target = lease.bind_target(binding)?;
        Ok((lease, target))
    })
}

pub(super) fn bound_preview_for_agent(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    target: &control_plane::preview_target::PreviewControlTarget,
) -> Result<
    (
        sdable_core::runtime::RuntimeStore,
        sdable_core::runtime::AttemptServiceBinding,
    ),
    ErrorInput,
> {
    let attempt_id = state.change.authority.read_owned(project_id, |authority| {
        authority
            .change(project_id, change_id)
            .map_err(ErrorInput::from)?
            .attempt_id
            .ok_or_else(|| ErrorInput::message("Change has no active Attempt"))
    })?;
    let runtime = state.runtime.snapshot(project_id)?;
    let instance = target.instance();
    let binding = runtime
        .binding(&instance.attempt_id, &instance.service_id)
        .ok_or("Bound Preview runtime no longer exists")?;
    if &binding.project_id != project_id || &binding.change_id != change_id {
        return Err("Preview target belongs to another Change".into());
    }
    target.validate(&attempt_id, &binding)?;
    state.runtime.validate_control(target)?;
    Ok((runtime, binding))
}

pub(super) fn preview_computer_for_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    target: &control_plane::preview_target::PreviewControlTarget,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let state = app.state::<RegistryState>();
    state
        .runtime
        .with_instance_operation(&target.instance(), || {
            preview_computer_for_agent_inner(app, project_id, change_id, target, arguments)
        })
}

fn preview_computer_for_agent_inner(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    target: &control_plane::preview_target::PreviewControlTarget,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    use base64::Engine;
    let state = app.state::<RegistryState>();
    let (runtime, binding) = bound_preview_for_agent(&state, project_id, change_id, target)?;
    let attempt_id = binding.attempt_id.clone();
    let service = basis_service(&runtime, &binding)?;
    let node = preview_provider_node(&state)?;
    let mut arguments = arguments;
    arguments
        .as_object_mut()
        .ok_or_else(|| agents::tool_rejection("Computer arguments must be an object"))?
        .insert("controlLease".into(), serde_json::json!(target.lease_id()));
    let observation = state
        .project_preview_providers(project_id)
        .map_err(sdable_core::error::ErrorInput::message)?
        .computer_blocking(&binding, &service, &node, arguments)?;
    let bytes = std::fs::read(&observation.output_path).map_err(ErrorInput::from)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    bound_preview_for_agent(&state, project_id, change_id, target)?;
    let _ = app.emit(
        "sdable-preview-computer-observation",
        serde_json::json!({
            "projectId": project_id,
            "attemptId": attempt_id,
            "serviceId": binding.service_id,
            "revision": observation.revision,
            "image": format!("data:image/png;base64,{encoded}")
        }),
    );
    Ok(agents::ToolOutcome::success("Preview observed", serde_json::json!({
        "serviceId": binding.service_id,
        "url": observation.url,
        "observationRevision": observation.revision,
        "actionResults": observation.action_results,
        "nativeState": observation.native_state,
        "imagePath": observation.output_path,
        "imageWidth": observation.image_width,
        "imageHeight": observation.image_height,
        "coordinateUnits": observation.image_width.zip(observation.image_height).map(|_| "originalImagePixels"),
    })).with_content(vec![serde_json::json!({"type":"image", "mimeType":"image/png", "data":encoded})]))
}

pub(super) fn capture_preview_evidence_for_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    source_turn_id: &sdable_core::session::TurnId,
    target: &control_plane::preview_target::PreviewControlTarget,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let state = app.state::<RegistryState>();
    state
        .runtime
        .with_instance_operation(&target.instance(), || {
            capture_preview_evidence_for_agent_inner(
                app,
                project_id,
                change_id,
                source_turn_id,
                target,
                arguments,
            )
        })
}

fn capture_preview_evidence_for_agent_inner(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    source_turn_id: &sdable_core::session::TurnId,
    target: &control_plane::preview_target::PreviewControlTarget,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    use base64::Engine;
    let rationale = arguments
        .get("evidenceRationale")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| agents::tool_rejection("evidenceRationale is required"))?
        .to_string();
    let requirement_keys = arguments
        .get("requirementKeys")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| agents::tool_rejection("requirementKeys is required"))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| agents::tool_rejection("requirementKeys must contain strings"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if requirement_keys.is_empty() {
        return Err(agents::tool_rejection(
            "at least one Requirement is required",
        ));
    }
    let state = app.state::<RegistryState>();
    let change = state.change.authority.read_owned(project_id, |authority| {
        authority
            .change(project_id, change_id)
            .map_err(ErrorInput::from)
    })?;
    for key in &requirement_keys {
        if !change
            .requirements
            .iter()
            .any(|requirement| requirement.id.as_str() == key)
        {
            return Err(agents::tool_rejection(format!(
                "Requirement does not belong to Change: {key}"
            )));
        }
    }
    let (runtime, binding) = bound_preview_for_agent(&state, project_id, change_id, target)?;
    let attempt_id = binding.attempt_id.clone();
    let service = basis_service(&runtime, &binding)?;
    let node = preview_provider_node(&state)?;
    let captured = super::capture_files::create_registered(
        &state,
        target,
        &binding,
        super::capture_files::CaptureMetadata {
            source_turn_id: Some(source_turn_id.clone()),
            requirement_keys,
            evidence_rationale: Some(rationale),
        },
        |created| {
            let destination = &created.staging_path;
            let mut observation = state.project_preview_providers(project_id).map_err(sdable_core::error::ErrorInput::message)?.computer_blocking(
                &binding, &service, &node,
                serde_json::json!({ "action": if target.is_native() { "screenshot" } else { "capture" }, "controlLease":target.lease_id(), "includeWindowState": arguments.get("includeWindowState").and_then(serde_json::Value::as_bool).unwrap_or(false) }),
            )?;
            #[cfg(windows)]
            created.write_pending(&std::fs::read(&observation.output_path)?)?;
            #[cfg(not(windows))]
            std::fs::copy(&observation.output_path, destination).map_err(ErrorInput::from)?;
            observation.output_path = destination.to_owned();
            Ok(observation)
        },
    );
    let capture = match captured {
        Ok(capture) => capture,
        Err(error) => return agents::continue_on_git_change::<serde_json::Value>(
            Err(error),
            "Git material changed. Read the current material and capture again once it is stable.",
        ),
    };
    let encoded = base64::engine::general_purpose::STANDARD
        .encode(std::fs::read(&capture.file_path).map_err(ErrorInput::from)?);
    let _ = app.emit(
        "sdable-preview-computer-observation",
        serde_json::json!({
            "projectId": project_id, "attemptId": attempt_id,
            "serviceId": binding.service_id, "revision": capture.observation_revision,
            "image": format!("data:image/png;base64,{encoded}")
        }),
    );
    let result = serde_json::to_value(capture).map_err(ErrorInput::from)?;
    emit_preview_projection_invalidation(&state, project_id);
    Ok(
        agents::ToolOutcome::success("Capture created", result).with_content(vec![
            serde_json::json!({"type":"image", "mimeType":"image/png", "data":encoded}),
        ]),
    )
}

pub(super) fn browser_tool_for_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    target: &control_plane::preview_target::PreviewControlTarget,
    name: &str,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let state = app.state::<RegistryState>();
    state
        .runtime
        .with_instance_operation(&target.instance(), || {
            let (runtime, binding) =
                bound_preview_for_agent(&state, project_id, change_id, target)?;
            let service = basis_service(&runtime, &binding)?;
            let node = preview_provider_node(&state)?;
            let result = state
                .project_preview_providers(project_id)
                .map_err(sdable_core::error::ErrorInput::message)?
                .browser_request(
                    &binding,
                    &service,
                    &node,
                    serde_json::json!({"kind":"tool", "name":name, "arguments":arguments}),
                )?;
            bound_preview_for_agent(&state, project_id, change_id, target)?;
            upstream_tool_outcome(result, name, |error| {
                crate::control_plane::task_supervisor::report_retained(app, error)
            })
        })
}

pub(super) fn native_tool_for_agent(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    target: &control_plane::preview_target::PreviewControlTarget,
    name: &str,
    arguments: serde_json::Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let state = app.state::<RegistryState>();
    state.runtime.with_instance_operation(&target.instance(), || {
        let (runtime, binding) = bound_preview_for_agent(&state, project_id, change_id, target)?;
        let service = basis_service(&runtime, &binding)?;
        let result = state.project_preview_providers(project_id).map_err(sdable_core::error::ErrorInput::message)?.native_request_blocking(&binding, &service, &preview_provider_node(&state)?,
            serde_json::json!({"name":name,"arguments":arguments,"controlLease":target.lease_id()}))?;
        bound_preview_for_agent(&state, project_id, change_id, target)?;
        upstream_tool_outcome(result, name, |error| crate::control_plane::task_supervisor::report_retained(app, error))
    })
}

fn upstream_tool_outcome(
    result: serde_json::Value,
    name: &str,
    report: impl FnOnce(sdable_core::error::ScopedError) -> sdable_core::error::ScopedError,
) -> Result<agents::ToolOutcome, ErrorInput> {
    let mut outcome = agents::ToolOutcome::from_mcp(result.clone())?;
    if outcome.is_error {
        let detail = result["content"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|item| item.get("text").and_then(serde_json::Value::as_str))
            .unwrap_or("Upstream returned an unclassified execution failure");
        let detail: String = detail.chars().take(512).collect();
        let mut error = crate::response::runtime_failure(
            sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
            &format!("{name}: {detail}"),
            &result["structuredContent"],
        );
        error.context["toolName"] = serde_json::json!(name);
        let error = report(error);
        let mut diagnostic = error.diagnostic_data();
        diagnostic["code"] = serde_json::json!(error.code.get());
        outcome.message = format!("Upstream {name} execution failed: {detail}");
        outcome.data = Some(serde_json::json!({"upstream":outcome.data,"error":diagnostic}));
    }
    Ok(outcome)
}

#[cfg(test)]
mod outcome_tests {
    use super::*;
    #[test]
    fn upstream_failure_reports_same_identity_without_changing_attachments_or_business_data() {
        let upstream = serde_json::json!({"errorId":"original-upstream","error":"business field","upstream":"business field"});
        let content = serde_json::json!([
            {"type":"text","text":"execution failed","annotations":{"audience":["assistant"]}},
            {"type":"image","mimeType":"image/png","data":"AQID"}
        ]);
        let recorded = std::cell::RefCell::new(None);
        let outcome = upstream_tool_outcome(serde_json::json!({"isError":true,"content":content,"structuredContent":upstream,"_meta":{"trace":42}}), "native", |error| {
            *recorded.borrow_mut() = Some(error.error_id().unwrap().to_owned()); error
        }).unwrap();
        assert!(outcome.is_error);
        assert_eq!(
            outcome.content,
            Some(serde_json::from_value(content).unwrap())
        );
        assert_eq!(outcome.meta, Some(serde_json::json!({"trace":42})));
        let data = outcome.data.unwrap();
        assert_eq!(data["upstream"], upstream);
        assert_eq!(
            data["error"]["errorId"],
            recorded.borrow().as_deref().unwrap()
        );
        assert!(!data.to_string().contains("AQID"));
    }
}
