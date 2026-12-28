use crate::service_bundle::runtime_target;
use sdable_core::error::ErrorInput;
use sdable_core::{
    authority::AttemptId,
    runtime::ServiceRuntimeRef,
    runtime::{AttemptServiceBinding, ServiceRuntimeState},
};

#[derive(Clone)]
pub(crate) struct PreviewControlTarget {
    binding: AttemptServiceBinding,
    pub(super) lease_id: String,
}

impl PreviewControlTarget {
    pub(crate) fn project_id(&self) -> &sdable_core::ProjectId {
        &self.binding.project_id
    }
    pub(super) fn new(binding: AttemptServiceBinding, lease_id: String) -> Self {
        Self { binding, lease_id }
    }

    pub(crate) fn is_native(&self) -> bool {
        self.binding.preview.as_ref().is_some_and(|preview| {
            preview.kind == sdable_core::runtime::AttemptPreviewStateKind::Tauri
        })
    }

    pub(crate) fn lease_id(&self) -> &str {
        &self.lease_id
    }

    pub(crate) fn instance(&self) -> ServiceRuntimeRef {
        ServiceRuntimeRef::new(
            self.binding.attempt_id.clone(),
            self.binding.service_id.clone(),
        )
    }

    pub(crate) fn validate(
        &self,
        active_attempt: &AttemptId,
        current: &AttemptServiceBinding,
    ) -> Result<(), ErrorInput> {
        Self::validate_binding(&self.binding, active_attempt, current)
    }

    pub(crate) fn validate_binding(
        bound: &AttemptServiceBinding,
        active_attempt: &AttemptId,
        current: &AttemptServiceBinding,
    ) -> Result<(), ErrorInput> {
        if active_attempt != &bound.attempt_id
            || current.change_id != bound.change_id
            || current.resource_ref != bound.resource_ref
            || current.worktree_path != bound.worktree_path
            || current.orchestration_directory != bound.orchestration_directory
            || current.runtime_instance_name != bound.runtime_instance_name
            || current
                .preview
                .as_ref()
                .map(|p| (&p.kind, &p.native_surface_ref, &p.endpoint))
                != bound
                    .preview
                    .as_ref()
                    .map(|p| (&p.kind, &p.native_surface_ref, &p.endpoint))
        {
            return Err(
                "Preview binding is stale; reconnect before operating the new runtime".into(),
            );
        }
        if current.state != ServiceRuntimeState::Ready {
            return Err("Preview service is not ready".into());
        }
        runtime_target(bound)?
            .validate_current(&runtime_target(current)?)
            .map_err(ErrorInput::from)
    }
}

#[cfg(test)]
mod tests;
