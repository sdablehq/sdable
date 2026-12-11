use crate::agents::{AgentConfiguration, intents::AgentIntentConfiguration};
use sdable_core::{
    ProjectRegistry, error::ErrorInput, node_runtime::NodeRuntimeConfiguration,
    preferences::PreferenceStore, principle::PrincipleStore,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ApplicationStore {
    Projects,
    Preferences,
    NodeRuntime,
    Principles,
    Agents,
    AgentIntents,
    PreviewFoundations,
}

impl ApplicationStore {
    pub(crate) const ALL: [Self; 7] = [
        Self::Projects,
        Self::Preferences,
        Self::NodeRuntime,
        Self::Principles,
        Self::Agents,
        Self::AgentIntents,
        Self::PreviewFoundations,
    ];
    pub(crate) fn path(self, root: &Path) -> PathBuf {
        root.join(match self {
            Self::Projects => "projects.json",
            Self::Preferences => "preferences.json",
            Self::NodeRuntime => "node-runtime.json",
            Self::Principles => "global-principles.json",
            Self::Agents => "agents.json",
            Self::AgentIntents => "agent-intents.json",
            Self::PreviewFoundations => "preview-runtime/bundles/runtime-foundations.json",
        })
    }
    fn kind(self) -> &'static str {
        match self {
            Self::Projects => "app.projects",
            Self::Preferences => "app.preferences",
            Self::NodeRuntime => "app.node-runtime",
            Self::Principles => "app.principles",
            Self::Agents => "app.agents",
            Self::AgentIntents => "app.agent-intents",
            Self::PreviewFoundations => "app.preview-foundations",
        }
    }
    pub(crate) fn current_identity(
        self,
    ) -> sdable_core::configuration_storage::ConfigurationIdentity {
        sdable_core::configuration_storage::ConfigurationIdentity::application(self.kind())
    }
    pub(crate) fn validate_current(self, data: &Value) -> Result<(), ErrorInput> {
        match self {
            Self::Projects => validate(data, ProjectRegistry::validate_storage),
            Self::Preferences => validate(data, PreferenceStore::validate_storage),
            Self::NodeRuntime => validate::<NodeRuntimeConfiguration>(data, |_| Ok(())),
            Self::Principles => validate(data, PrincipleStore::validate_application_storage),
            Self::Agents => validate_retiring(
                data,
                AgentConfiguration::validate_storage,
                AgentConfiguration::RETIRED_STORAGE_FIELDS,
            ),
            Self::AgentIntents => validate(data, AgentIntentConfiguration::validate_storage),
            Self::PreviewFoundations => {
                let _: RetiredPreviewPaths =
                    serde_json::from_value(data.clone()).map_err(ErrorInput::from)?;
                Ok(())
            }
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetiredPreviewPaths {
    #[serde(rename = "executablePaths")]
    _executable_paths: std::collections::BTreeMap<String, std::path::PathBuf>,
}

fn validate<T: Serialize + DeserializeOwned>(
    value: &Value,
    check: impl Fn(&T) -> Result<(), String>,
) -> Result<(), ErrorInput> {
    let decoded: T = serde_json::from_value(value.clone()).map_err(ErrorInput::from)?;
    if serde_json::to_value(&decoded).map_err(ErrorInput::from)? != *value {
        return Err(ErrorInput::from(
            "Storage contains missing, unknown, or implicitly normalized fields",
        ));
    }
    check(&decoded).map_err(ErrorInput::message)
}

fn validate_retiring<T: Serialize + DeserializeOwned>(
    value: &Value,
    check: impl Fn(&T) -> Result<(), String>,
    retired_fields: &[&str],
) -> Result<(), ErrorInput> {
    let mut value = value.clone();
    if let Some(object) = value.as_object_mut() {
        for field in retired_fields {
            object.remove(*field);
        }
    }
    validate(&value, check)
}
