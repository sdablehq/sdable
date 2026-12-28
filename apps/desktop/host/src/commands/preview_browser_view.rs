use super::*;
use sdable_core::{
    error::ErrorInput,
    runtime::ServiceRuntimeRef,
    runtime::{AttemptServiceBinding, RuntimeStore},
    runtime_instance::RuntimePresentationKind,
};
use serde_json::Value;
use std::time::{Duration, Instant};
use tauri::ipc::{Channel, InvokeResponseBody};

fn binding_for_view(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    service_id: &str,
) -> Result<(RuntimeStore, AttemptServiceBinding, ServiceRuntimeRef), ErrorInput> {
    binding_for_presentation(
        state,
        project_id,
        attempt_id,
        service_id,
        RuntimePresentationKind::EmbeddedWeb,
    )
}

fn binding_for_presentation(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    service_id: &str,
    presentation: RuntimePresentationKind,
) -> Result<(RuntimeStore, AttemptServiceBinding, ServiceRuntimeRef), ErrorInput> {
    runtime_attempt(state, project_id, attempt_id)?;
    let runtime = state.runtime.snapshot(project_id)?;
    let binding = resolve_preview_binding(&runtime, attempt_id, Some(service_id))?;
    if binding.project_id != *project_id
        || binding.state != sdable_core::runtime::ServiceRuntimeState::Ready
        || binding
            .preview
            .as_ref()
            .is_none_or(|preview| preview.presentation != presentation)
    {
        return Err("Preview is not ready for the requested presentation".into());
    }
    let instance = ServiceRuntimeRef::new(attempt_id.clone(), binding.service_id.clone());
    Ok((runtime, binding, instance))
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn open_preview_browser(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: String,
    lease_id: String,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("previewIntegrationProtocol", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let (runtime, binding, instance) =
                binding_for_view(&state, &project, &attempt, &service_id)?;
            state.runtime.validate_viewer(&instance, &lease_id, false)?;
            let providers = state
                .project_preview_providers(&project)
                .map_err(sdable_core::error::ErrorInput::message)?;
            if let Ok(Some(view)) = providers.browser_view(&binding) {
                state.runtime.validate_viewer(&instance, &lease_id, false)?;
                return Ok(view);
            }
            state.runtime.with_instance_operation(&instance, || {
                state.runtime.validate_viewer(&instance, &lease_id, true)?;
                let view = providers.browser_request(
                    &binding,
                    &basis_service(&runtime, &binding)?,
                    &preview_provider_node(&state)?,
                    serde_json::json!({"kind":"view"}),
                )?;
                state.runtime.validate_viewer(&instance, &lease_id, false)?;
                Ok(view)
            })
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "open_preview_browser",
                error,
            ))
        })?
    })
}

#[tauri::command(async, root = "crate")]
pub async fn subscribe_preview_browser_view(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: String,
    lease_id: String,
    on_view: Channel<InvokeResponseBody>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("previewIntegrationProtocol", async {
        crate::control_plane::blocking::run("subscribe_preview_browser_view", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let _usage = state
                .runtime
                .observe_resources(&project, &attempt)?
                .ok_or("Preview observation is no longer available")?;
            let (_, binding, instance) = binding_for_view(&state, &project, &attempt, &service_id)?;
            state.runtime.validate_viewer(&instance, &lease_id, false)?;
            state.preview_providers.browser_workers().subscribe(
                &binding,
                instance,
                lease_id,
                Arc::downgrade(&state.runtime),
                on_view,
            )
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn settle_preview_browser_delivery(
    state: tauri::State<'_, RegistryState>,
    attempt_id: String,
    service_id: String,
    lease_id: String,
    subscription: u32,
    delivery: Option<u64>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("previewIntegrationProtocol", {
        let instance = ServiceRuntimeRef::new(
            sdable_core::authority::AttemptId::from(attempt_id),
            sdable_core::runtime::ServiceId::parse(service_id).map_err(ErrorInput::message)?,
        );
        state.preview_providers.browser_workers().settle_display(
            &instance,
            &lease_id,
            subscription,
            delivery,
        )
    })
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn send_preview_browser_input(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: String,
    lease_id: String,
    target: Value,
    input: Value,
) -> Result<Value, crate::response::CommandError> {
    crate::command_error_scope!("previewIntegrationProtocol", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let (runtime, binding, instance) =
                binding_for_view(&state, &project, &attempt, &service_id)?;
            state.runtime.with_instance_operation(&instance, || {
                state.runtime.validate_viewer(&instance, &lease_id, true)?;
                let result = state
                    .project_preview_providers(&project)
                    .map_err(sdable_core::error::ErrorInput::message)?
                    .browser_request(
                        &binding,
                        &basis_service(&runtime, &binding)?,
                        &preview_provider_node(&state)?,
                        serde_json::json!({"kind":"humanInput", "target":target,"input":input}),
                    )?;
                state.runtime.validate_viewer(&instance, &lease_id, true)?;
                Ok(result)
            })
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "send_preview_browser_input",
                error,
            ))
        })?
    })
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn takeover_preview_browser(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: String,
    lease_id: String,
    native: Option<bool>,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("previewIntegrationProtocol", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let kind = if native == Some(true) {
                RuntimePresentationKind::NativeWindow
            } else {
                RuntimePresentationKind::EmbeddedWeb
            };
            let (_, binding, instance) = binding_for_presentation(&state, &project, &attempt, &service_id, kind)?;
            // Keep the viewer and generation bound through presentation. A
            // second IPC by service ID could select a replacement instance.
            let complete = |request: Option<&control_plane::preview::PreviewTakeover>| -> Result<bool,ErrorInput> {
                state.runtime.validate_viewer(&instance, &lease_id, false)?;
                let (runtime,current,_) = binding_for_presentation(
                    &state, &project, &attempt, &service_id, kind,
                )?;
                control_plane::preview_target::PreviewControlTarget::validate_binding(
                    &binding, &attempt, &current,
                )?;
                if let Some(request)=request {
                    if !state.runtime.finish_takeover(&instance, request)? {
                        return Ok(false);
                    }
                    state.runtime.emit_activity(&app, &project, &instance);
                }
                if kind == RuntimePresentationKind::NativeWindow {
                    state.runtime.validate_viewer(&instance, &lease_id, true)?;
                    state.project_preview_providers(&project).map_err(ErrorInput::message)?
                        .present_blocking(&current,&basis_service(&runtime,&current)?,&preview_provider_node(&state)?)?;
                }
                Ok(true)
            };
            let Some(request) = state.runtime.request_takeover(&instance, &lease_id)? else {
                return state.runtime.with_instance_operation(&instance, || complete(None)).map(|_| ());
            };
            state.runtime.emit_activity(&app, &project, &instance);
            #[cfg(windows)]
            if kind == RuntimePresentationKind::NativeWindow {
                state.project_preview_providers(&project).map_err(ErrorInput::message)?
                    .interrupt_native_control(&instance, &request.lease_id);
                state.runtime.retry_failed_release(&app,&instance,&request.lease_id)?;
            }
            state.sessions.cancel_preview_turn(
                &project, &request.owner.session_id, &request.owner.turn_id,
            )?;
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                let turn_settled = state.sessions.preview_turn_settled(
                    &project, &request.owner.session_id, &request.owner.turn_id,
                )?;
                if turn_settled {
                    if state.runtime.try_with_instance_operation(&instance, || complete(Some(&request)))? == Some(true) {
                        return Ok(());
                    }
                }
                if Instant::now() >= deadline {
                    return Err("Preview takeover is still waiting for the exact Agent Turn and its operation to settle; input remains blocked; retry takeover".into());
                }
                state.sessions.wait_for_session_turn_change(Duration::from_millis(100))?;
            }
        })
        .await
        .map_err(|error| ErrorInput::from(crate::response::unwind::tauri_join_failure("takeover_preview_browser", error)))?
    })
}
