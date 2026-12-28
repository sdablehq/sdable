use sdable_core::error::ErrorInput;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}
impl NativeTool {
    pub(crate) fn agent_schema(&self) -> Value {
        let mut schema = self.input_schema.clone();
        if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
            required.retain(|field| field != "pid");
        }
        schema
    }
}

pub(crate) fn tools() -> Vec<NativeTool> {
    serde_json::from_str(include_str!("../../../../../packages/preview-contracts/src/native-tools.json"))
        .expect("pinned Cua tool catalog")
}

pub(crate) fn manifest(scope: &Value, output: &Path) -> Result<Value, ErrorInput> {
    let executable = scope["executablePath"]
        .as_str()
        .ok_or("Missing native executable")?;
    if !Path::new(executable).is_absolute()
        || scope["pid"].as_u64().is_none_or(|pid| pid <= 1)
        || ["startedAt", "supervisorStartedAt"]
            .iter()
            .any(|key| scope[key].as_str().is_none_or(str::is_empty))
    {
        return Err("Invalid native process generation".into());
    }
    let output = output.canonicalize().map_err(ErrorInput::from)?;
    let mut names: Vec<String> = tools().into_iter().map(|tool| tool.name).collect();
    names.push("health_report".into());
    // Required by the pinned Windows SDK when the Worker disconnects.
    // This is a lifecycle call, never an agent tool.
    #[cfg(windows)]
    names.push("end_session".into());
    Ok(json!({
        "version":3, "expires_after":"8h", "idle_timeout":"30m",
        "allow":{"tools":names},
        "resources":{
            "apps":[{"executable":executable,"windows":"all","launch":false}],
            "desktop":{"applications":[scope["pid"]],"display":false},
            "files":{"write":[{"dir":output,"recursive":false}]}
        }
    }))
}

#[cfg(test)]
mod tests;
