use super::*;
use crate::resource_owner::{self, CloseMode, ResourceContext, ResourcePhase, ResourceScope};
use sdable_core::runtime_instance::{RuntimeInstanceId, RuntimeTarget, scoped_run_id};

fn run_generation(binding: &AttemptServiceBinding) -> Option<&str> {
    let attempt = binding.attempt_id.as_str();
    attempt.starts_with("test:").then_some(attempt)
}

pub(crate) fn runtime_instance(binding: &AttemptServiceBinding) -> RuntimeInstanceId {
    RuntimeInstanceId {
        project_id: binding.project_id.as_str().into(),
        work_id: binding.attempt_id.as_str().into(),
        version: binding.runtime_basis_digest.clone(),
        entry: binding.service_id.as_str().into(),
        run_id: scoped_run_id(binding.attempt_id.as_str(), binding.service_id.as_str()),
        generation: ResourceScope::generation_for(
            binding.runtime_revision,
            binding.orchestration_directory.as_deref(),
            run_generation(binding),
        ),
    }
}

pub(crate) fn runtime_target(binding: &AttemptServiceBinding) -> Result<RuntimeTarget, ErrorInput> {
    let preview = binding
        .preview
        .as_ref()
        .ok_or("Preview service is not ready")?;
    let surface_id = match preview.kind {
        sdable_core::runtime::AttemptPreviewStateKind::Web => binding.runtime_instance_name.clone(),
        sdable_core::runtime::AttemptPreviewStateKind::Tauri => preview
            .native_surface_ref
            .clone()
            .ok_or("Preview native surface is unknown")?,
    };
    if surface_id.trim().is_empty() {
        return Err("Preview surface is unknown".into());
    }
    Ok(RuntimeTarget {
        instance: runtime_instance(binding),
        presentation: preview.presentation,
        surface_id,
        endpoint: binding.endpoint.clone(),
    })
}

pub(crate) fn scope(root: &Path, binding: &AttemptServiceBinding) -> ResourceScope {
    let instance = runtime_instance(binding);
    let directory = root
        .join("attempts")
        .join(native_filesystem::run_component(&instance.run_id));
    ResourceScope {
        record_path: directory.join("resource-owner.json"),
        run_directory: directory,
        workspace: binding.worktree_path.clone(),
        project_id: instance.project_id,
        attempt_id: instance.work_id,
        service_id: instance.entry,
        runtime_revision: binding.runtime_revision,
        orchestration_directory: binding.orchestration_directory.clone(),
        run_generation: run_generation(binding).map(str::to_owned),
    }
}

pub(super) fn context(
    root: &Path,
    binding: &AttemptServiceBinding,
    start: bool,
) -> Result<ResourceContext, ErrorInput> {
    let scope = scope(root, binding);
    let ticket = if start {
        resource_owner::prepare(scope)?
    } else {
        resource_owner::ticket_for_scope(&scope)?
    };
    resource_owner::observe(&ticket)?;
    Ok(ResourceContext {
        resource_host_path: std::env::current_exe().map_err(ErrorInput::from)?,
        resource_ticket: ticket,
    })
}

pub(crate) fn close(
    root: &Path,
    binding: &AttemptServiceBinding,
    force: bool,
) -> Result<bool, ErrorInput> {
    close_scope_resources(&scope(root, binding), force)
}

pub(crate) fn close_scope_resources(
    scope: &ResourceScope,
    force: bool,
) -> Result<bool, ErrorInput> {
    let directory = &scope.run_directory;
    if resource_owner::inspect(&directory)?.is_none() {
        if !directory.join("service.json").exists()
            && !directory.join("process.json").exists()
            && !directory.join("resource-owners").exists()
        {
            resource_owner::cleanup_unpublished_scope(scope)?;
            return Ok(true);
        }
        return Err(
            "Preview resource ownership requires storage preparation; the original run is retained"
                .into(),
        );
    }
    resource_owner::stop(
        &resource_owner::ticket_for_scope(scope)?,
        if force {
            CloseMode::Explicit
        } else {
            CloseMode::Normal
        },
    )
}

pub(crate) fn unavailable_projection(
    root: &Path,
    binding: &AttemptServiceBinding,
    error: ErrorInput,
) -> Result<Value, ErrorInput> {
    let view = resource_owner::observe(&resource_owner::ticket_for_scope(&scope(root, binding))?)?;
    let state = match view.phase {
        ResourcePhase::Stopped => "stopped",
        ResourcePhase::Prepared => "starting",
        ResourcePhase::Spawned if view.members.is_empty() => "stopping",
        ResourcePhase::Spawned => match binding.state {
            sdable_core::runtime::ServiceRuntimeState::Ready => "ready",
            sdable_core::runtime::ServiceRuntimeState::Stopping => "stopping",
            _ => "starting",
        },
    };
    Ok(json!({"state": state, "endpoint": binding.endpoint,
        "nativeSurfaceRef": binding.resource_ref, "observations": binding.observations,
        "materialError": error.as_error().to_string(),
        "materialDiagnostic": crate::response::diagnostic("previewIntegrationProtocol", error),
        "resourceState": view, "bundleAvailable": false}))
}
