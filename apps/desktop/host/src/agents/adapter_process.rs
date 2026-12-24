use super::*;
use sdable_core::error::ErrorInput;

struct RegisteredProbe {
    child: Option<std::process::Child>,
    activity: Option<crate::control_plane::process::ProcessActivityGuard>,
    readers: Vec<crate::control_plane::process::ProcessReader>,
    stderr: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}

impl RegisteredProbe {
    fn spawn(command: &mut Command) -> Result<Self, ErrorInput> {
        Self::spawn_with_admission(command, false)
    }

    fn spawn_with_admission(command: &mut Command, cleanup: bool) -> Result<Self, ErrorInput> {
        let (child, activity) = if cleanup {
            crate::control_plane::process::spawn_owned_for_cleanup(command)
        } else {
            crate::control_plane::process::spawn_owned(command)
        }?;
        let mut owner = Self {
            child: Some(child),
            activity: Some(activity),
            readers: Vec::new(),
            stderr: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        };
        if let Some(mut pipe) = owner.child.as_mut().expect("probe Child").stderr.take() {
            let captured = owner.stderr.clone();
            let reader = crate::control_plane::process::start_owned_reader(
                owner.activity.as_ref().expect("probe registration"),
                "agentProbeStderr",
                move || {
                    let mut buffer = [0_u8; 8192];
                    loop {
                        let count = pipe.read(&mut buffer).map_err(ErrorInput::from)?;
                        if count == 0 {
                            return Ok(());
                        }
                        let mut bytes = captured
                            .lock()
                            .map_err(|_| "probe stderr capture lock poisoned")?;
                        let keep = count.min((256 * 1024_usize).saturating_sub(bytes.len()));
                        bytes.extend_from_slice(&buffer[..keep]);
                    }
                },
            )?;
            owner.readers.push(reader);
        }
        Ok(owner)
    }

    fn lines(&mut self) -> Result<mpsc::Receiver<Result<String, ErrorInput>>, ErrorInput> {
        let stdout = self
            .stdout
            .take()
            .ok_or("Agent probe stdout was unavailable")?;
        let (sender, receiver) = mpsc::channel();
        let lines = sender.clone();
        let reader = crate::control_plane::process::start_owned_reader_with_settlement(
            self.activity.as_ref().expect("probe registration"),
            "agentProbeStdout",
            move || {
                for line in BufReader::new(stdout).lines() {
                    let line = line.map_err(ErrorInput::from)?;
                    if lines.send(Ok(line)).is_err() {
                        break;
                    }
                }
                Ok(())
            },
            move |result| {
                if let Err(error) = result {
                    let _ = sender.send(Err(error));
                }
                Ok(())
            },
        )?;
        self.readers.push(reader);
        Ok(receiver)
    }

    fn reader_failure(&self) -> Option<ErrorInput> {
        self.readers
            .iter()
            .find_map(crate::control_plane::process::ProcessReader::failure)
    }

    fn disconnected(&mut self, label: &str, output: &str) -> ErrorInput {
        if let Some(error) = self.reader_failure() {
            return error.context(format!("{label} output reader failed"));
        }
        let status = match self
            .activity
            .as_ref()
            .expect("probe registration")
            .try_wait(self.child.as_mut().expect("probe Child"))
        {
            Ok(status)
                if self.activity.as_ref().is_some_and(|activity| {
                    status.map_or_else(
                        || activity.close_signal_sent(),
                        |status| activity.stopped_by_close(status),
                    )
                }) =>
            {
                return crate::control_plane::resource_closing::ResourceClosing::interrupted(
                    "Agent probe process owner",
                );
            }
            Ok(Some(status)) => format!("exited with {status}"),
            Ok(None) => "closed stdout before completing its response".to_string(),
            Err(error) => return error.context(format!("{label} observation failed")),
        };
        let stderr = self
            .stderr
            .lock()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default();
        sdable_core::error::ErrorInput::message(format!("{label} {status}: {output}{stderr}"))
    }
}

impl std::ops::Deref for RegisteredProbe {
    type Target = std::process::Child;
    fn deref(&self) -> &Self::Target {
        self.child.as_ref().expect("owned probe Child")
    }
}

impl std::ops::DerefMut for RegisteredProbe {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.child.as_mut().expect("owned probe Child")
    }
}

impl Drop for RegisteredProbe {
    fn drop(&mut self) {
        if let (Some(child), Some(activity)) = (self.child.take(), self.activity.take()) {
            crate::control_plane::process::retire_owned_child_with_readers(
                child,
                activity,
                std::mem::take(&mut self.readers),
            );
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
fn credential_service() -> Result<&'static str, ErrorInput> {
    use crate::application_configuration::{ApplicationConfiguration, Environment};
    let configuration = ApplicationConfiguration::embedded()
        .map_err(|_| ErrorInput::message("Cannot determine credential environment".to_string()))?;
    Ok(match configuration.environment {
        Environment::Production => "com.sdable.harness.agent-api-key",
        Environment::Test => "com.sdable.harness.agent-api-key.test",
    })
}

#[cfg(windows)]
fn credential(adapter: &str) -> Result<credential_store::Entry, ErrorInput> {
    credential_store::Entry::new(credential_service()?, adapter).map_err(ErrorInput::source)
}

pub(crate) fn api_key_env_name(adapter: &str) -> Result<&'static str, ErrorInput> {
    match adapter {
        "codex" => Ok("OPENAI_API_KEY"),
        "claude" => Ok("ANTHROPIC_API_KEY"),
        "deepseek" => Ok("DEEPSEEK_API_KEY"),
        _ => Err(sdable_core::error::ErrorInput::message(format!(
            "{adapter} uses its native provider login flow"
        ))),
    }
}

#[cfg(target_os = "macos")]
fn security_command() -> Command {
    #[cfg(feature = "native-acceptance-test-support")]
    if let Some(path) = crate::agent_upgrade_probe::TEST_SECURITY.get() {
        return Command::new(path);
    }
    Command::new("/usr/bin/security")
}

pub(crate) async fn store_agent_api_key(adapter: &str, api_key: &str) -> Result<(), ErrorInput> {
    api_key_env_name(adapter)?;
    if api_key.trim().is_empty() || api_key.contains(['\0', '\r', '\n']) {
        return Err("API key must be a single non-empty line".into());
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = security_command();
        command.args([
            "add-generic-password",
            "-U",
            "-a",
            adapter,
            "-s",
            credential_service()?,
            "-w",
        ]);
        let output = crate::control_plane::process::output_with_input_async(
            command,
            format!("{api_key}\n").into_bytes(),
            Duration::from_secs(30),
            "system Keychain write",
        )
        .await?;
        return output.status.success().then_some(()).ok_or_else(|| {
            ErrorInput::message(
                first_nonempty_line(&String::from_utf8_lossy(&output.stderr))
                    .unwrap_or_else(|| "system Keychain rejected the API key".to_string())
                    .replace(api_key, "[redacted]"),
            )
        });
    }
    #[cfg(windows)]
    {
        credential(adapter)?
            .store(api_key)
            .map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Err("secure API key storage is unavailable".into())
}

pub(crate) async fn load_stored_api_key(adapter: &str) -> Result<Option<String>, ErrorInput> {
    api_key_env_name(adapter)?;
    #[cfg(target_os = "macos")]
    {
        let mut command = security_command();
        command.args([
            "find-generic-password",
            "-a",
            adapter,
            "-s",
            credential_service()?,
            "-w",
        ]);
        let output = crate::control_plane::process::output_with_timeout_async(
            command,
            Duration::from_secs(15),
            "system Keychain read",
        )
        .await?;
        if output.status.success() {
            let key = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok((!key.is_empty()).then_some(key));
        }
        if output.status.code() == Some(44) {
            return Ok(None);
        }
        return Err(ErrorInput::message(
            first_nonempty_line(&String::from_utf8_lossy(&output.stderr))
                .unwrap_or_else(|| "system Keychain could not read the API key".to_string()),
        ));
    }
    #[cfg(windows)]
    {
        credential(adapter)?.read().map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Ok(None)
}

pub(crate) async fn remove_stored_api_key(adapter: &str) -> Result<(), ErrorInput> {
    api_key_env_name(adapter)?;
    #[cfg(target_os = "macos")]
    {
        if load_stored_api_key(adapter).await?.is_none() {
            return Ok(());
        }
        let mut command = security_command();
        command.args([
            "delete-generic-password",
            "-a",
            adapter,
            "-s",
            credential_service()?,
        ]);
        let output = crate::control_plane::process::output_with_timeout_async(
            command,
            Duration::from_secs(15),
            "system Keychain removal",
        )
        .await?;
        return output.status.success().then_some(()).ok_or_else(|| {
            ErrorInput::message(
                first_nonempty_line(&String::from_utf8_lossy(&output.stderr))
                    .unwrap_or_else(|| "system Keychain rejected API key removal".to_string()),
            )
        });
    }
    #[cfg(windows)]
    {
        credential(adapter)?.remove().map_err(ErrorInput::source)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Err("secure API key storage is unavailable".into())
}

pub(crate) async fn launch_login(
    id: &str,
    executable: &Path,
    node: Option<&Path>,
) -> Result<(), ErrorInput> {
    let arguments: &[&str] = match id {
        "deepseek" => {
            return Err(
                "DeepSeek Harness authenticates through an API key configured in Sdable".into(),
            );
        }
        "codex" => &["login"],
        "claude" => &["auth", "login"],
        "cursor" => &["login"],
        "opencode" => &["auth", "login"],
        "pi" => &[],
        _ => {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "unsupported Agent adapter: {id}"
            )));
        }
    };

    #[cfg(target_os = "macos")]
    {
        fn shell_quote(value: &str) -> String {
            format!("'{}'", value.replace('\'', "'\\''"))
        }
        let mut command = node
            .and_then(Path::parent)
            .map(|directory| {
                format!(
                    "export PATH={}:\"$PATH\"; ",
                    shell_quote(&directory.to_string_lossy())
                )
            })
            .unwrap_or_default();
        command.push_str(&format!(
            "exec {}",
            shell_quote(&executable.to_string_lossy())
        ));
        for argument in arguments {
            command.push(' ');
            command.push_str(&shell_quote(argument));
        }
        if id == "pi" {
            command.push_str(" # enter /login in Pi");
        }
        let script = concat!(
            "on run argv\n",
            "tell application \"Terminal\"\n",
            "do script (item 1 of argv)\n",
            "activate\n",
            "end tell\n",
            "end run"
        );
        let mut process = Command::new("osascript");
        process.args(["-e", script, "--", &command]);
        #[cfg(feature = "native-acceptance-test-support")]
        if crate::agent_upgrade_probe::TEST_LOGIN
            .get()
            .is_some_and(|path| path == executable)
        {
            process = Command::new(executable);
            process.args(arguments);
        }
        let output = crate::control_plane::process::output_with_timeout_async(
            process,
            Duration::from_secs(30),
            "Agent login Terminal launch",
        )
        .await?;
        return output.status.success().then_some(()).ok_or_else(|| {
            ErrorInput::message(
                first_nonempty_line(&output_text(&output))
                    .unwrap_or_else(|| "failed to open the Agent login flow".to_string()),
            )
        });
    }

    #[cfg(not(target_os = "macos"))]
    {
        let mut command = Command::new(executable);
        command.args(arguments);
        if let Some(node) = node {
            sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
                .map_err(ErrorInput::message)?;
        }
        command.spawn().map(|_| ()).map_err(ErrorInput::from)
    }
}

pub(super) async fn run_probe(
    executable: &Path,
    args: &[&str],
    node: Option<&Path>,
) -> Result<Output, ErrorInput> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(node) = node {
        sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
            .map_err(sdable_core::error::ErrorInput::message)?;
    }
    crate::control_plane::process::output_with_timeout_async(command, PROBE_TIMEOUT, "Agent probe")
        .await
}

#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous Agent Adapter model discovery runs on its independent blocking worker; standalone version fixtures share this explicit bridge and finite probe I/O remains owned by the async process executor"
)]
#[cfg(test)]
pub(super) fn run_probe_blocking(
    executable: &Path,
    args: &[&str],
    node: Option<&Path>,
) -> Result<Output, ErrorInput> {
    tauri::async_runtime::block_on(run_probe(executable, args, node))
}

#[expect(
    clippy::disallowed_methods,
    reason = "Adapter discovery runs on its existing blocking worker"
)]
pub(crate) fn run_model_command_blocking(
    command: Command,
    budget: ModelDiscoveryBudget,
) -> Result<Output, ErrorInput> {
    tauri::async_runtime::block_on(crate::control_plane::process::output_with_deadline_async(
        command,
        budget.started(),
        budget.timeout(),
        "modelCatalog",
    ))
}

pub(super) fn run_pi_available_models_probe_blocking(
    executable: &Path,
    node: Option<&Path>,
) -> Result<String, ErrorInput> {
    let mut command = Command::new(executable);
    command
        .args([
            "--mode",
            "rpc",
            "--no-session",
            "--offline",
            "--no-extensions",
            "--no-skills",
            "--no-prompt-templates",
            "--no-themes",
            "--no-context-files",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(node) = node {
        sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
            .map_err(sdable_core::error::ErrorInput::message)?;
    }
    let mut child = RegisteredProbe::spawn(&mut command)?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Pi RPC probe stdin was unavailable")?;
    stdin
        .write_all(b"{\"type\":\"get_available_models\",\"id\":\"sdable-auth-probe\"}\n")
        .map_err(ErrorInput::from)?;
    stdin.flush().map_err(ErrorInput::from)?;
    let receiver = child.lines()?;
    let started = Instant::now();
    loop {
        match receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(line)) => {
                let is_response = serde_json::from_str::<Value>(&line)
                    .ok()
                    .is_some_and(|value| {
                        value.get("type").and_then(Value::as_str) == Some("response")
                            && value.get("id").and_then(Value::as_str) == Some("sdable-auth-probe")
                            && value.get("command").and_then(Value::as_str)
                                == Some("get_available_models")
                    });
                if is_response {
                    return Ok(line);
                }
            }
            Ok(Err(error)) => {
                return Err(error);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(child.disconnected("Pi RPC probe", ""));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(error) = child.reader_failure() {
            return Err(error);
        }
        if started.elapsed() >= PROBE_TIMEOUT {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Pi RPC probe timed out after {} seconds",
                PROBE_TIMEOUT.as_secs()
            )));
        }
    }
}

pub(super) fn run_initialized_json_rpc_probe_blocking(
    executable: &Path,
    args: &[&str],
    initialize: &str,
    after_initialize: &str,
    response_id: i64,
    node: Option<&Path>,
    budget: ModelDiscoveryBudget,
) -> Result<String, ErrorInput> {
    budget.remaining("initialize")?;
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(node) = node {
        sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
            .map_err(sdable_core::error::ErrorInput::message)?;
    }
    run_initialized_json_rpc_command_probe_blocking(
        command,
        initialize,
        after_initialize,
        response_id,
        budget,
    )
}

pub(crate) fn run_initialized_json_rpc_command_probe_blocking(
    command: Command,
    initialize: &str,
    after_initialize: &str,
    response_id: i64,
    budget: ModelDiscoveryBudget,
) -> Result<String, ErrorInput> {
    run_initialized_json_rpc_command_probe_with_admission(
        command,
        initialize,
        after_initialize,
        response_id,
        budget,
        false,
    )
}

pub(crate) fn run_initialized_json_rpc_command_probe_with_admission(
    mut command: Command,
    initialize: &str,
    after_initialize: &str,
    response_id: i64,
    budget: ModelDiscoveryBudget,
    cleanup: bool,
) -> Result<String, ErrorInput> {
    budget.remaining("initialize")?;
    let response_stage = after_initialize
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value["id"] == response_id)
        .and_then(|value| value["method"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "JSON-RPC response".to_owned());
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = RegisteredProbe::spawn_with_admission(&mut command, cleanup)?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Agent probe stdin was unavailable")?;
    stdin
        .write_all(initialize.as_bytes())
        .map_err(ErrorInput::from)?;
    stdin.flush().map_err(ErrorInput::from)?;
    let receiver = child.lines()?;
    let mut lines = Vec::new();
    let mut initialized = false;
    loop {
        let stage = if initialized {
            response_stage.as_str()
        } else {
            "initialize"
        };
        let remaining = budget.remaining(stage)?;
        match receiver.recv_timeout(remaining.min(Duration::from_millis(50))) {
            Ok(Ok(line)) => {
                let value = serde_json::from_str::<Value>(&line).ok();
                let id = value
                    .as_ref()
                    .and_then(|value| value.get("id"))
                    .and_then(Value::as_i64);
                lines.push(line);
                if id == Some(1) && !initialized {
                    if let Some(error) = value.as_ref().and_then(|value| value.get("error")) {
                        let source = RpcResponseError::from_value(error);
                        let detail = format!("Agent JSON-RPC initialize failed: {source}");
                        return Err(ErrorInput::source(source).context(detail));
                    }
                    stdin
                        .write_all(after_initialize.as_bytes())
                        .map_err(ErrorInput::from)?;
                    stdin.flush().map_err(ErrorInput::from)?;
                    initialized = true;
                }
                if id == Some(response_id) {
                    return Ok(lines.join("\n"));
                }
            }
            Ok(Err(error)) => {
                return Err(error);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(child.disconnected("Agent JSON-RPC probe", &lines.join("\n")));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if let Some(error) = child.reader_failure() {
            return Err(error);
        }
    }
}

pub(super) fn output_text(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("{stdout}\n{stderr}").trim().to_string()
}

pub(super) fn first_nonempty_line(value: &str) -> Option<String> {
    value
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
#[path = "adapter_process/tests.rs"]
mod closing_tests;

pub(crate) fn probe_command_failure(stage: &str, output: &Output, timeout: Duration) -> ErrorInput {
    use super::turn_protocol::{TOOL_RESULT_BYTES, project_tool_text};
    let stdout = super::redact_diagnostic_text(&String::from_utf8_lossy(&output.stdout));
    let stderr = super::redact_diagnostic_text(&String::from_utf8_lossy(&output.stderr));
    let (stdout, stdout_truncated) = project_tool_text(&stdout, TOOL_RESULT_BYTES);
    let (stderr, stderr_truncated) = project_tool_text(&stderr, TOOL_RESULT_BYTES);
    let mut error = sdable_core::error::ErrorScope::named("internalCommandFailed").message(format!(
        "Agent 命令在 {stage} 阶段失败；退出状态：{}；期限：{} ms；请显式刷新 Agent 信息或模型\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status, timeout.as_millis(),
    ));
    error.context = serde_json::json!({"stage": stage, "exitCode": output.status.code(), "timeoutMs": timeout.as_millis() as u64, "stdout": stdout, "stderr": stderr, "stdoutTruncated": stdout_truncated, "stderrTruncated": stderr_truncated});
    error.into()
}
