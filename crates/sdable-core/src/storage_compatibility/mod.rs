use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreparationPhase {
    Inspect,
    Resume,
    Backup,
    Convert,
    Verify,
    Publish,
    Open,
    Restored,
}
mod manifest;
mod preparation;
mod project;
pub(crate) mod project_current;
mod space;
pub use manifest::*;
pub use preparation::{prepare_project, project_preparation_error};
pub use project::*;
pub use space::preflight_storage_space;
