use super::*;

impl RuntimeStore {
    pub fn register_capture(
        &mut self,
        capture: RegisteredPreviewCapture,
    ) -> Result<(), RuntimeStoreError> {
        if capture.capture.id.is_empty() {
            return Err(RuntimeStoreError::InvalidService(
                "Capture identity is empty".into(),
            ));
        }
        if self.captures.contains_key(&capture.capture.id) {
            return Err(RuntimeStoreError::InvalidService(
                "Capture identity is already registered".into(),
            ));
        }
        self.captures.insert(capture.capture.id.clone(), capture);
        Ok(())
    }
    pub fn capture(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
        id: &str,
    ) -> Option<RegisteredPreviewCapture> {
        self.captures
            .get(id)
            .filter(|c| &c.project_id == project && &c.attempt_id == attempt)
            .cloned()
    }
    pub fn captures_for_attempt(
        &self,
        project: &ProjectId,
        attempt: &AttemptId,
    ) -> Vec<RegisteredPreviewCapture> {
        self.captures
            .values()
            .filter(|c| &c.project_id == project && &c.attempt_id == attempt)
            .cloned()
            .collect()
    }
    pub fn captures_for_change(
        &self,
        project: &ProjectId,
        change: &crate::authority::ChangeId,
    ) -> Vec<RegisteredPreviewCapture> {
        self.captures
            .values()
            .filter(|capture| &capture.project_id == project && &capture.change_id == change)
            .cloned()
            .collect()
    }

    pub fn captures_for_project(&self, project: &ProjectId) -> Vec<RegisteredPreviewCapture> {
        self.captures
            .values()
            .filter(|c| &c.project_id == project)
            .cloned()
            .collect()
    }
    pub fn remove_capture(&mut self, project: &ProjectId, attempt: &AttemptId, id: &str) {
        if self.capture(project, attempt, id).is_some() {
            self.captures.remove(id);
        }
    }
    pub fn remove_captures_for_attempt(&mut self, project: &ProjectId, attempt: &AttemptId) {
        self.captures
            .retain(|_, c| &c.project_id != project || &c.attempt_id != attempt);
    }
    pub(super) fn validate_capture_registry(&self, project: &ProjectId) -> Result<(), String> {
        if self
            .captures
            .iter()
            .any(|(id, c)| id.is_empty() || id != &c.capture.id || &c.project_id != project)
        {
            return Err("Capture registry identity or Project scope differs".into());
        }
        Ok(())
    }
}
