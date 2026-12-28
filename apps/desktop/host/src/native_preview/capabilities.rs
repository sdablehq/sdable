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

#[cfg(windows)]
pub(crate) fn tools() -> Vec<NativeTool> {
    super::windows_contract::window_tools()
}

#[cfg(not(windows))]
pub(crate) fn tools() -> Vec<NativeTool> {
    serde_json::from_str(include_str!(
        "../../../../../packages/preview-contracts/src/native-tools.json"
    ))
    .expect("pinned Cua tool catalog")
}

/// Windows exposes the keeper receipt as the supervisor's start identity.
/// The window API always needs the process creation timestamp, including
/// when the application itself is the supervisor. Keep both identities.
#[cfg(windows)]
pub(crate) fn bind_active_window(
    mut scope: Value,
    owner: &crate::resource_owner::ResourceScope,
) -> Result<Value, ErrorInput> {
    let ticket = owner.ticket();
    crate::resource_owner::validate_active(owner)?;
    let job = crate::resource_owner::active_job(&ticket)?;
    let identity = crate::resource_owner::observe(&ticket)?
        .process
        .ok_or("Missing Windows supervisor")?;
    if scope["supervisorStartedAt"] != identity.supervisor_started_at
        || scope["supervisorPid"] != identity.supervisor_pid
        || job.leader() != identity.supervisor_pid
    {
        return Err("Windows Preview supervisor generation changed".into());
    }
    let pid = scope["pid"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("Missing Windows target")?;
    let (birth, path) = job.member_image(pid)?;
    if Path::new(
        scope["executablePath"]
            .as_str()
            .ok_or("Missing Windows executable")?,
    )
    .canonicalize()?
        != path.canonicalize()?
    {
        return Err("Windows target image changed".into());
    }
    if pid == identity.supervisor_pid && scope["startedAt"] == identity.supervisor_started_at {
        scope["startedAt"] = json!(birth.to_string());
    }
    job.member_image(job.leader())?;
    bind_window(scope, &job)
}

#[cfg(windows)]
pub(crate) fn bind_window(
    mut scope: Value,
    job: &process_supervisor::Group,
) -> Result<Value, ErrorInput> {
    let pid = scope["pid"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 1)
        .ok_or("Missing Windows process identity")?;
    let started = scope["startedAt"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or("Missing Windows process creation time")?;
    scope["windowId"] = json!(job.sole_input_window(pid, started)?);
    Ok(scope)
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
    #[cfg(windows)]
    {
        // Grants in CUA 0.28.2 are additive. An application-wide entry
        // would authorize other processes running the same executable.
        let target = super::indicator::WindowTarget::new(&scope["windowId"], &scope["pid"])?;
        let mut names = vec!["health_report".to_owned()];
        names.extend(tools().into_iter().map(|tool| tool.name));
        names.push("end_session".into());
        return Ok(json!({
            "version":3, "expires_after":"2m", "idle_timeout":"1m",
            "allow":{"tools":names},
            "resources":{
                "desktop":{"windows":[{"pid":target.pid,"window_id":target.window_id}],"display":false},
                "files":{"write":[{"dir":output,"recursive":false}]}
            }
        }));
    }
    #[cfg(not(windows))]
    {
        let mut names: Vec<String> = tools().into_iter().map(|tool| tool.name).collect();
        names.push("health_report".into());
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
}

#[cfg(windows)]
pub(super) fn capture_manifest(scope: &Value, output: &Path) -> Result<Value, ErrorInput> {
    let mut policy = manifest(scope, output)?;
    policy["allow"]["tools"] = json!(["health_report", "get_window_state", "end_session"]);
    Ok(policy)
}

#[cfg(test)]
mod tests;
