use crate::{
    preview_provider::PreviewProviderRegistry,
    workspace_tilt::{BUNDLE_ROOT_ENV, RunSpec, read_binding},
};
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{AttemptPreviewStatus, AttemptServiceBinding, ServiceRuntimeState};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
static STOP: AtomicBool = AtomicBool::new(false);

fn require_bundle_root(root: Option<&Path>) -> Result<&Path, ErrorInput> {
    root.filter(|path| path.is_absolute()).ok_or_else(|| {
        sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
            .message("Workspace worker requires an absolute shared Preview Bundle directory")
            .into()
    })
}

fn provider_registry(
    runtime_root: &Path,
    bundle_root: Option<&Path>,
    configuration: &crate::application_configuration::ApplicationConfiguration,
) -> Result<PreviewProviderRegistry, ErrorInput> {
    let providers = PreviewProviderRegistry::from_bundle_root(
        runtime_root.to_owned(),
        require_bundle_root(bundle_root)?.to_owned(),
        configuration.delivery.preview(configuration.environment),
    );
    Ok(providers)
}
extern "C" fn stop_signal(_: i32) {
    STOP.store(true, Ordering::Release);
}

pub fn run_if_requested() -> Option<i32> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.get(1).map(String::as_str) != Some("--sdable-workspace-worker") {
        return None;
    }
    let result = run(&args);
    Some(match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}", error = error.as_error());
            1
        }
    })
}
fn publish(
    spec: &RunSpec,
    binding: &AttemptServiceBinding,
    lease: &sdable_core::managed_storage::WriterLease,
) -> Result<(), ErrorInput> {
    let path = spec.directory.join(format!("{}.json", binding.service_id));
    let bytes = serde_json::to_vec(binding).map_err(ErrorInput::from)?;
    use sdable_core::managed_storage::PublicationMode;
    let mode = match fs::symlink_metadata(&path) {
        Ok(_) => PublicationMode::Replace,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => PublicationMode::CreateNew,
        Err(error) => return Err(ErrorInput::from(error)),
    };
    sdable_core::managed_storage::publish_bytes(lease, &path, &bytes, mode)
        .map_err(ErrorInput::from)
}

fn finish_operation<F>(
    binding: &mut AttemptServiceBinding,
    result: Result<(), ErrorInput>,
    failure_kind: sdable_core::runtime::ServiceFailureKind,
    publish_result: F,
) -> Result<(), ErrorInput>
where
    F: FnOnce(&AttemptServiceBinding) -> Result<(), ErrorInput>,
{
    let result = result.map_err(|error| {
        ErrorInput::from(
            sdable_core::error::ErrorScope::named("previewServiceStartupFailed").capture(error),
        )
    });
    binding.state = if result.is_ok() {
        ServiceRuntimeState::Stopped
    } else {
        ServiceRuntimeState::Failed
    };
    binding.endpoint = None;
    binding.failure_kind = result.as_ref().err().map(|_| failure_kind);
    binding.last_error = result
        .as_ref()
        .err()
        .map(|error| error.as_error().to_string());
    binding.diagnostic = result
        .as_ref()
        .err()
        .map(|error| crate::response::diagnostic("previewServiceStartupFailed", error.clone()));
    if let Some(preview) = binding.preview.as_mut() {
        preview.endpoint = None;
        preview.state = if result.is_ok() {
            AttemptPreviewStatus::Stopped
        } else {
            AttemptPreviewStatus::Failed
        };
        preview.error = binding.last_error.clone();
        preview.diagnostic = binding.diagnostic.clone();
    }
    if let Err(error) = publish_result(binding) {
        let handling = sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error);
        return Err(match result {
            Err(primary) => ErrorInput::combined(
                "Service result could not be published",
                vec![primary, handling.into()],
            ),
            Ok(()) => handling.into(),
        });
    }
    result
}

fn run(args: &[String]) -> Result<(), ErrorInput> {
    let configuration = crate::application_configuration::ApplicationConfiguration::embedded()
        .map_err(ErrorInput::from)?;
    let path = Path::new(args.get(2).ok_or("missing run spec")?);
    let spec: RunSpec = serde_json::from_slice(&fs::read(path).map_err(ErrorInput::from)?)
        .map_err(ErrorInput::from)?;
    if path.parent() != Some(spec.directory.as_path()) {
        return Err("run spec directory mismatch".into());
    }
    let id = args.get(3).ok_or("missing service id")?;
    if id == "workspace-prepare" {
        use sdable_core::runtime::WorkspacePreparationStatus;
        if !matches!(
            spec.preparation.status,
            WorkspacePreparationStatus::Succeeded | WorkspacePreparationStatus::Skipped
        ) || spec.bindings.iter().any(|binding| {
            binding.project_id != spec.preparation.project_id
                || binding.attempt_id != spec.preparation.attempt_id
                || binding.worktree_path != spec.preparation.workspace
        }) {
            return Err("Workspace preparation receipt is not valid for this Attempt".into());
        }
        println!("Using successful Attempt workspace preparation receipt");
        return Ok(());
    }
    let service = spec
        .services
        .iter()
        .find(|service| service.id.as_str() == id)
        .ok_or("service not in Attempt basis")?;
    let mut binding = spec
        .bindings
        .iter()
        .find(|binding| binding.service_id == service.id)
        .cloned()
        .ok_or("binding not in Attempt basis")?;
    if args.get(4).map(String::as_str) == Some("ready") {
        return if read_binding(&spec.directory, id)?.state == ServiceRuntimeState::Ready {
            Ok(())
        } else {
            Err("service is not ready".into())
        };
    }
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGTERM, stop_signal as *const () as usize);
        libc::signal(libc::SIGINT, stop_signal as *const () as usize);
    }
    let lease = sdable_core::managed_storage::WriterLease::try_acquire(
        &spec.directory.join(format!("{}.json", binding.service_id)),
    )
    .map_err(ErrorInput::from)?;
    binding.state = ServiceRuntimeState::Starting;
    publish(&spec, &binding, &lease)?;
    let bundle_root = std::env::var_os(BUNDLE_ROOT_ENV).map(std::path::PathBuf::from);
    let providers =
        match provider_registry(&spec.runtime_root, bundle_root.as_deref(), &configuration) {
            Ok(providers) => providers,
            Err(error) => {
                return finish_operation(
                    &mut binding,
                    Err(error),
                    sdable_core::runtime::ServiceFailureKind::StartFailed,
                    |binding| publish(&spec, binding, &lease),
                );
            }
        };
    let mut failure_kind = sdable_core::runtime::ServiceFailureKind::StartFailed;
    let result: Result<_, ErrorInput> = (|| {
        let environment = environment(&spec, service)?;
        let started = providers.start_blocking(&binding, service, &environment, &spec.node)?;
        if started.state != ServiceRuntimeState::Ready {
            return Err(
                "Service start has not reached readiness; reconcile before retrying".into(),
            );
        }
        failure_kind = sdable_core::runtime::ServiceFailureKind::ProcessExited;
        binding.state = ServiceRuntimeState::Ready;
        binding.endpoint = started.endpoint.clone();
        binding.resource_ref = started.native_surface_ref.clone();
        binding.observations = started.observations;
        if let Some(preview) = binding.preview.as_mut() {
            preview.capabilities = providers.capabilities(service)?;
            preview.state = AttemptPreviewStatus::Ready;
            preview.endpoint = started.endpoint;
            preview.native_surface_ref = started.native_surface_ref;
        }
        publish(&spec, &binding, &lease)?;
        while !STOP.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(500));
            if STOP.load(Ordering::Acquire) {
                break;
            }
            let observed = providers.refresh_blocking(&binding, service, &spec.node)?;
            let preparing = observed.state == ServiceRuntimeState::Starting;
            if !matches!(
                observed.state,
                ServiceRuntimeState::Ready | ServiceRuntimeState::Starting
            ) {
                return Err("service exited unexpectedly".into());
            }
            binding.state = if preparing {
                ServiceRuntimeState::Starting
            } else {
                ServiceRuntimeState::Ready
            };
            binding.endpoint = observed.endpoint.clone();
            binding.resource_ref = observed.native_surface_ref.clone();
            binding.observations = observed.observations;
            binding.last_error = observed.material_error.clone();
            binding.diagnostic = observed.material_diagnostic.clone();
            if let Some(preview) = binding.preview.as_mut() {
                preview.state = if preparing {
                    AttemptPreviewStatus::Preparing
                } else {
                    AttemptPreviewStatus::Ready
                };
                if observed.material_error.is_none() {
                    preview.capabilities = providers.capabilities(service)?;
                }
                preview.error = observed.material_error.clone();
                preview.diagnostic = observed.material_diagnostic.clone();
                preview.endpoint = observed.endpoint;
                preview.native_surface_ref = observed.native_surface_ref;
            }
            publish(&spec, &binding, &lease)?;
        }
        Ok(())
    })();
    let cleanup = providers.stop(&binding);
    if cleanup.is_err() {
        failure_kind = sdable_core::runtime::ServiceFailureKind::CleanupFailed;
    }
    let result = if STOP.load(Ordering::Acquire) {
        cleanup
    } else {
        match (result, cleanup) {
            (Err(primary), Err(secondary)) => Err(ErrorInput::combined(
                "Service operation and cleanup failed",
                vec![primary, secondary],
            )),
            (Err(error), _) | (_, Err(error)) => Err(error),
            (Ok(()), Ok(())) => Ok(()),
        }
    };
    finish_operation(&mut binding, result, failure_kind, |binding| {
        publish(&spec, binding, &lease)
    })
}

fn environment(
    spec: &RunSpec,
    service: &sdable_core::runtime::ProjectServiceDefinition,
) -> Result<serde_json::Value, ErrorInput> {
    let bindings = service
        .depends_on_service_ids
        .iter()
        .map(|id| read_binding(&spec.directory, id.as_str()))
        .collect::<Result<Vec<_>, _>>()?;
    if bindings
        .iter()
        .any(|binding| binding.state != ServiceRuntimeState::Ready)
    {
        return Err("dependency is not ready".into());
    }
    serde_json::to_value(bindings).map_err(ErrorInput::from)
}

#[cfg(test)]
mod tests;
