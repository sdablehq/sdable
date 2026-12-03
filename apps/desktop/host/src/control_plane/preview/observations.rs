use super::*;
use crate::control_plane::resource_access::ResourceUse;

impl PreviewController {
    pub(crate) fn observe_resources(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
    ) -> Result<Option<ResourceUse>, ErrorInput> {
        self.resource_access
            .try_use(&(project.clone(), attempt.clone()))
    }

    pub(crate) fn retire_resources<T>(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
        retire: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.resource_access
            .exclusive(&(project.clone(), attempt.clone()), retire)
    }

    pub(crate) fn viewer_observable(
        &self,
        instance: &ServiceRuntimeRef,
        lease: &str,
    ) -> Result<bool, ErrorInput> {
        let lifecycle = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if lifecycle.contains(&instance.attempt_id) {
            return Ok(false);
        }
        let activities = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        Ok(activities
            .get(instance)
            .is_some_and(|activity| activity.viewers.contains(lease)))
    }
}
