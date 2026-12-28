mod resources;

pub(crate) const PROTOCOL_VERSION: u32 = 1;
use crate::preview_bundle::PreviewBundleRegistry;
pub(crate) use resources::{
    close as close_resources, close_scope_resources, runtime_instance, runtime_target,
    scope as resource_scope, unavailable_projection,
};
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{
    AttemptServiceBinding, ProjectServiceDefinition, ServiceBundleReference,
};
use serde_json::{Value, json};
#[cfg(test)]
use std::process::Command;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

pub(crate) fn run_directory(root: &Path, binding: &AttemptServiceBinding) -> PathBuf {
    root.join("attempts").join(native_filesystem::run_component(
        &runtime_instance(binding).run_id,
    ))
}

pub(crate) fn phase(root: &Path, binding: &AttemptServiceBinding) -> Option<String> {
    fs::read_to_string(run_directory(root, binding).join("phase"))
        .ok()
        .filter(|value| {
            matches!(
                value.as_str(),
                "prepare" | "context" | "setup" | "start" | "readiness" | "cleanup"
            )
        })
}

pub(crate) async fn call(
    registry: &PreviewBundleRegistry,
    node: &Path,
    reference: &ServiceBundleReference,
    request: Value,
    timeout: Duration,
) -> Result<Value, ErrorInput> {
    call_owned(registry, node, reference, request, timeout, false).await
}

async fn call_owned(
    registry: &PreviewBundleRegistry,
    node: &Path,
    reference: &ServiceBundleReference,
    mut request: Value,
    timeout: Duration,
    cleanup: bool,
) -> Result<Value, ErrorInput> {
    let guard = registry.service_guard(false)?;
    request
        .as_object_mut()
        .ok_or("Bundle request must be an object")?
        .insert("bundleId".into(), json!(reference.id));
    request["protocolVersion"] = json!(PROTOCOL_VERSION);
    let entry = registry.service_entry(reference)?;
    request
        .as_object_mut()
        .expect("validated request")
        .remove("hostKernel");
    let _kernel = if let Some(reader) = registry.kernel_reader.clone()
        && reference.id == "web"
        && matches!(request["action"].as_str(), Some("start" | "probe"))
        && request["configuration"]["execution"]["kind"] == "appleContainer"
    {
        let marker = entry
            .parent()
            .and_then(Path::parent)
            .ok_or("Invalid Web Preview root")?
            .join("preview-host/managed-kernel-v1");
        if !marker.is_file() {
            return Err("Update Web Preview to use the managed Kata kernel".into());
        }
        let kernel =
            crate::control_plane::blocking::run("Verify shared kernel", move || reader()).await?;
        if let Some((descriptor, _)) = &kernel {
            request["hostKernel"] = descriptor.clone();
        }
        kernel
    } else {
        None
    };
    let workspace = request
        .get("workspace")
        .map(|value| {
            value
                .as_str()
                .filter(|value| !value.is_empty())
                .map(Path::new)
                .ok_or_else(|| protocol_failure("Service execution workspace is invalid"))
        })
        .transpose()?;
    if workspace.is_none()
        && !matches!(
            request["action"].as_str(),
            Some("schema" | "templates" | "template" | "validate")
        )
    {
        return Err(protocol_failure(
            "Service runtime execution requires its bound workspace",
        ));
    }
    let command = registry
        .service_command(node, &[entry.into_os_string()], workspace, cleanup)
        .await?;
    let output = bundle_output(command, &request, node, timeout, guard, cleanup).await?;
    if let Ok(envelope) = serde_json::from_slice::<Value>(&output.stdout) {
        if envelope["protocolVersion"] == PROTOCOL_VERSION {
            if request["action"] == "validate" {
                if let Some(rejection) = envelope.get("rejection") {
                    let message = rejection
                        .get("message")
                        .and_then(Value::as_str)
                        .filter(|message| !message.trim().is_empty())
                        .ok_or("Service Bundle rejection has no message")?;
                    return Err(match rejection.get("data") {
                        Some(data) => crate::agents::tool_rejection_data(message, data.clone()),
                        None => crate::agents::tool_rejection(message),
                    });
                }
            }
            if let Some(summary) = envelope["error"].as_str() {
                return Err(crate::response::runtime_failure(
                    sdable_core::error::ErrorScope::named("previewIntegrationProtocol"),
                    summary,
                    &envelope["diagnostics"],
                )
                .into());
            }
        }
    }
    if !output.status.success() {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Service Bundle failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let envelope: Value = serde_json::from_slice(&output.stdout).map_err(|e| {
        let detail = format!("Invalid Service Bundle result: {e}");
        ErrorInput::from(e).context(detail)
    })?;
    if envelope["protocolVersion"] != PROTOCOL_VERSION {
        return Err("Service Bundle protocol mismatch".into());
    }
    envelope
        .get("result")
        .cloned()
        .ok_or_else(|| "Service Bundle result is missing".into())
}

fn protocol_failure(message: &str) -> ErrorInput {
    sdable_core::error::ErrorScope::named("previewIntegrationProtocol")
        .message(message)
        .into()
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous workspace/Provider owner on a dedicated thread"
)]
pub(crate) fn call_blocking(
    registry: &PreviewBundleRegistry,
    node: &Path,
    reference: &ServiceBundleReference,
    request: Value,
    timeout: Duration,
) -> Result<Value, ErrorInput> {
    tauri::async_runtime::block_on(call(registry, node, reference, request, timeout))
}

#[expect(
    clippy::disallowed_methods,
    reason = "The existing native-control cleanup worker bridges to its leased process operation."
)]
pub(crate) fn call_cleanup_blocking(
    registry: &PreviewBundleRegistry,
    node: &Path,
    reference: &ServiceBundleReference,
    request: Value,
    timeout: Duration,
) -> Result<Value, ErrorInput> {
    tauri::async_runtime::block_on(call_owned(
        registry, node, reference, request, timeout, true,
    ))
}

pub(crate) fn execute_blocking(
    registry: &PreviewBundleRegistry,
    root: &Path,
    node: &Path,
    binding: &AttemptServiceBinding,
    service: &ProjectServiceDefinition,
    action: &str,
    arguments: Value,
    dependencies: Value,
) -> Result<Value, ErrorInput> {
    if matches!(action, "query" | "refresh") {
        let available = registry.service_entry(&service.bundle).and_then(|_| {
            if node.is_file() {
                Ok(())
            } else {
                Err("Configured Node runtime is unavailable".into())
            }
        });
        if let Err(error) = available {
            return resources::unavailable_projection(root, binding, error);
        }
    }
    execute_with(
        registry,
        root,
        binding,
        service,
        action,
        arguments,
        dependencies,
        |request| {
            call_blocking(
                registry,
                node,
                &service.bundle,
                request,
                crate::preview_startup::call_budget(
                    action,
                    &json!({"timeoutSeconds":service.timeout_seconds}),
                ),
            )
        },
    )
}

pub(crate) fn execute_with(
    registry: &PreviewBundleRegistry,
    root: &Path,
    binding: &AttemptServiceBinding,
    service: &ProjectServiceDefinition,
    action: &str,
    arguments: Value,
    dependencies: Value,
    transport: impl FnOnce(Value) -> Result<Value, ErrorInput>,
) -> Result<Value, ErrorInput> {
    if action == "remove" {
        return Err(
            "Service remove is unsupported; final deletion belongs to the Attempt runtime owner"
                .into(),
        );
    }
    let scope = resources::scope(root, binding);
    scope.validate_identity()?;
    if matches!(action, "shutdown" | "stop") {
        let stopped = close_resources(root, binding, action != "shutdown")?;
        return Ok(json!({"state": if stopped {"stopped"} else {"stopping"}, "endpoint":null}));
    }
    let _guard = registry.service_guard(false)?;
    let directory = &scope.run_directory;
    if action == "start" {
        service.validate().map_err(ErrorInput::source)?;
        registry.service_entry(&service.bundle)?;
        if crate::resource_owner::inspect(directory)?.is_some_and(|view| {
            view.generation == scope.generation()
                && view.phase == crate::resource_owner::ResourcePhase::Stopped
        }) {
            return Err(
                "Stopped Preview generation cannot be replayed; explicitly start a new generation"
                    .into(),
            );
        }
        let existing_owner = crate::resource_owner::inspect(directory)?.is_some();
        if existing_owner {
            freeze_start_configuration(directory, service)?;
        } else {
            if let Err(primary) = resources::context(root, binding, true) {
                let mut primary =
                    sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                        .capture(primary);
                match crate::resource_owner::inspect(directory) {
                    Ok(None) => {
                        if let Err(handling) =
                            crate::resource_owner::cleanup_unpublished_scope(&scope)
                        {
                            primary.handling_failed(
                                sdable_core::error::ErrorScope::named("errorHandlingFailed")
                                    .capture(handling),
                            );
                        }
                    }
                    Ok(Some(_)) => {}
                    Err(handling) => primary.handling_failed(
                        sdable_core::error::ErrorScope::named("errorHandlingFailed")
                            .capture(handling),
                    ),
                }
                return Err(primary.into());
            }
            freeze_start_configuration(directory, service)?;
        }
    }
    let context = resources::context(root, binding, action == "start")?;
    let action = if action == "start" {
        match crate::resource_owner::observe(&context.resource_ticket)?.phase {
            crate::resource_owner::ResourcePhase::Spawned => "query",
            crate::resource_owner::ResourcePhase::Stopped => return Err(
                "Stopped Preview generation cannot be replayed; explicitly start a new generation"
                    .into(),
            ),
            crate::resource_owner::ResourcePhase::Prepared => action,
        }
    } else {
        action
    };

    let request = json!({"protocolVersion":PROTOCOL_VERSION,"bundleId":service.bundle.id,"action":action,"configuration":service.configuration.configuration,
        "runId":scope.run_id(),"serviceId":binding.service_id,
        "runtimeRoot":root,"runDirectory":directory,"progressPath":directory.join("phase"),"workspace":binding.worktree_path,"dependencies":dependencies,"arguments":arguments,
        "resourceContext":context});
    transport(request)
}

pub(crate) fn occupied_bundle_ids(
    root: &Path,
) -> Result<std::collections::BTreeSet<String>, ErrorInput> {
    let attempts = root.join("attempts");
    let entries = match fs::read_dir(&attempts) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(error) => {
            return Err(
                ErrorInput::from(error).context("Could not read Preview resource directory")
            );
        }
    };
    let mut occupied = std::collections::BTreeSet::new();
    for entry in entries {
        let directory = entry.map_err(ErrorInput::from)?.path();
        if !directory.is_dir() {
            continue;
        }
        let frozen = directory.join("service.json");
        let metadata = match fs::symlink_metadata(&frozen) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(ErrorInput::from(error)),
        };
        if !metadata.is_file() {
            return Err("Frozen Service resource is not a file".into());
        }
        if crate::resource_owner::inspect(&directory)?.is_some()
            && crate::resource_owner::observe_run_settled(&directory)?
        {
            continue;
        }
        let service: ProjectServiceDefinition =
            serde_json::from_slice(&fs::read(frozen).map_err(ErrorInput::from)?)
                .map_err(ErrorInput::from)?;
        occupied.insert(service.bundle.id.clone());
    }
    Ok(occupied)
}

fn is_settled(directory: &Path) -> Result<bool, ErrorInput> {
    if crate::resource_owner::inspect(directory)?.is_some() {
        return crate::resource_owner::run_settled(directory);
    }
    Ok(false)
}

fn freeze_start_configuration(
    directory: &Path,
    service: &ProjectServiceDefinition,
) -> Result<(), ErrorInput> {
    use sdable_core::managed_storage::{PublicationMode, WriterLease, publish_bytes};
    let frozen = directory.join("service.json");
    let settled = directory.join("settled.json");
    let lease = WriterLease::try_acquire(&frozen).map_err(ErrorInput::from)?;
    let stopped = is_settled(directory)?;
    if frozen.exists() && !stopped {
        let previous: ProjectServiceDefinition =
            serde_json::from_slice(&fs::read(&frozen).map_err(ErrorInput::from)?)
                .map_err(ErrorInput::from)?;
        if previous != *service {
            return Err("Frozen Service configuration changed; stop Preview before starting with new configuration".into());
        }
    } else {
        let bytes = serde_json::to_vec(service).map_err(ErrorInput::from)?;
        publish_bytes(
            &lease,
            &frozen,
            &bytes,
            if frozen.exists() {
                PublicationMode::Replace
            } else {
                PublicationMode::CreateNew
            },
        )
        .map_err(ErrorInput::from)?;
    }
    match fs::remove_file(&settled) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod isolation_tests;
#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/service_bundle_tests.rs"]
pub(crate) mod tests;

async fn bundle_output<L: Send + 'static>(
    mut command: std::process::Command,
    request: &Value,
    node: &Path,
    timeout: Duration,
    guard: L,
    cleanup: bool,
) -> Result<std::process::Output, ErrorInput> {
    #[cfg(unix)]
    let _ = node;
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let input = serde_json::to_vec(request).map_err(ErrorInput::from)?;
    #[cfg(windows)]
    let relay = crate::resource_owner::LaunchRelay::setup(&mut command, request, node)?;
    let pending = crate::control_plane::process::output_with_lease_async(
        command,
        Some(input),
        timeout,
        "Service Bundle",
        guard,
        cleanup,
    );
    #[cfg(unix)]
    let output = pending.await?;
    #[cfg(windows)]
    let output = if let Some(relay) = relay {
        tokio::pin!(pending);
        tokio::select! {
            output = &mut pending => output?,
            served = relay.serve() => {
                let output = pending.await?;
                served.map_err(ErrorInput::from)?;
                output
            }
        }
    } else {
        pending.await?
    };
    Ok(output)
}

#[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
#[allow(
    clippy::disallowed_methods,
    reason = "Isolated contract executable joins its bounded test command"
)]
pub fn run_web_contract() -> i32 {
    use std::io::{Read, Write};
    let execute = || -> Result<i32, ErrorInput> {
        let mut args = std::env::args_os().skip(2);
        let node = PathBuf::from(args.next().ok_or("Missing Node fixture")?);
        let entry = PathBuf::from(args.next().ok_or("Missing staged entry")?);
        let mut input = Vec::new();
        std::io::stdin().take(1024 * 1024).read_to_end(&mut input)?;
        let request: Value = serde_json::from_slice(&input).map_err(ErrorInput::from)?;
        if !matches!(request["bundleId"].as_str(), Some("web" | "tauri")) || !node.is_absolute() || !entry.is_absolute() {
            return Err("Invalid staged Web fixture".into());
        }
        let mut command = std::process::Command::new(&node);
        command.arg(entry);
        eprintln!("Web contract received");
        let output = tauri::async_runtime::block_on(bundle_output(
            command,
            &request,
            &node,
            Duration::from_secs(35),
            (),
            false,
        ))?;
        eprintln!("Web contract joined");
        std::io::stdout().write_all(&output.stdout)?;
        Ok(output.status.code().unwrap_or(1))
    };
    match execute() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Web contract failed: {}", e.as_error());
            1
        }
    }
}
