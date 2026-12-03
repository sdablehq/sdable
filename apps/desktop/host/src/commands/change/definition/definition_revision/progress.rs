use super::*;
use tauri::Emitter;

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Stage {
    Checking,
    Saving,
}

pub(super) fn publish(state: &RegistryState, project: &ProjectId, command: &CommandId, stage: Stage) {
    let _ = state.app_handle.emit(
        "sdable-definition-revision-progress",
        serde_json::json!({"projectId":project, "requestId":command, "stage":stage}),
    );
}
