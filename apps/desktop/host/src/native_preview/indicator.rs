use crate::resource_owner::ResourceScope;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WindowTarget {
    pub window_id: u32,
    pub pid: u32,
}

impl WindowTarget {
    pub(super) fn new(window: &Value, pid: &Value) -> Result<Self, ErrorInput> {
        let positive = |value: &Value| {
            value
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or("Invalid native indicator window identity")
        };
        let target = Self {
            window_id: positive(window)?,
            pid: positive(pid)?,
        };
        if target.pid <= 1 {
            return Err("Invalid native indicator PID".into());
        }
        Ok(target)
    }
}

pub(super) fn observed_target(
    request: &Value,
    result: &Value,
    scope: &Value,
    instance: &str,
) -> Result<Option<WindowTarget>, ErrorInput> {
    if request["action"] == "computer" {
        let observation: crate::preview_provider::PreviewComputerObservation =
            serde_json::from_value(result.clone()).map_err(|e| {
                let detail = format!("Invalid native observation: {e}");
                ErrorInput::from(e).context(detail)
            })?;
        observation.require_target(instance)?;
        let target = observation
            .target_observation
            .as_ref()
            .expect("validated target");
        if [
            "pid",
            "startedAt",
            "supervisorPid",
            "supervisorStartedAt",
            "executablePath",
        ]
        .iter()
        .any(|key| target[key] != scope[key])
        {
            return Err("Native observation belongs to another process generation".into());
        }
        return WindowTarget::new(&target["windowId"], &target["pid"]).map(Some);
    }
    if request["action"] == "nativeTool"
        && result["isError"] != true
        && matches!(
            request["arguments"]["name"].as_str(),
            Some("get_window_state" | "verify_state")
        )
    {
        let args = &request["arguments"]["arguments"];
        if args.get("pid").is_some_and(|pid| pid != &scope["pid"]) {
            return Err("Native observation PID is outside the connected Preview".into());
        }
        if !result["structuredContent"].is_object() {
            return Err("Native window observation has no structured result".into());
        }
        #[cfg(windows)]
        {
            let actual = &result["structuredContent"];
            if actual["pid"] != scope["pid"] || actual["window_id"] != args["window_id"] {
                return Err("CUA observation does not confirm the requested window".into());
            }
        }
        return WindowTarget::new(&args["window_id"], &scope["pid"]).map(Some);
    }
    Ok(None)
}

pub(super) struct NativeIndicator {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    responses: mpsc::Receiver<Result<String, ErrorInput>>,
    reader: Option<crate::control_plane::process::ProcessReader>,
    target: WindowTarget,
    change_name: String,
    watch_pids: [u32; 2],
    activity: Option<crate::control_plane::process::ProcessActivityGuard>,
}

impl NativeIndicator {
    pub(super) fn start(
        executable: &Path,
        target: WindowTarget,
        change_name: &str,
        watch_pids: [u32; 2],
        resource_scope: Option<&ResourceScope>,
        #[cfg(windows)] revoke: super::windows_runtime::Revoke,
    ) -> Result<Self, ErrorInput> {
        if !executable.is_file() {
            return Err(
                "Tauri Bundle lacks the Agent indicator; update it in Settings and reconnect"
                    .into(),
            );
        }
        if change_name.trim().is_empty() {
            return Err("Preview Change title is missing".into());
        }
        let mut command = match resource_scope {
            Some(_) => crate::resource_owner::protocol_command(executable.as_os_str()),
            None => Command::new(executable),
        };
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let spawned = match resource_scope {
            Some(scope) => crate::resource_owner::spawn_protocol(&mut command, scope),
            None => crate::control_plane::process::spawn_protocol_owned(&mut command),
        };
        let (mut child, activity) = spawned.map_err(|e| {
            let detail = format!(
                "Could not start Preview Agent indicator: {e}",
                e = e.as_error()
            );
            e.context(detail)
        })?;
        let stdin = child.stdin.take();
        let Some(stdout) = child.stdout.take() else {
            drop(stdin);
            crate::control_plane::process::retire_owned_child(child, activity);
            return Err("Preview Agent indicator stdout unavailable".into());
        };
        let (sender, responses) = mpsc::channel();
        let mut indicator = Self {
            child: Some(child),
            stdin,
            responses,
            reader: None,
            target,
            change_name: change_name.into(),
            watch_pids,
            activity: Some(activity),
        };
        let completed = sender.clone();
        indicator.reader = Some(
            crate::control_plane::process::start_owned_reader_with_settlement(
                indicator.activity.as_ref().expect("owned native indicator"),
                "nativePreviewIndicatorStdout",
                move || {
                    for line in BufReader::new(stdout).lines() {
                        let line = line.map_err(|error| {
                            sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                                .source(error)
                        })?;
                        if sender.send(Ok(line)).is_err() {
                            break;
                        }
                    }
                    Ok(())
                },
                move |outcome| {
                    #[cfg(windows)]
                    revoke.indicator_lost();
                    let error = outcome.err().unwrap_or_else(|| {
                    sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                        .message("Preview Agent indicator disconnected; reconnect and observe before control")
                        .into()
                });
                    let _ = completed.send(Err(error));
                    Ok(())
                },
            )?,
        );
        indicator.publish(target)?;
        Ok(indicator)
    }

    pub(super) fn ensure_alive(&mut self) -> Result<(), ErrorInput> {
        if let Some(error) = self.reader.as_ref().and_then(|reader| reader.failure()) {
            return Err(error.context(
                "Preview Agent indicator reader failed; reconnect and observe before control",
            ));
        }
        if self
            .reader
            .as_ref()
            .is_some_and(|reader| reader.is_finished())
        {
            return Err(sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                .message("Preview Agent indicator reader ended; reconnect and observe before control")
                .into());
        }
        match self
            .child
            .as_mut()
            .ok_or("Native indicator child unavailable")?
            .try_wait()
            .map_err(ErrorInput::from)?
        {
            None => Ok(()),
            Some(status) => Err(sdable_core::error::ErrorInput::message(format!(
                "Preview Agent indicator ended ({status}); reconnect and observe before control"
            ))),
        }
    }

    #[cfg(all(test, windows))]
    pub(super) fn disconnect_for_test(
        &self,
    ) -> impl Fn() -> std::io::Result<()> + Send + Sync + 'static {
        self.activity.as_ref().unwrap().interrupt_handle()
    }

    #[cfg(windows)]
    pub(super) fn target(&self) -> WindowTarget {
        self.target
    }

    pub(super) fn observe(&mut self, target: WindowTarget) -> Result<(), ErrorInput> {
        self.ensure_alive()?;
        if target.pid != self.target.pid {
            return Err("Preview Agent indicator process changed; reconnect".into());
        }
        self.publish(target)
    }

    fn publish(&mut self, target: WindowTarget) -> Result<(), ErrorInput> {
        let message = json!({"version":1,"target":target,"changeName":self.change_name,"watchPids":self.watch_pids});
        let stdin = self
            .stdin
            .as_mut()
            .ok_or("Preview Agent indicator is disconnected")?;
        writeln!(stdin, "{message}")
            .and_then(|_| stdin.flush())
            .map_err(|e| {
                let detail = format!("Preview Agent indicator unavailable: {e}; reconnect");
                ErrorInput::from(e).context(detail)
            })?;
        let line = self
            .responses
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| {
                let detail =
                    format!("Preview Agent indicator did not acknowledge its target: {error}");
                ErrorInput::source(error).context(detail)
            })??;
        let response: Value = serde_json::from_str(&line).map_err(ErrorInput::from)?;
        if response["version"] != 1
            || response["ready"] != true
            || response["windowId"] != target.window_id
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Preview Agent indicator rejected its target: {}",
                response["error"]
            )));
        }
        self.target = target;
        self.ensure_alive()
    }

    pub(super) fn notify_close(&mut self) {
        self.stdin.take();
    }

    pub(super) fn begin_close(&self) -> Result<(), ErrorInput> {
        self.activity
            .as_ref()
            .ok_or("Native indicator registration unavailable")?
            .begin_close()
    }

    pub(super) fn wait_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::wait_owned_child(
            self.child
                .as_mut()
                .ok_or("Native indicator child unavailable")?,
            timeout,
        )
    }

    pub(super) fn force_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::force_owned_child(
            self.child
                .as_mut()
                .ok_or("Native indicator child unavailable")?,
            timeout,
        )
    }
}

impl Drop for NativeIndicator {
    fn drop(&mut self) {
        self.stdin.take();
        if let (Some(child), Some(activity)) = (self.child.take(), self.activity.take()) {
            crate::control_plane::process::retire_owned_child_with_readers(
                child,
                activity,
                self.reader.take().into_iter().collect(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
