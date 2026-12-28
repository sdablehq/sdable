use crate::resource_owner::ResourceScope;
use sdable_core::error::ErrorInput;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    time::Duration,
};
pub(crate) struct NativeChannel {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    responses: mpsc::Receiver<Result<String, ErrorInput>>,
    reader: Option<crate::control_plane::process::ProcessReader>,
    activity: Option<crate::control_plane::process::ProcessActivityGuard>,
}
impl Drop for NativeChannel {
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
impl NativeChannel {
    pub(super) fn pid(&self) -> u32 {
        self.child.as_ref().expect("owned native channel").id()
    }
    pub(crate) fn start(
        bundle: &Path,
        node: &Path,
        socket: &Path,
        driver_pid: u32,
        resource_scope: Option<&ResourceScope>,
    ) -> Result<Self, ErrorInput> {
        let directory = bundle.join("preview-tauri");
        let script = directory.join("worker.mjs");
        if !script.is_file() {
            return Err("Tauri Bundle lacks persistent Cua sessions; update it in Settings".into());
        }
        let mut command = match resource_scope {
            Some(_) => crate::resource_owner::protocol_command(node.as_os_str()),
            None => Command::new(node),
        };
        command.arg(script);
        #[cfg(not(windows))]
        command.arg(socket).arg(driver_pid.to_string());
        #[allow(unused_mut)]
        let mut channel = Self::spawn(command, resource_scope)?;
        #[cfg(windows)]
        {
            // Bind readiness to the child on our inherited pipes. This does
            // not give the SDK exclusivity over the driver's named pipe.
            let nonce = uuid::Uuid::new_v4().to_string();
            let ready = channel.call(serde_json::json!({
                "protocolVersion":1,"action":"connect","socket":socket,
                "driverPid":driver_pid,"nonce":nonce
            }))?;
            if ready["nonce"] != nonce
                || ready["workerPid"] != channel.pid()
                || ready["driverPid"] != driver_pid
            {
                return Err("Native Worker did not acknowledge the expected connection".into());
            }
        }
        Ok(channel)
    }

    #[cfg(windows)]
    pub(super) fn activity_guard(&self) -> &crate::control_plane::process::ProcessActivityGuard {
        self.activity.as_ref().expect("owned native channel")
    }

    pub(super) fn spawn(
        mut command: Command,
        resource_scope: Option<&ResourceScope>,
    ) -> Result<Self, ErrorInput> {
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
                "Could not start native Preview channel: {e}",
                e = e.as_error()
            );
            e.context(detail)
        })?;
        let Some(stdin) = child.stdin.take() else {
            crate::control_plane::process::retire_owned_child(child, activity);
            return Err("Native Preview stdin unavailable".into());
        };
        let Some(stdout) = child.stdout.take() else {
            drop(stdin);
            crate::control_plane::process::retire_owned_child(child, activity);
            return Err("Native Preview stdout unavailable".into());
        };
        let (sender, responses) = mpsc::sync_channel(1);
        let mut channel = Self {
            child: Some(child),
            stdin: Some(stdin),
            responses,
            reader: None,
            activity: Some(activity),
        };
        let completed = sender.clone();
        channel.reader = Some(
            crate::control_plane::process::start_owned_reader_with_settlement(
                channel.activity.as_ref().expect("owned native channel"),
                "nativePreviewStdout",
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
                    let error = outcome.err().unwrap_or_else(|| {
                    sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                        .message("Native Preview disconnected; reconnect and observe; input was not replayed")
                        .into()
                });
                    let _ = completed.try_send(Err(error));
                    Ok(())
                },
            )?,
        );
        Ok(channel)
    }

    pub(crate) fn call(&mut self, request: Value) -> Result<Value, ErrorInput> {
        if let Some(error) = self.reader.as_ref().and_then(|reader| reader.failure()) {
            return Err(error.context(
                "Native Preview reader failed; reconnect and observe; input was not replayed",
            ));
        }
        if self
            .reader
            .as_ref()
            .is_some_and(|reader| reader.is_finished())
        {
            return Err(sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                .message("Native Preview reader ended; reconnect and observe; input was not replayed")
                .into());
        }
        let stdin = self
            .stdin
            .as_mut()
            .ok_or("Native Preview channel is closing")?;
        writeln!(stdin,"{request}").and_then(|_|stdin.flush())
            .map_err(|e|{ let detail = format!("Native Preview channel stopped: {e}; reconnect and observe; input was not replayed"); ErrorInput::from(e).context(detail) })?;
        let line = self.responses.recv_timeout(Duration::from_secs(60))
            .map_err(|e|{ let detail = format!("Native Preview response failed ({e}); reconnect and observe; input was not replayed"); ErrorInput::from(e).context(detail) })??;
        let value: Value = serde_json::from_str(&line).map_err(|e| {
            ErrorInput::from(e).context(
                "Invalid native Preview response; reconnect and observe; input was not replayed",
            )
        })?;
        if value["protocolVersion"] != 1 {
            return Err(ErrorInput::from("Native Preview protocol mismatch")
                .context("reconnect and observe; input was not replayed"));
        }
        if let Some(rejection) = value.get("rejection") {
            let message = rejection
                .get("message")
                .and_then(Value::as_str)
                .filter(|message| !message.trim().is_empty())
                .ok_or("Native Preview rejection has no message")?;
            return Err(crate::agents::tool_rejection(message));
        }
        if let Some(error) = value["error"].as_str() {
            let diagnostic = crate::response::runtime_failure(
                sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
                error,
                &value["diagnostics"],
            );
            return Err(ErrorInput::from(diagnostic)
                .context("Native Preview stopped; reconnect and observe; input was not replayed"));
        }
        value.get("result").cloned().ok_or_else(|| {
            ErrorInput::from("Native Preview result is missing")
                .context("reconnect and observe; input was not replayed")
        })
    }

    pub(super) fn notify_close(&mut self) {
        self.stdin.take();
    }

    pub(super) fn begin_close(&self) -> Result<(), ErrorInput> {
        self.activity
            .as_ref()
            .ok_or("Native channel registration unavailable")?
            .begin_close()
    }

    pub(super) fn wait_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::wait_owned_child(
            self.child
                .as_mut()
                .ok_or("Native Preview child unavailable")?,
            timeout,
        )
    }

    pub(super) fn force_for_exit(&mut self, timeout: Duration) -> Result<bool, ErrorInput> {
        crate::control_plane::process::force_owned_child(
            self.child
                .as_mut()
                .ok_or("Native Preview child unavailable")?,
            timeout,
        )
    }
}

#[cfg(all(test, windows))]
pub(super) fn verify_worker(runtime: &super::runtime::Runtime) -> Result<(), ErrorInput> {
    let bundle = std::env::var_os("SDABLE_TEST_CUA_BUNDLE").ok_or("Missing test worker")?;
    let node = std::env::var_os("SDABLE_TEST_NODE").ok_or("Missing test Node")?;
    let mut worker = NativeChannel::start(
        Path::new(&bundle),
        Path::new(&node),
        &runtime.socket(),
        runtime.pid(),
        None,
    )?;
    // EOF after metadata verification. Never send a desktop operation.
    worker.notify_close();
    if !worker.wait_for_exit(Duration::from_secs(15))? {
        worker.force_for_exit(Duration::from_secs(2))?;
        return Err("CUA metadata worker timed out".into());
    }
    if !worker
        .child
        .as_mut()
        .ok_or("Missing worker")?
        .wait()?
        .success()
    {
        return Err("CUA metadata worker failed".into());
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests;
