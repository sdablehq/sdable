use crate::preview_bundle::PreviewBundleRegistry;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{
    AttemptServiceBinding, PreviewServiceObservation, ProjectServiceDefinition,
};
use sdable_core::runtime_instance::RuntimePresentationKind;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStart {
    pub state: sdable_core::runtime::ServiceRuntimeState,
    pub endpoint: Option<String>,
    pub native_surface_ref: Option<String>,
    #[serde(default)]
    pub observations: Vec<PreviewServiceObservation>,
    #[serde(default)]
    pub material_error: Option<String>,
    #[serde(default)]
    pub material_diagnostic: Option<serde_json::Value>,
}

#[derive(Clone)]
pub struct PreviewProviderRegistry {
    runtime_root: PathBuf,
    bundles: PreviewBundleRegistry,
    cua: Option<(
        PathBuf,
        crate::application_configuration::ComponentDeliveryConfiguration,
    )>,
    computer_workers: crate::preview_browser::BrowserWorkers,
    native_sessions: crate::native_preview::NativeSessions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewComputerObservation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_state: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub action_results: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_observation: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_state_error: Option<String>,

    #[serde(default)]
    pub image_width: Option<u32>,
    #[serde(default)]
    pub image_height: Option<u32>,
    #[serde(default)]
    pub webview_window_state: Option<sdable_core::runtime::PreviewWindowState>,
    pub output_path: PathBuf,
    pub url: String,
    pub revision: u64,
}

impl PreviewComputerObservation {
    pub(crate) fn require_target(&self, expected_instance: &str) -> Result<(), ErrorInput> {
        let target = self
            .target_observation
            .as_ref()
            .ok_or("Capture target identity missing")?;
        let pid = target["pid"]
            .as_u64()
            .filter(|pid| *pid > 1)
            .ok_or("Invalid Capture PID")?;
        let window = target["windowId"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or("Invalid Capture window")?;
        if target["instanceKey"].as_str() != Some(expected_instance)
            || self.url != format!("tauri://pid/{pid}/window/{window}")
            || target["supervisorPid"].as_u64().unwrap_or(0) <= 1
            || target["observedAtMs"].as_u64().unwrap_or(0) == 0
            || ["startedAt", "supervisorStartedAt", "executablePath"]
                .iter()
                .any(|key| {
                    target[key]
                        .as_str()
                        .is_none_or(|value| value.trim().is_empty())
                })
        {
            return Err("Capture target identity does not match the managed instance".into());
        }
        Ok(())
    }
}

impl PreviewProviderRegistry {
    pub(crate) fn new(
        runtime_root: PathBuf,
        config: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Self {
        Self::from_bundle_root(runtime_root.clone(), runtime_root.join("bundles"), config)
    }

    pub(crate) fn from_bundle_root(
        runtime_root: PathBuf,
        bundle_root: PathBuf,
        config: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Self {
        let mut bundles =
            PreviewBundleRegistry::from_configuration(bundle_root.clone(), config.clone());
        if crate::base_component::kata::SUPPORTED {
            // Detached workers open only locally installed, signed receipts.
            let mut verification = config;
            verification.catalog_url.clear();
            bundles.kernel_reader = Some(std::sync::Arc::new(move || {
                let owner = crate::base_component::ManagedComponent::kata(
                    &bundle_root,
                    verification.clone(),
                )?;
                Ok(owner
                    .acquire_kernel()?
                    .map(|kernel| (kernel.descriptor, kernel.lease)))
            }));
        }
        Self {
            cua: None,
            bundles,
            runtime_root,
            computer_workers: crate::preview_browser::BrowserWorkers::default(),
            native_sessions: crate::native_preview::NativeSessions::default(),
        }
    }

    pub(crate) fn with_components(
        mut self,
        management_root: &Path,
        config: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Self {
        self.cua = Some((management_root.to_path_buf(), config));
        self
    }

    fn acquire_cua(&self) -> Result<crate::base_component::cua::Driver, ErrorInput> {
        let (root, config) = self.cua.as_ref().ok_or("Host components are unavailable")?;
        crate::base_component::ManagedComponent::cua_from_configuration(root, config.clone())?
            .acquire()
    }

    pub(crate) fn with_runtime_root(&self, runtime_root: PathBuf) -> Self {
        Self {
            runtime_root,
            ..self.clone()
        }
    }

    pub fn capabilities(
        &self,
        service: &ProjectServiceDefinition,
    ) -> Result<sdable_core::runtime::PreviewCapabilities, ErrorInput> {
        if service.presentation.is_none() {
            return Ok(Default::default());
        }
        self.bundles.service_capabilities(&service.bundle)
    }

    pub fn invalidate_node_runtime(&self) {
        self.bundles.invalidate_observations();
        self.computer_workers.clear();
        self.native_sessions.clear();
    }

    pub fn bundles(&self) -> &PreviewBundleRegistry {
        &self.bundles
    }

    pub fn phase(&self, binding: &AttemptServiceBinding) -> Option<String> {
        crate::service_bundle::phase(&self.runtime_root, binding)
    }

    pub(crate) fn start_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        dependencies: &serde_json::Value,
        node: &Path,
    ) -> Result<ProviderStart, ErrorInput> {
        self.service_call_blocking(
            node,
            binding,
            service,
            "start",
            serde_json::json!({}),
            dependencies.clone(),
        )
    }
    pub(crate) fn refresh_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
    ) -> Result<ProviderStart, ErrorInput> {
        self.service_call_blocking(
            node,
            binding,
            service,
            "query",
            serde_json::json!({}),
            serde_json::json!([]),
        )
    }
    pub(crate) fn observe_without_material(
        &self,
        binding: &AttemptServiceBinding,
        error: ErrorInput,
    ) -> Result<ProviderStart, ErrorInput> {
        serde_json::from_value(crate::service_bundle::unavailable_projection(
            &self.runtime_root,
            binding,
            error,
        )?)
        .map_err(ErrorInput::from)
    }

    fn service_call_blocking<T: for<'de> Deserialize<'de>>(
        &self,
        node: &Path,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        action: &str,
        arguments: serde_json::Value,
        dependencies: serde_json::Value,
    ) -> Result<T, ErrorInput> {
        let execute = |arguments| {
            crate::service_bundle::execute_blocking(
                &self.bundles,
                &self.runtime_root,
                node,
                binding,
                service,
                action,
                arguments,
                dependencies.clone(),
            )
        };
        let result = if service.presentation == Some(RuntimePresentationKind::NativeWindow)
            && matches!(action, "computer" | "nativeTool")
        {
            let bundle = self.bundles.service_root(&service.bundle)?;
            crate::service_bundle::execute_with(
                &self.bundles,
                &self.runtime_root,
                binding,
                service,
                action,
                arguments,
                dependencies,
                |request| {
                    self.native_sessions.call(
                        &bundle,
                        node,
                        binding,
                        &crate::service_bundle::resource_scope(&self.runtime_root, binding),
                        request,
                        self.bundles.service_guard(false)?,
                    )
                },
            )?
        } else if service.presentation == Some(RuntimePresentationKind::NativeWindow)
            && action == "capture"
        {
            let _guard = self.bundles.service_guard(false)?;
            self.bundles.service_root(&service.bundle)?;
            let driver = self.acquire_cua()?;
            let resource_scope = crate::service_bundle::resource_scope(&self.runtime_root, binding);
            crate::native_preview::with_runtime(&driver.path, Some(&resource_scope), |socket| {
                let mut arguments = arguments.clone();
                arguments
                    .as_object_mut()
                    .ok_or("Native action must be an object")?
                    .insert("nativeDriverSocket".into(), serde_json::json!(socket));
                execute(arguments)
            })?
        } else {
            execute(arguments)?
        };
        serde_json::from_value(result).map_err(ErrorInput::from)
    }

    pub fn logs(
        &self,
        binding: &AttemptServiceBinding,
        cursors: &std::collections::BTreeMap<String, crate::runtime_log::LogCursor>,
    ) -> Vec<crate::runtime_log::LogBatch> {
        let sources = vec![(
            "process-group combined",
            attempt_directory(&self.runtime_root, binding).join("runtime.log"),
        )];
        let mut batches: Vec<_> = sources
            .into_iter()
            .map(|(source, path)| {
                crate::runtime_log::service_batch(&path, source, cursors.get(source))
            })
            .collect();
        batches.extend(crate::workspace_tilt::logs(
            &self.runtime_root,
            binding,
            cursors,
        ));
        batches
    }

    pub(crate) fn present_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
    ) -> Result<(), ErrorInput> {
        if service.presentation != Some(RuntimePresentationKind::NativeWindow) {
            return Err("Web Preview has no native window".into());
        }
        #[cfg(windows)]
        {
            let (scope, _) = self.native_policy_blocking(binding, service, node)?;
            let owner = crate::service_bundle::resource_scope(&self.runtime_root, binding);
            let job = crate::resource_owner::active_job(&owner.ticket())?;
            job.present_input_window(
                scope["pid"]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or("Missing window owner")?,
                scope["startedAt"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    .ok_or("Missing window generation")?,
                scope["windowId"]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or("Missing input window")?,
            )?;
            Ok(())
        }
        #[cfg(not(windows))]
        self.service_call_blocking::<serde_json::Value>(
            node,
            binding,
            service,
            "present",
            serde_json::json!({}),
            serde_json::json!([]),
        )
        .map(|_| ())
    }
    pub fn stop(&self, binding: &AttemptServiceBinding) -> Result<(), ErrorInput> {
        if self.close_resources(binding, true)? {
            Ok(())
        } else {
            Err("Preview resources are still closing; retry after the owner settles".into())
        }
    }

    pub(crate) fn stop_for_exit(
        &self,
        binding: &AttemptServiceBinding,
        force: bool,
    ) -> Result<bool, ErrorInput> {
        self.begin_exit();
        self.close_resources(binding, force)
    }

    fn close_resources(
        &self,
        binding: &AttemptServiceBinding,
        force: bool,
    ) -> Result<bool, ErrorInput> {
        self.close_scope(
            &crate::service_bundle::resource_scope(&self.runtime_root, binding),
            force,
        )
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The existing Preview owner joins all three close workers and retains typed failures without inferring resources stopped."
    )]
    pub(crate) fn close_scope(
        &self,
        resource: &crate::resource_owner::ResourceScope,
        force: bool,
    ) -> Result<bool, ErrorInput> {
        let instance = sdable_core::runtime::ServiceRuntimeRef::new(
            sdable_core::authority::AttemptId::from(resource.attempt_id.clone()),
            sdable_core::runtime::ServiceId::parse(&resource.service_id)
                .map_err(ErrorInput::message)?,
        );
        let results = std::thread::scope(|scope| {
            let browser = scope.spawn(|| self.computer_workers.close_instance(&instance, force));
            let native = scope.spawn(|| self.native_sessions.close_instance(&instance, force));
            let service =
                scope.spawn(|| crate::service_bundle::close_scope_resources(resource, force));
            [
                ("close_browser_resources", browser),
                ("close_native_resources", native),
                ("close_service_resources", service),
            ]
            .map(|(operation, worker)| {
                worker
                    .join()
                    .map_err(|payload| {
                        ErrorInput::from(crate::response::unwind::panic_failure(operation, payload))
                    })
                    .and_then(std::convert::identity)
            })
        });
        let mut stopped = true;
        let mut errors = Vec::new();
        for result in results {
            match result {
                Ok(done) => stopped &= done,
                Err(error) => errors.push(error),
            }
        }
        let directory = &resource.run_directory;
        if resource.record_path.exists() {
            let mode = if force {
                crate::resource_owner::CloseMode::Explicit
            } else {
                crate::resource_owner::CloseMode::Normal
            };
            match crate::resource_owner::close_helpers(resource, mode).and_then(|helpers| {
                crate::resource_owner::run_settled(&directory).map(|all| helpers && all)
            }) {
                Ok(done) => stopped &= done,
                Err(error) => errors.push(error),
            }
        }
        if errors.is_empty() {
            Ok(stopped)
        } else {
            Err(ErrorInput::combined(
                "Preview resources could not close",
                errors,
            ))
        }
    }

    pub(crate) fn resume_after_exit(&self) {
        self.computer_workers.resume_after_exit();
        self.native_sessions.resume_after_exit();
    }

    pub(crate) fn begin_exit(&self) {
        self.computer_workers.begin_exit();
        self.native_sessions.begin_exit();
    }

    pub(crate) fn capture_to_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
        output: &Path,
        #[cfg(windows)] write_pending: impl FnOnce(&[u8]) -> Result<(), ErrorInput>,
    ) -> Result<PreviewComputerObservation, ErrorInput> {
        let mut observation = match service.presentation {
            Some(RuntimePresentationKind::EmbeddedWeb) => {
                let observation = self.computer_blocking(
                    binding,
                    service,
                    node,
                    serde_json::json!({"action":"capture"}),
                )?;
                #[cfg(windows)]
                write_pending(&fs::read(&observation.output_path)?)?;
                #[cfg(not(windows))]
                fs::copy(&observation.output_path, output).map_err(ErrorInput::from)?;
                observation
            }
            Some(RuntimePresentationKind::NativeWindow) => {
                #[cfg(windows)]
                let observation = {
                    let (scope, _) = self.native_policy_blocking(binding, service, node)?;
                    self.native_sessions.capture_once(
                        self.acquire_cua()?,
                        &self.bundles.service_root(&service.bundle)?,
                        node,
                        binding,
                        &crate::service_bundle::resource_scope(&self.runtime_root, binding),
                        &scope,
                        self.bundles.service_guard(false)?,
                        output,
                        write_pending,
                    )?
                };
                #[cfg(not(windows))]
                let observation = self.service_call_blocking::<PreviewComputerObservation>(node, binding, service, "capture", serde_json::json!({ "runtimeRoot": self.runtime_root, "instanceKey": instance_key(binding), "outputPath": output }), serde_json::json!([]))?;
                observation.require_target(&instance_key(binding))?;
                if !output.is_file() {
                    return Err("Tauri Preview provider completed without an image".into());
                }
                observation
            }
            _ => return Err("Service does not provide Preview capture".into()),
        };
        observation.output_path = output.to_owned();
        Ok(observation)
    }

    #[cfg(windows)]
    pub(crate) fn interrupt_native_control(
        &self,
        instance: &sdable_core::runtime::ServiceRuntimeRef,
        lease: &str,
    ) {
        let key = format!(
            "{}::{}",
            instance.attempt_id.as_str(),
            instance.service_id.as_str()
        );
        self.native_sessions.interrupt(&key, lease);
    }

    pub(crate) fn release_native_control_blocking(
        &self,
        instance: &sdable_core::runtime::ServiceRuntimeRef,
        node: &Path,
        lease_id: &str,
        begin_control: bool,
    ) -> Result<(), ErrorInput> {
        let run_id = format!(
            "{}::{}",
            instance.attempt_id.as_str(),
            instance.service_id.as_str()
        );
        // Windows owns the private driver and indicator in the Host. Releasing
        // their lease must also work after Node or the bundle has disappeared.
        #[cfg(windows)]
        {
            let _ = node;
            if begin_control {
                if !self.native_sessions.close_instance(instance, true)? {
                    return Err("Previous Preview control has not exited".into());
                }
                return Ok(());
            }
            self.native_sessions.stop_owned(&run_id, lease_id)
        }
        #[cfg(not(windows))]
        {
            if begin_control {
                self.native_sessions.stop(&run_id);
            } else {
                self.native_sessions.stop_owned(&run_id, lease_id);
            }
            let directory = self
                .runtime_root
                .join("attempts")
                .join(native_filesystem::run_component(&run_id));
            let service: ProjectServiceDefinition = serde_json::from_slice(
                &fs::read(directory.join("service.json")).map_err(ErrorInput::from)?,
            )
            .map_err(ErrorInput::from)?;
            let owner = crate::resource_owner::inspect(&directory)?
                .ok_or("Native control release requires its recorded resource owner")?;
            let scope =
                crate::resource_owner::scope_for_ticket(&crate::resource_owner::ResourceTicket {
                    record_path: directory.join("resource-owner.json"),
                    generation: owner.generation,
                })?;
            let call = if begin_control {
                crate::service_bundle::call_blocking
            } else {
                crate::service_bundle::call_cleanup_blocking
            };
            call(
                &self.bundles,
                node,
                &service.bundle,
                serde_json::json!({
                    "protocolVersion":1,"action":"releaseComputer","configuration":service.configuration.configuration,
                    "runtimeRoot":self.runtime_root,"runDirectory":directory,"runId":run_id,"workspace":scope.workspace,
                    "arguments":{"controlLease":lease_id,"beginControl":begin_control}
                }),
                std::time::Duration::from_secs(30),
            )?;
            Ok(())
        }
    }

    pub(crate) fn native_policy_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
    ) -> Result<(serde_json::Value, serde_json::Value), ErrorInput> {
        if service.presentation != Some(RuntimePresentationKind::NativeWindow) {
            return Err(crate::agents::tool_rejection(
                "Cua tools require a native Preview",
            ));
        }
        let scope: serde_json::Value = self.service_call_blocking(
            node,
            binding,
            service,
            "nativeScope",
            serde_json::json!({}),
            serde_json::json!([]),
        )?;
        #[cfg(windows)]
        let scope = {
            let owner = crate::service_bundle::resource_scope(&self.runtime_root, binding);
            crate::native_preview::capabilities::bind_active_window(scope, &owner)?
        };
        let output = attempt_directory(&self.runtime_root, binding).join("computer");
        fs::create_dir_all(&output).map_err(ErrorInput::from)?;
        let manifest = crate::native_preview::capabilities::manifest(&scope, &output)?;
        Ok((scope, manifest))
    }

    pub(crate) fn authorize_native(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
        lease: &str,
        scope: &serde_json::Value,
        manifest: &serde_json::Value,
        change_name: &str,
        on_loss: Box<dyn FnOnce() + Send>,
    ) -> Result<(), ErrorInput> {
        #[cfg(not(windows))]
        drop(on_loss);
        let current = self.native_policy_blocking(binding, service, node)?;
        if &current.0 != scope || &current.1 != manifest {
            return Err("Native scope changed during authorization; reconnect".into());
        }
        self.native_sessions.authorize(
            self.acquire_cua()?,
            &self.bundles.service_root(&service.bundle)?,
            node,
            binding,
            &crate::service_bundle::resource_scope(&self.runtime_root, binding),
            lease,
            scope,
            manifest,
            self.bundles.service_guard(false)?,
            change_name,
            #[cfg(windows)]
            on_loss,
        )
    }

    pub(crate) fn native_request_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, ErrorInput> {
        if service.presentation != Some(RuntimePresentationKind::NativeWindow) {
            return Err(crate::agents::tool_rejection(
                "Cua tools require a native Preview",
            ));
        }
        self.service_call_blocking(
            node,
            binding,
            service,
            "nativeTool",
            request,
            serde_json::json!([]),
        )
    }

    pub(crate) fn computer_blocking(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
        mut action: serde_json::Value,
    ) -> Result<PreviewComputerObservation, ErrorInput> {
        let created_at_ms = now_ms()?;
        let output_path = attempt_directory(&self.runtime_root, binding)
            .join("computer")
            .join(format!("observation-{created_at_ms}.png"));
        fs::create_dir_all(output_path.parent().expect("observation has parent"))
            .map_err(ErrorInput::from)?;
        retain_recent_observations(output_path.parent().expect("observation has parent"), 31)?;
        action
            .as_object_mut()
            .ok_or_else(|| "Preview Computer action must be an object")?
            .insert(
                "outputPath".into(),
                serde_json::to_value(&output_path).map_err(ErrorInput::from)?,
            );
        if matches!(
            service.presentation,
            Some(RuntimePresentationKind::EmbeddedWeb)
        ) {
            let action_kind = action
                .get("action")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("screenshot");
            if !matches!(action_kind, "screenshot" | "capture") {
                return Err("Web Preview uses the browser_* Playwright MCP tools for input".into());
            }
            return serde_json::from_value(self.browser_request(
                binding,
                service,
                node,
                serde_json::json!({"kind": if action_kind == "capture" { "capture" } else { "observe" }, "outputPath": output_path}),
            )?)
            .map_err(ErrorInput::from);
        }
        let observation: PreviewComputerObservation = self.service_call_blocking(
            node,
            binding,
            service,
            "computer",
            action,
            serde_json::json!([]),
        )?;
        if observation.url.starts_with("tauri://") {
            observation.require_target(&instance_key(binding))?;
        }
        Ok(observation)
    }

    pub(crate) fn browser_request(
        &self,
        binding: &AttemptServiceBinding,
        service: &ProjectServiceDefinition,
        node: &Path,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, ErrorInput> {
        if service.presentation != Some(RuntimePresentationKind::EmbeddedWeb) {
            return Err(crate::agents::tool_rejection(
                "Connect a Web Preview before using browser tools",
            ));
        }
        let initial_url = binding
            .endpoint
            .as_deref()
            .ok_or("Web Preview has no endpoint")?
            .to_string();
        let output = attempt_directory(&self.runtime_root, binding).join("computer");
        self.computer_workers.call(
            &self.bundles.service_root(&service.bundle)?.join("capture"),
            node,
            binding,
            &crate::service_bundle::resource_scope(&self.runtime_root, binding),
            &output,
            &initial_url,
            request,
        )
    }

    pub(crate) fn browser_view(
        &self,
        binding: &AttemptServiceBinding,
    ) -> Result<Option<serde_json::Value>, ErrorInput> {
        self.computer_workers.view(binding)
    }

    pub(crate) fn browser_workers(&self) -> &crate::preview_browser::BrowserWorkers {
        &self.computer_workers
    }
}

fn instance_key(binding: &AttemptServiceBinding) -> String {
    format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id.as_str()
    )
}
fn attempt_directory(root: &Path, binding: &AttemptServiceBinding) -> PathBuf {
    root.join("attempts")
        .join(native_filesystem::run_component(&instance_key(binding)))
}

fn now_ms() -> Result<u64, ErrorInput> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(ErrorInput::from)?
        .as_millis() as u64)
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod capture_state_tests;

fn retain_recent_observations(directory: &Path, retain: usize) -> Result<(), ErrorInput> {
    let mut files = fs::read_dir(directory)
        .map_err(ErrorInput::from)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("observation-") && name.ends_with(".png"))
        })
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    files.sort();
    let remove = files.len().saturating_sub(retain);
    for path in files.into_iter().take(remove) {
        fs::remove_file(path).map_err(ErrorInput::from)?;
    }
    Ok(())
}

#[cfg(test)]
mod temporary_observation_tests;
