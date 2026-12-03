use super::*;
use crate::runtime::RegisteredPreviewCapture;

impl ActionExecution {
    pub fn project_capture(&mut self, record: &RegisteredPreviewCapture) {
        if self.kind != ActionKey::PreviewCapture
            || self.status != ActionStatus::Active
            || self.project_id != record.project_id
            || self.attempt_id.as_ref() != Some(&record.attempt_id)
        {
            return;
        }
        let Some(summary) = self.result_summary.as_ref() else {
            return;
        };
        if summary.get("captureId").and_then(serde_json::Value::as_str)
            != Some(record.capture.id.as_str())
            || summary.get("serviceId").and_then(serde_json::Value::as_str)
                != Some(record.source_service_id.as_str())
        {
            return;
        }
        self.complete();
        if let Some(step) = self.steps.first_mut() {
            step.status = ActionStepStatus::Completed;
            step.detail = Some(record.capture.file_path.to_string_lossy().into_owned());
        }
        self.result_summary = Some(serde_json::json!({"captureId":record.capture.id,
            "attemptId":record.attempt_id,"serviceId":record.source_service_id,"path":record.capture.file_path}));
    }
}
