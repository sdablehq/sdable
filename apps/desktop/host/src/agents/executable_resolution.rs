use sdable_core::error::ErrorInput;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const RESULT_MARKER: &str = "\u{1e}SDABLE_EXECUTABLE=";
const SHELL_TIMEOUT: Duration = Duration::from_secs(30);

async fn resolve_many_from_login_shell(
    commands: &[String],
) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
    resolve_many_with_shell(Path::new(&shell), commands, SHELL_TIMEOUT).await
}

#[allow(
    clippy::disallowed_methods,
    reason = "Batched availability observation owns scoped synchronous probe threads and enters only from its discovery worker"
)]
pub(super) fn resolve_many_from_login_shell_blocking(
    commands: &[String],
) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput> {
    tauri::async_runtime::block_on(resolve_many_from_login_shell(commands))
}

async fn resolve_many_with_shell(
    shell: &Path,
    commands: &[String],
    timeout: Duration,
) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput> {
    let observed = async {
        if commands.is_empty() {
            return Ok(BTreeMap::new());
        }
        let script = concat!(
            "for sdable_name in \"$@\"; do ",
            "sdable_resolved=$(command -v -- \"$sdable_name\") || sdable_resolved=; ",
            "printf '\\036SDABLE_EXECUTABLE=%s=%s\\n' \"$sdable_name\" \"$sdable_resolved\"; ",
            "done"
        );
        let mut command = Command::new(shell);
        command
            .arg("-lic")
            .arg(script)
            .arg("sdable-resolve")
            .args(commands)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = crate::control_plane::process::output_with_timeout_async(
            command,
            timeout,
            "Agent executable resolution",
        )
        .await
        .map_err(|error| {
            let detail = format!(
                "could not resolve Agent commands through {}: {error}",
                shell.display(),
                error = error.as_error()
            );
            error.context(detail)
        })?;
        if !output.status.success() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "could not resolve Agent commands through {}: {}",
                shell.display(),
                super::redact_diagnostic_text(&String::from_utf8_lossy(&output.stderr)).trim()
            )));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_many_resolution(&stdout, commands)
    }
    .await;
    observed.map_err(|error: ErrorInput| {
        sdable_core::error::ErrorScope::named("refresh_agent_availability")
            .capture(error)
            .into()
    })
}

fn parse_many_resolution(
    stdout: &str,
    commands: &[String],
) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput> {
    let mut resolved = BTreeMap::new();
    for (index, entry) in stdout.split(RESULT_MARKER).enumerate() {
        if index == 0 {
            continue;
        }
        let line = entry.lines().next().unwrap_or_default().trim();
        let Some((name, path)) = line.split_once('=') else {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Agent command resolution returned an invalid entry: {line}"
            )));
        };
        if path.is_empty() {
            resolved.insert(name.to_string(), None);
            continue;
        }
        let path = PathBuf::from(path);
        if !path.is_absolute() || !path.is_file() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{name} resolution returned an invalid executable path: {}",
                path.display()
            )));
        }
        resolved.insert(name.to_string(), Some(path));
    }
    for command in commands {
        resolved.entry(command.clone()).or_insert(None);
    }
    Ok(resolved)
}
