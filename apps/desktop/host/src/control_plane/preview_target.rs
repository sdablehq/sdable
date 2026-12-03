use sdable_core::error::ErrorInput;
use sdable_core::{
    authority::AttemptId,
    runtime::{AttemptServiceBinding, ServiceRuntimeState},
    runtime_instance::ServiceRuntimeRef,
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
        let bound = &self.binding;
        if active_attempt != &bound.attempt_id
            || current.project_id != bound.project_id
            || current.change_id != bound.change_id
            || current.attempt_id != bound.attempt_id
            || current.service_id != bound.service_id
            || current.runtime_revision != bound.runtime_revision
            || current.runtime_basis_digest != bound.runtime_basis_digest
            || current.resource_ref != bound.resource_ref
            || current.endpoint != bound.endpoint
            || current.worktree_path != bound.worktree_path
            || current.runtime_instance_name != bound.runtime_instance_name
            || current
                .preview
                .as_ref()
                .map(|p| (&p.kind, &p.native_surface_ref))
                != bound
                    .preview
                    .as_ref()
                    .map(|p| (&p.kind, &p.native_surface_ref))
        {
            return Err(
                "Preview binding is stale; reconnect before operating the new runtime".into(),
            );
        }
        if current.state != ServiceRuntimeState::Ready || current.preview.is_none() {
            return Err("Preview service is not ready".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
