mod display;

use crate::resource_owner::ResourceScope;
use crate::service_bundle::runtime_target;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::AttemptServiceBinding;
use sdable_core::runtime_instance::RuntimeTarget;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Clone, Default)]
pub(crate) struct BrowserWorkers(
    Arc<Mutex<BTreeMap<String, Arc<Mutex<Option<Worker>>>>>>,
    Arc<AtomicBool>,
    Arc<Mutex<BTreeMap<String, Arc<Mutex<BrowserViewState>>>>>,
);

struct BrowserViewState {
    basis: RuntimeTarget,
    latest: Option<Result<serde_json::Value, crate::response::AppError>>,
    terminal: bool,
    displays: display::Displays,
}

fn validate_browser_scope(
    binding: &AttemptServiceBinding,
    scope: &ResourceScope,
) -> Result<(), ErrorInput> {
    let root = scope
        .run_directory
        .parent()
        .and_then(Path::parent)
        .ok_or("Invalid Preview browser run directory")?;
    if crate::service_bundle::resource_scope(root, binding) != *scope {
        return Err("Preview browser resource does not belong to this runtime".into());
    }
    crate::resource_owner::validate_active(scope)
}

fn view_failure(detail: &str, diagnostics: &serde_json::Value) -> crate::response::AppError {
    crate::response::runtime_failure(
        sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
        detail,
        diagnostics,
    )
}

struct Worker {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    responses: mpsc::Receiver<Result<String, ErrorInput>>,
    reader: Option<crate::control_plane::process::ProcessReader>,
    basis: RuntimeTarget,
    activity: Option<crate::control_plane::process::ProcessActivityGuard>,
    view: Arc<Mutex<BrowserViewState>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = close_reader_view(Ok(()), &self.view);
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrowserTool {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

pub(crate) fn tools() -> Vec<BrowserTool> {
    serde_json::from_str(include_str!(
        "../../../../packages/preview-contracts/src/browser-tools.json"
    ))
    .expect("built Playwright MCP catalog")
}

impl BrowserWorkers {
    pub(crate) fn clear(&self) {
        if self.1.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut workers) = self.0.lock() {
            workers.clear();
        }
        if let Ok(mut views) = self.2.lock() {
            views.clear();
        }
    }

    pub(crate) fn begin_exit(&self) {
        self.1.store(true, Ordering::Release);
    }

    pub(crate) fn resume_after_exit(&self) {
        self.1.store(false, Ordering::Release);
    }

    pub(crate) fn call(
        &self,
        capture: &Path,
        node: &Path,
        binding: &AttemptServiceBinding,
        resource_scope: &ResourceScope,
        output: &Path,
        initial_url: &str,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, ErrorInput> {
        if self.1.load(Ordering::Acquire) {
            return Err("Preview browser is closing for app exit".into());
        }
        let basis = runtime_target(binding)?;
        basis.instance.validate()?;
        let key = basis.instance.run_id.clone();
        let slot = self
            .0
            .lock()
            .map_err(|_| "Preview browser map poisoned")?
            .entry(key.clone())
            .or_default()
            .clone();
        let mut slot = slot.try_lock().map_err(|_| "Preview browser is busy")?;
        validate_browser_scope(binding, resource_scope)?;
        let reconnect = matches!(
            request.get("kind").and_then(serde_json::Value::as_str),
            Some("observe" | "view")
        );
        if let Some(worker) = slot.as_ref() {
            let previous = &worker.basis.instance;
            if reconnect
                && previous.project_id == basis.instance.project_id
                && previous.generation != basis.instance.generation
            {
                slot.take();
            } else {
                worker.basis.validate_current(&basis)?;
            }
        }
        if slot.is_none() && !reconnect {
            return Err("Preview browser has no live observation; reconnect or take a screenshot before input".into());
        }
        if slot.is_none() {
            let view = Arc::new(Mutex::new(BrowserViewState {
                basis: basis.clone(),
                latest: None,
                terminal: false,
                displays: Default::default(),
            }));
            self.2
                .lock()
                .map_err(|_| "Preview browser view map poisoned")?
                .insert(key, view.clone());
            *slot = Some(Worker::start(
                capture,
                node,
                initial_url,
                output,
                basis,
                view,
                resource_scope,
            )?);
        }
        match slot.as_mut().expect("started").call(request) {
            Ok(result) => result,
            Err(error) => {
                let error = crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
                    error,
                );
                if let Some(worker) = slot.as_ref() {
                    if let Ok(mut view) = worker.view.lock() {
                        view.terminal = true;
                        view.publish(Err(error.clone()));
                    }
                }
                if !self.1.load(Ordering::Acquire) {
                    slot.take();
                }
                Err(error.into())
            }
        }
    }

    pub(crate) fn view(
        &self,
        binding: &AttemptServiceBinding,
    ) -> Result<Option<serde_json::Value>, ErrorInput> {
        let basis = runtime_target(binding)?;
        let views = self
            .2
            .lock()
            .map_err(|_| "Preview browser view map poisoned")?;
        let view = views
            .get(&basis.instance.run_id)
            .ok_or("Preview browser is not connected; open the view explicitly")?;
        let view = view
            .lock()
            .map_err(|_| "Preview browser view lock poisoned")?;
        view.basis.validate_current(&basis)?;
        match &view.latest {
            Some(Ok(value)) => Ok(Some(value.clone())),
            Some(Err(error)) => Err(error.clone().into()),
            None => Ok(None),
        }
    }

    pub(crate) fn close_instance(
        &self,
        instance: &sdable_core::runtime::ServiceRuntimeRef,
        force: bool,
    ) -> Result<bool, ErrorInput> {
        let key = instance.run_id();
        let slot = self
            .0
            .lock()
            .map_err(|_| "Preview browser map poisoned")?
            .get(&key)
            .cloned();
        let Some(slot) = slot else { return Ok(true) };
        let mut held = match slot.try_lock() {
            Ok(held) => held,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err("Preview browser worker lock poisoned".into());
            }
        };
        let Some(worker) = held.as_mut() else {
            return Ok(true);
        };
        if !force {
            worker
                .activity
                .as_ref()
                .ok_or("Preview browser registration unavailable")?
                .begin_close()?;
        }
        worker.stdin.take();
        let child = worker
            .child
            .as_mut()
            .ok_or("Preview browser child unavailable")?;
        let done = if force {
            crate::control_plane::process::force_owned_child(child, Duration::from_secs(2))?
        } else {
            crate::control_plane::process::wait_owned_child(child, Duration::from_secs(2))?
        };
        if !done {
            return Ok(false);
        }
        held.take();
        drop(held);
        let mut map = self.0.lock().map_err(|_| "Preview browser map poisoned")?;
        if map
            .get(&key)
            .is_some_and(|current| Arc::ptr_eq(current, &slot))
        {
            map.remove(&key);
            self.2
                .lock()
                .map_err(|_| "Preview browser view map poisoned")?
                .remove(&key);
        }
        Ok(true)
    }
}

impl Worker {
    fn start(
        capture: &Path,
        node: &Path,
        endpoint: &str,
        output: &Path,
        basis: RuntimeTarget,
        view: Arc<Mutex<BrowserViewState>>,
        resource_scope: &ResourceScope,
    ) -> Result<Self, ErrorInput> {
        let script = capture.join("browser.mjs");
        if !script.is_file() {
            return Err("Installed Web Preview bundle does not provide Playwright MCP; install the updated bundle".into());
        }
        let temporary = resource_scope.run_directory.join("browser-tmp");
        std::fs::create_dir_all(&temporary).map_err(ErrorInput::from)?;
        let mut command = crate::resource_owner::protocol_command(node.as_os_str());
        command
            .arg(script)
            .arg(endpoint)
            .arg(output)
            .env("PLAYWRIGHT_BROWSERS_PATH", "0")
            .env("TMPDIR", &temporary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let (mut child, activity) =
            crate::resource_owner::spawn_protocol(&mut command, resource_scope).map_err(|e| {
                let detail = format!("could not start Playwright MCP: {e}", e = e.as_error());
                e.context(detail)
            })?;
        let Some(stdin) = child.stdin.take() else {
            crate::control_plane::process::retire_owned_child(child, activity);
            return Err("browser stdin unavailable".into());
        };
        let Some(stdout) = child.stdout.take() else {
            drop(stdin);
            crate::control_plane::process::retire_owned_child(child, activity);
            return Err("browser stdout unavailable".into());
        };
        let (sender, responses) = mpsc::sync_channel(1);
        let mut worker = Self {
            child: Some(child),
            stdin: Some(stdin),
            responses,
            reader: None,
            basis,
            activity: Some(activity),
            view: view.clone(),
        };
        let completed = sender.clone();
        let completed_view = view.clone();
        worker.reader = Some(
            crate::control_plane::process::start_owned_reader_with_settlement(
                worker.activity.as_ref().expect("owned browser worker"),
                "previewBrowserStdout",
                move || {
                    for line in BufReader::new(stdout).lines() {
                        let line = line.map_err(|error| {
                            sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                                .source(error)
                        })?;
                        match serde_json::from_str::<serde_json::Value>(&line) {
                            Ok(value)
                                if value["protocolVersion"] == 1 && value["event"] == "view" =>
                            {
                                if let Ok(mut state) = view.lock() {
                                    if !state.terminal {
                                        state.publish(Ok(value["view"].clone()));
                                    }
                                }
                            }
                            Ok(value)
                                if value["protocolVersion"] == 1
                                    && value["event"] == "unavailable" =>
                            {
                                let error = view_failure(
                                    value["error"]
                                        .as_str()
                                        .unwrap_or("Preview browser is unavailable"),
                                    &value["diagnostics"],
                                );
                                if let Ok(mut state) = view.lock() {
                                    if !state.terminal {
                                        state.publish(Err(error));
                                    }
                                }
                            }
                            _ => {
                                if sender.send(Ok(line)).is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    Ok(())
                },
                move |outcome| settle_reader(outcome, &completed_view, &completed),
            )?,
        );
        Ok(worker)
    }
    fn call(
        &mut self,
        request: serde_json::Value,
    ) -> Result<Result<serde_json::Value, ErrorInput>, ErrorInput> {
        if let Some(error) = self.reader.as_ref().and_then(|reader| reader.failure()) {
            return Err(error.context(
                "Preview browser reader failed; input was not replayed; reconnect and observe",
            ));
        }
        if self
            .reader
            .as_ref()
            .is_some_and(|reader| reader.is_finished())
        {
            return Err(close_reader_view(Ok(()), &self.view).into());
        }
        let stdin = self.stdin.as_mut().ok_or("Preview browser is closing")?;
        writeln!(stdin, "{}", request)
            .and_then(|_| stdin.flush())
            .map_err(|e| {
                let detail = format!("Preview browser stopped before accepting request: {e}");
                ErrorInput::from(e).context(detail)
            })?;
        let line = self.responses.recv_timeout(Duration::from_secs(60)).map_err(|e| { let detail = format!("Preview browser response failed ({e}); input was not replayed; reconnect and observe"); ErrorInput::from(e).context(detail) })??;
        let value: serde_json::Value = serde_json::from_str(&line).map_err(|error| {
            ErrorInput::from(error).context(
                "Invalid Preview browser response; input was not replayed; reconnect and observe",
            )
        })?;
        if value["protocolVersion"].as_u64() != Some(1) {
            return Err("Web Preview browser protocol is incompatible; install the updated Web Bundle; input was not replayed".into());
        }
        if let Some(error) = value.get("error").and_then(serde_json::Value::as_str) {
            let fatal = value.get("fatal").and_then(serde_json::Value::as_bool) == Some(true);
            let summary = if fatal {
                format!("{error}; input was not replayed; reconnect and observe")
            } else {
                error.to_string()
            };
            let diagnostic = crate::response::runtime_failure(
                sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
                &summary,
                &value["diagnostics"],
            );
            if fatal {
                return Err(diagnostic.into());
            }
            return Ok(Err(diagnostic.into()));
        }
        Ok(Ok(value.get("result").cloned().ok_or_else(|| {
            ErrorInput::from("Preview browser returned no result")
                .context("input was not replayed; reconnect and observe")
        })?))
    }
}

fn settle_reader(
    outcome: Result<(), ErrorInput>,
    view: &Mutex<BrowserViewState>,
    responses: &mpsc::SyncSender<Result<String, ErrorInput>>,
) -> Result<(), ErrorInput> {
    let error = close_reader_view(outcome, view);
    let _ = responses.try_send(Err(error.into()));
    Ok(())
}

fn close_reader_view(
    outcome: Result<(), ErrorInput>,
    view: &Mutex<BrowserViewState>,
) -> crate::response::AppError {
    let mut state = view
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if state.terminal
        && let Some(Err(error)) = &state.latest
    {
        return error.clone();
    }
    let error = match outcome {
        Err(error) => crate::response::transport_error(
            sdable_core::error::ErrorScope::named("previewResourceManagementFailed"),
            error,
        ),
        Ok(()) => match &state.latest {
            Some(Err(error)) => error.clone(),
            _ => sdable_core::error::ErrorScope::named("previewResourceManagementFailed").message(
                "Preview browser disconnected; input was not replayed; reconnect and observe",
            ),
        },
    };
    state.terminal = true;
    state.publish(Err(error.clone()));
    error
}

#[cfg(test)]
mod tests;
