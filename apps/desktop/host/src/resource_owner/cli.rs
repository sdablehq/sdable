use super::process::{
    CloseMode, ResourceScope, ResourceTicket, observe, prepare, spawn_process, stop,
};
use sdable_core::{
    error::{ErrorInput, ErrorScope},
    session_context::OutputLocale,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read},
    path::PathBuf,
};

pub(crate) const PROTOCOL_VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    protocol_version: u32,
    action: String,
    #[serde(default)]
    ticket: Option<ResourceTicket>,
    #[serde(default)]
    scope: Option<ResourceScope>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    cwd: Option<PathBuf>,
    #[serde(default)]
    env: Option<Vec<(String, String)>>,
    #[serde(default)]
    log_path: Option<PathBuf>,
    #[serde(default)]
    force: Option<bool>,
    #[cfg(windows)]
    port: Option<u16>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Success<T: Serialize> {
    protocol_version: u32,
    result: T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    protocol_version: u32,
    error: crate::response::AppResponse,
}

pub fn run_if_requested() -> Option<i32> {
    #[cfg(windows)]
    if let Some(code) = crate::control_plane::process::watch_requested() {
        return Some(code);
    }
    if std::env::args().nth(1).as_deref() != Some("--sdable-resource-cli") {
        return None;
    }
    let result = execute();
    Some(match result {
        Ok(value) => {
            println!(
                "{}",
                serde_json::to_string(&Success {
                    protocol_version: PROTOCOL_VERSION,
                    result: value
                })
                .expect("resource success envelope")
            );
            0
        }
        Err(error) => {
            let scoped = crate::response::transport_error(
                ErrorScope::named("previewResourceManagementFailed"),
                error,
            );
            println!(
                "{}",
                serde_json::to_string(&Failure {
                    protocol_version: PROTOCOL_VERSION,
                    error: crate::response::AppResponse::failure(OutputLocale::EnUs, scoped),
                })
                .expect("resource error envelope")
            );
            1
        }
    })
}

fn execute() -> Result<serde_json::Value, ErrorInput> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(ErrorInput::from)?;
    if bytes.len() > 1024 * 1024 {
        return Err("Preview resource request is too large".into());
    }
    #[cfg(windows)]
    if let Some(result) = relay::forward(&bytes) {
        return result;
    }
    execute_bytes(&bytes)
}

#[cfg(windows)]
pub(crate) mod relay;

fn execute_bytes(bytes: &[u8]) -> Result<serde_json::Value, ErrorInput> {
    let raw: serde_json::Value = serde_json::from_slice(&bytes).map_err(ErrorInput::from)?;
    let action = raw
        .get("action")
        .and_then(serde_json::Value::as_str)
        .ok_or("Preview resource action is missing")?;
    let allowed: &[&str] = match action {
        "prepare" => &["protocolVersion", "action", "scope"],
        "spawnProcess" => &[
            "protocolVersion",
            "action",
            "ticket",
            "command",
            "cwd",
            "env",
            "logPath",
        ],
        "observe" => &["protocolVersion", "action", "ticket"],
        #[cfg(windows)]
        "listenerIdentity" | "nativeListener" => &["protocolVersion", "action", "ticket", "port"],
        "stop" => &["protocolVersion", "action", "ticket", "force"],
        _ => return Err("Unknown Preview resource action".into()),
    };
    if raw
        .as_object()
        .is_none_or(|fields| fields.keys().any(|key| !allowed.contains(&key.as_str())))
    {
        return Err("Unexpected Preview resource action field".into());
    }
    let request: Request = serde_json::from_value(raw).map_err(ErrorInput::from)?;
    if request.protocol_version != PROTOCOL_VERSION {
        return Err("Preview resource protocol mismatch".into());
    }
    match request.action.as_str() {
        "prepare" => serde_json::to_value(prepare(
            request.scope.ok_or("Preview resource scope is missing")?,
        )?)
        .map_err(ErrorInput::from),
        "spawnProcess" => {
            let command = request
                .command
                .ok_or("Preview process command is missing")?;
            let cwd = request.cwd.ok_or("Preview process directory is missing")?;
            let env = request
                .env
                .ok_or("Preview process environment is missing")?;
            let log_path = request
                .log_path
                .ok_or("Preview process log path is missing")?;
            serde_json::to_value(spawn_process(
                &request.ticket.ok_or("Preview resource ticket is missing")?,
                &command,
                &cwd,
                &env,
                &log_path,
            )?)
            .map_err(ErrorInput::from)
        }
        "observe" => serde_json::to_value(observe(
            &request.ticket.ok_or("Preview resource ticket is missing")?,
        )?)
        .map_err(ErrorInput::from),
        #[cfg(windows)]
        "listenerIdentity" | "nativeListener" => {
            let ticket = request.ticket.ok_or("Preview resource ticket is missing")?;
            let group = super::active_job(&ticket)?;
            let port = request
                .port
                .filter(|port| *port != 0)
                .ok_or("Missing Preview port")?;
            let Some((pid, birth, path)) = group.listener_image(port)? else {
                return Ok(serde_json::Value::Null);
            };
            let current = observe(&ticket)?;
            let member = current
                .members
                .iter()
                .find(|m| m.pid == pid)
                .ok_or("Preview listener left the service job")?;
            if process_supervisor::live_birth(pid)? != Some(birth)
                || current.phase != super::ResourcePhase::Spawned
            {
                return Err("Preview listener generation changed".into());
            }
            if request.action == "nativeListener" && group.sole_input_window(pid, birth).is_err() {
                return Ok(serde_json::Value::Null);
            }
            let path = path.to_str().ok_or("Invalid Preview executable path")?;
            Ok(
                serde_json::json!({"pid":pid, "started":member.started, "executablePath":path, "generation":current.generation}),
            )
        }
        "stop" => {
            let mode = if request.force == Some(false) {
                CloseMode::Normal
            } else {
                CloseMode::Explicit
            };
            Ok(
                serde_json::json!({"stopped":stop(&request.ticket.ok_or("Preview resource ticket is missing")?, mode)?}),
            )
        }
        _ => Err("Unknown Preview resource action".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_owner::{ResourceTicket, observe};

    #[test]
    fn prepare_requires_only_scope_and_returns_a_host_ticket() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().join("workspace");
        std::fs::create_dir(&workspace).unwrap();
        let run_directory = root
            .path()
            .join("runtime/attempts")
            .join(native_filesystem::run_component("attempt::service"));
        let scope = ResourceScope {
            record_path: run_directory.join("resource-owner.json"),
            run_directory,
            workspace,
            project_id: "project".into(),
            attempt_id: "attempt".into(),
            service_id: "service".into(),
            runtime_revision: 1,
            orchestration_directory: None,
            run_generation: Some("run".into()),
        };
        let request = serde_json::json!({"protocolVersion":1,"action":"prepare","scope":scope});
        let ticket: ResourceTicket =
            serde_json::from_value(execute_bytes(&serde_json::to_vec(&request).unwrap()).unwrap())
                .unwrap();
        assert_eq!(observe(&ticket).unwrap().generation, ticket.generation);
        for extra in ["ticket", "force", "command"] {
            let mut invalid = request.clone();
            invalid[extra] = serde_json::Value::Null;
            assert!(execute_bytes(&serde_json::to_vec(&invalid).unwrap()).is_err());
        }
    }

    #[test]
    fn host_and_cli_keep_the_same_resource_error_identity() {
        let ticket = ResourceTicket {
            record_path: PathBuf::from("/missing/attempts/attempt::service/resource-owner.json"),
            generation: "1:run".into(),
        };
        let producer = observe(&ticket).unwrap_err();
        let host = crate::response::AppResponse::failure(
            OutputLocale::EnUs,
            crate::response::transport_error(
                ErrorScope::named("stop_change_execution"),
                producer.clone(),
            ),
        );
        let cli = crate::response::AppResponse::failure(
            OutputLocale::EnUs,
            crate::response::transport_error(
                ErrorScope::named("previewResourceManagementFailed"),
                producer,
            ),
        );
        assert_eq!(host.completed().code, cli.completed().code);
        assert_eq!(host.completed().data, cli.completed().data);
        assert_eq!(cli.completed().code, 50518);
        assert!(cli.completed().data.get("errorId").is_some());
    }

    #[test]
    fn old_container_field_is_rejected_before_spawn() {
        let request = serde_json::json!({
            "protocolVersion": 1,
            "action": "spawnProcess",
            "container": null,
        });
        let error = execute_bytes(&serde_json::to_vec(&request).unwrap()).unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("Unexpected Preview resource action field")
        );
    }

    #[test]
    fn old_resource_protocol_version_is_rejected() {
        let request = serde_json::json!({
            "protocolVersion": 2,
            "action": "observe",
        });
        let error = execute_bytes(&serde_json::to_vec(&request).unwrap()).unwrap_err();
        assert!(
            error
                .as_error()
                .to_string()
                .contains("Preview resource protocol mismatch")
        );
    }
}
