
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::fs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SetupGuidePreferences {
    #[serde(default)]
    pub setup_guide_completed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PreferenceStore {
    #[serde(default)]
    setup_guide: SetupGuidePreferences,
}

impl PreferenceStore {
    pub fn storage_identity() -> crate::configuration_storage::ConfigurationIdentity {
        crate::configuration_storage::ConfigurationIdentity::application("app.preferences")
    }

    pub fn validate_storage(&self) -> Result<(), String> {
        Ok(())
    }

    pub fn setup_guide(&self) -> SetupGuidePreferences {
        self.setup_guide.clone()
    }

    pub fn set_setup_guide_completed_global(&mut self, completed: bool) -> SetupGuidePreferences {
        self.setup_guide.setup_guide_completed = completed;
        self.setup_guide.clone()
    }
}

#[cfg(test)]
mod tests;
