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
    execute_bytes(&bytes)
}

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
