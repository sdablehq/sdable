use crate::{
    runtime::{ServiceId, ServiceRuntimeState},
    runtime_instance::RuntimePresentationKind,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewPreviewAvailability {
    Available,
    Unavailable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPreviewService {
    pub service_id: ServiceId,
    pub name: String,
    pub presentation: Option<RuntimePresentationKind>,
    pub state: Option<ServiceRuntimeState>,
    pub availability: ReviewPreviewAvailability,
    pub error: Option<String>,
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPreviewConfiguredService {
    pub service_id: ServiceId,
    pub name: String,
    pub presentation: Option<RuntimePresentationKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewPreviewSelectionSource {
    Resolved,
    Frozen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPreviewSelection {
    pub source: ReviewPreviewSelectionSource,
    pub selected_service_ids: Vec<ServiceId>,
    pub effective_services: Vec<ReviewPreviewConfiguredService>,
    pub basis_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewPreviewContext {
    pub availability: ReviewPreviewAvailability,
    pub reason: Option<String>,
    pub diagnostic: Option<serde_json::Value>,
    pub services: Vec<ReviewPreviewService>,
    #[serde(deserialize_with = "super::present_option")]
    pub project_services: Option<Vec<ReviewPreviewConfiguredService>>,
    #[serde(deserialize_with = "super::present_option")]
    pub selection: Option<ReviewPreviewSelection>,
}
