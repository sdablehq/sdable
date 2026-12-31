use serde::{Deserialize, Serialize};

pub fn scoped_run_id(work: &str, entry: &str) -> String {
    format!("{work}::{entry}")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeInstanceId {
    pub project_id: String,
    pub work_id: String,
    pub version: String,
    pub entry: String,
    pub run_id: String,
    pub generation: String,
}

impl RuntimeInstanceId {
    pub fn validate(&self) -> Result<(), &'static str> {
        if [
            &self.project_id,
            &self.work_id,
            &self.version,
            &self.entry,
            &self.run_id,
            &self.generation,
        ]
        .iter()
        .any(|value| value.trim().is_empty())
        {
            return Err("Incomplete Preview runtime identity");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeTarget {
    pub instance: RuntimeInstanceId,
    pub presentation: RuntimePresentationKind,
    pub surface_id: String,
    pub endpoint: Option<String>,
}

impl RuntimeTarget {
    pub fn validate_current(&self, current: &Self) -> Result<(), &'static str> {
        self.instance.validate()?;
        if self.surface_id.trim().is_empty() || self != current {
            return Err("Preview binding is stale; reconnect before operating the new runtime");
        }
        Ok(())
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
