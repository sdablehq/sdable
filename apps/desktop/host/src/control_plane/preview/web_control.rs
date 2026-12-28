use super::*;
use sdable_core::session::{SessionId, TurnId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewAgentOwner {
    pub session_id: SessionId,
    pub turn_id: TurnId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewTakeover {
    pub lease_id: String,
    pub owner: PreviewAgentOwner,
}

impl PreviewCaptureLease {
    pub(crate) fn assign_agent(&self, owner: PreviewAgentOwner) -> Result<(), ErrorInput> {
        let mut activities = self
            .controller
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        let activity = activities
            .get_mut(&self.instance_ref())
            .ok_or("Preview control lease has ended")?;
        if activity
            .automation
            .as_ref()
            .is_none_or(|(id, _)| id != &self.lease_id)
        {
            return Err("Preview control lease has ended".into());
        }
        activity.agent_owner = Some(owner);
        Ok(())
    }
}

impl PreviewController {
    pub(crate) fn validate_viewer(
        &self,
        instance: &ServiceRuntimeRef,
        lease_id: &str,
        input: bool,
    ) -> Result<(), ErrorInput> {
        let lifecycle = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if lifecycle.contains(&instance.attempt_id) {
            return Err("Preview lifecycle operation is in progress".into());
        }
        let activities = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        let activity = activities
            .get(instance)
            .filter(|activity| activity.viewers.contains(lease_id))
            .ok_or("Preview view lease has ended; reconnect the display")?;
        if input && (activity.automation.is_some() || activity.takeover.is_some()) {
            return Err(
                "Preview automation owns input; take over and wait for control release".into(),
            );
        }
        Ok(())
    }

    pub(crate) fn request_takeover(
        &self,
        instance: &ServiceRuntimeRef,
        viewer: &str,
    ) -> Result<Option<PreviewTakeover>, ErrorInput> {
        self.validate_viewer(instance, viewer, false)?;
        let mut activities = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        let activity = activities
            .get_mut(instance)
            .ok_or("Preview view lease has ended")?;
        if !activity.viewers.contains(viewer) {
            return Err("Preview view lease has ended".into());
        }
        if let Some(request) = &activity.takeover {
            return Ok(Some(request.clone()));
        }
        let Some((lease_id, _)) = &activity.automation else {
            return Ok(None);
        };
        let owner = activity
            .agent_owner
            .clone()
            .ok_or("Preview Capture is in progress; retry after it completes")?;
        let request = PreviewTakeover {
            lease_id: lease_id.clone(),
            owner,
        };
        activity.takeover = Some(request.clone());
        Ok(Some(request))
    }

    pub(crate) fn finish_takeover(
        &self,
        instance: &ServiceRuntimeRef,
        request: &PreviewTakeover,
    ) -> Result<bool, ErrorInput> {
        let mut activities = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        let activity = activities
            .get_mut(instance)
            .ok_or("Preview takeover disappeared")?;
        if activity.takeover.as_ref() != Some(request) {
            return Err("Preview takeover target changed".into());
        }
        if activity.automation.is_some() || !activity.native_releases.is_empty() {
            return Ok(false);
        }
        activity.takeover = None;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
