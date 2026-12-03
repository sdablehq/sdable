use crate::{authority::AttemptId, runtime::ServiceId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceRuntimeRef {
    pub attempt_id: AttemptId,
    pub service_id: ServiceId,
}

impl ServiceRuntimeRef {
    pub fn new(attempt_id: AttemptId, service_id: ServiceId) -> Self {
        Self {
            attempt_id,
            service_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuntimePresentationKind {
    EmbeddedWeb,
    NativeWindow,
    DeviceSurface,
}

impl Default for RuntimePresentationKind {
    fn default() -> Self {
        Self::EmbeddedWeb
    }
}
