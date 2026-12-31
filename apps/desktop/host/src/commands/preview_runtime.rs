use sdable_core::error::ErrorInput;
pub(super) fn ensure_registered_project(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<(), ErrorInput> {
    if state
        .execution_registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?
        .is_removing(project_id)
    {
        return Err("Project removal is pending; new work is closed".into());
    }
    let registry = state.registry.lock()?;
    if registry
        .projects()
        .iter()
        .any(|project| &project.id == project_id)
    {
        if state
            .project_data
            .lock()
            .map_err(|_| "Project data lock poisoned")?
            .get(project_id)
            .is_some_and(|active| active.is_active())
        {
            Ok(())
        } else {
            Err("Project data is unavailable; inspect its startup diagnostic".into())
        }
    } else {
        Err("project is not registered".into())
    }
}

pub(super) fn runtime_attempt(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
) -> Result<sdable_core::authority::AttemptRecord, ErrorInput> {
    ensure_registered_project(state, project_id)?;
    let attempt = state.change.authority.read_owned(project_id, |authority| {
        authority
            .attempt(attempt_id)
            .map_err(ErrorInput::from)?
            .ok_or_else(|| "attempt is not registered".into())
    })?;
    if &attempt.project_id != project_id {
        return Err("attempt belongs to another project".into());
    }
    if attempt.state != sdable_core::authority::AttemptState::Bound {
        return Err("attempt worktree is not bound".into());
    }
    Ok(attempt)
}

pub(super) fn preview_runtime_attempt(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
) -> Result<sdable_core::authority::AttemptRecord, ErrorInput> {
    let reference = runtime_attempt(state, project_id, attempt_id)?;
    let runtime = load_change_runtime(state, project_id, &reference.change_id)?;
    runtime.preview_attempt(attempt_id).cloned().ok_or_else(|| {
        "Preview requires the current bound Attempt without cleanup, commit, integration or runtime integrity blockers".into()
    })
}

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(super) fn preview_provider_node(state: &RegistryState) -> Result<PathBuf, ErrorInput> {
    Ok(node_execution_basis_blocking(state)?.command)
}

pub(super) fn resolve_preview_binding(
    runtime: &sdable_core::runtime::RuntimeStore,
    attempt_id: &sdable_core::authority::AttemptId,
    requested_service_id: Option<&str>,
) -> Result<sdable_core::runtime::AttemptServiceBinding, ErrorInput> {
    select_preview_binding(
        current_preview_bindings(runtime, attempt_id),
        requested_service_id,
    )
}

pub(super) fn current_preview_bindings(
    runtime: &sdable_core::runtime::RuntimeStore,
    attempt: &sdable_core::authority::AttemptId,
) -> Vec<sdable_core::runtime::AttemptServiceBinding> {
    runtime
        .bindings_for_attempt(attempt)
        .into_iter()
        .filter(|binding| is_current_preview_binding(runtime, binding))
        .collect()
}

fn is_current_preview_binding(
    runtime: &sdable_core::runtime::RuntimeStore,
    binding: &sdable_core::runtime::AttemptServiceBinding,
) -> bool {
    binding.preview.is_some()
        && runtime.binding_is_current(binding)
        && runtime
            .runtime_basis(&binding.attempt_id)
            .is_some_and(|basis| {
                basis.effective_services.iter().any(|service| {
                    service.id == binding.service_id && service.presentation.is_some()
                })
            })
}

pub(super) fn project_preview_binding(
    runtime: &sdable_core::runtime::RuntimeStore,
    mut binding: sdable_core::runtime::AttemptServiceBinding,
) -> sdable_core::runtime::AttemptServiceBinding {
    if !is_current_preview_binding(runtime, &binding) {
        binding.preview = None;
    }
    binding
}

pub(super) fn project_preview_bindings(
    runtime: &sdable_core::runtime::RuntimeStore,
    bindings: Vec<sdable_core::runtime::AttemptServiceBinding>,
) -> Vec<sdable_core::runtime::AttemptServiceBinding> {
    bindings
        .into_iter()
        .map(|binding| project_preview_binding(runtime, binding))
        .collect()
}

fn select_preview_binding(
    mut previews: Vec<sdable_core::runtime::AttemptServiceBinding>,
    requested_service_id: Option<&str>,
) -> Result<sdable_core::runtime::AttemptServiceBinding, ErrorInput> {
    if let Some(requested) = requested_service_id {
        let service_id = sdable_core::runtime::ServiceId::parse(requested)
            .map_err(|error| agents::tool_rejection(error.to_string()))?;
        return previews
            .into_iter()
            .find(|binding| binding.service_id == service_id)
            .ok_or_else(|| {
                agents::tool_rejection("requested service has no Preview in this Attempt")
            });
    }
    match previews.len() {
        0 => Err(agents::tool_rejection(
            "Attempt has no observable Preview service",
        )),
        1 => Ok(previews.remove(0)),
        _ => Err(agents::tool_rejection(
            "Attempt has multiple Preview services; serviceId is required",
        )),
    }
}

pub(super) fn basis_service(
    runtime: &sdable_core::runtime::RuntimeStore,
    binding: &sdable_core::runtime::AttemptServiceBinding,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    if !runtime.binding_is_current(binding) {
        return Err("service binding does not belong to the current Attempt runtime basis".into());
    }
    runtime
        .runtime_basis(&binding.attempt_id)
        .and_then(|basis| {
            basis
                .effective_services
                .into_iter()
                .find(|service| service.id == binding.service_id)
        })
        .ok_or_else(|| "service is missing from the Attempt runtime basis".into())
}

pub(super) fn binding_retains_only_history(
    runtime: &sdable_core::runtime::RuntimeStore,
    binding: &sdable_core::runtime::AttemptServiceBinding,
) -> bool {
    binding.state == sdable_core::runtime::ServiceRuntimeState::Stopped
        && runtime.runtime_basis(&binding.attempt_id).is_some()
        && !runtime.binding_is_current(binding)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewBundleStatusWithUsage {
    #[serde(flatten)]
    status: crate::preview_bundle::PreviewBundleStatus,
    in_use: bool,
}

fn with_bundle_usage(
    statuses: Vec<crate::preview_bundle::PreviewBundleStatus>,
    occupied: &std::collections::BTreeSet<String>,
) -> Vec<PreviewBundleStatusWithUsage> {
    statuses
        .into_iter()
        .map(|status| PreviewBundleStatusWithUsage {
            in_use: occupied.contains(&status.id),
            status,
        })
        .collect()
}

fn one_bundle_with_usage(
    status: crate::preview_bundle::PreviewBundleStatus,
    occupied: &std::collections::BTreeSet<String>,
) -> PreviewBundleStatusWithUsage {
    with_bundle_usage(vec![status], occupied)
        .into_iter()
        .next()
        .expect("one Bundle status")
}

#[cfg(test)]
mod bundle_usage_response_tests {
    use super::*;

    #[test]
    fn status_serializes_required_in_use_field() {
        let root = tempfile::tempdir().unwrap();
        let status = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
            root.path().join("bundles"),
            crate::application_configuration::test_preview_configuration(),
        )
        .read_list()
        .into_iter()
        .next()
        .unwrap();
        let value = serde_json::to_value(one_bundle_with_usage(
            status,
            &std::collections::BTreeSet::from(["web".to_string()]),
        ))
        .unwrap();
        assert_eq!(value["id"], "web");
        assert_eq!(value["inUse"], true);
        assert_eq!(value["cleanupPending"], false);
    }
}

#[tauri::command(root = "crate")]
pub async fn list_preview_bundles(
    state: State<'_, RegistryState>,
) -> Result<Vec<PreviewBundleStatusWithUsage>, crate::response::CommandError> {
    crate::command_error_scope!("list_preview_bundles", async {
        let occupied = crate::control_plane::preview::occupied_bundle_ids(&state)?;
        Ok(with_bundle_usage(
            state
                .preview_providers
                .bundles()
                .list_cached(
                    &node_runtime_configuration(&state)?
                        .execution_status()
                        .unwrap_or_else(|_| sdable_core::node_runtime::unchecked_node_status(None)),
                )
                .await?,
            &occupied,
        ))
    })
}

#[tauri::command(root = "crate")]
pub async fn reveal_preview_bundle_directory(
    state: State<'_, RegistryState>,
    bundle_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("reveal_preview_bundle_directory", async {
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let path = state
            .preview_providers
            .bundles()
            .read_list()
            .into_iter()
            .find(|bundle| bundle.id == id.as_str() && bundle.installed)
            .and_then(|bundle| bundle.installed_path)
            .ok_or_else(|| "Preview Bundle is not installed")?;
        let path = std::path::Path::new(&path);
        if !path.is_dir() {
            return Err("Preview Bundle directory does not exist".into());
        }
        super::project_semantics_registry::reveal_path(path).await
    })
}

#[tauri::command(root = "crate")]
pub async fn check_preview_bundles(
    state: State<'_, RegistryState>,
) -> Result<Vec<PreviewBundleStatusWithUsage>, crate::response::CommandError> {
    crate::command_error_scope!("check_preview_bundles", async {
        let providers = state.preview_providers.clone();
        let node = super::execution_readiness::read_runtime_for_state_async(&state)
            .await?
            .node;
        let statuses = providers.bundles().list(&node).await?;
        let occupied = crate::control_plane::preview::occupied_bundle_ids(&state)?;
        Ok(with_bundle_usage(statuses, &occupied))
    })
}

#[tauri::command(root = "crate")]
pub async fn install_preview_bundle(
    state: State<'_, RegistryState>,
    bundle_id: String,
) -> Result<PreviewBundleStatusWithUsage, crate::response::CommandError> {
    crate::command_error_scope!("install_preview_bundle", async {
        let bundles = state.preview_providers.bundles().for_delivery(&state.app_handle)?;
        let node = super::execution_readiness::read_runtime_for_state_async(&state)
            .await?
            .node;
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let occupied = crate::control_plane::preview::occupied_bundle_ids(&state)?;
        let status = bundles.install(id, &node).await?;
        Ok(one_bundle_with_usage(status, &occupied))
    })
}

#[tauri::command(root = "crate")]
pub async fn upgrade_preview_bundle(
    state: State<'_, RegistryState>,
    bundle_id: String,
) -> Result<PreviewBundleStatusWithUsage, crate::response::CommandError> {
    crate::command_error_scope!("upgrade_preview_bundle", async {
        let bundles = state.preview_providers.bundles().for_delivery(&state.app_handle)?;
        let node = super::execution_readiness::read_runtime_for_state_async(&state)
            .await?
            .node;
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let occupied = crate::control_plane::preview::occupied_bundle_ids(&state)?;
        let app = state.app_handle.clone();
        let status = bundles.upgrade(id, &node, |id| {
                let current = crate::control_plane::preview::occupied_bundle_ids(
                    &app.state::<RegistryState>(),
                )?;
                if current.contains(id.as_str()) {
                    return Err("Bundle is referenced by an unsettled Preview run; stop or recover it before upgrading".into());
                }
                Ok(())
            }).await?;
        Ok(one_bundle_with_usage(status, &occupied))
    })
}

#[tauri::command(root = "crate")]
pub async fn uninstall_preview_bundle(
    state: State<'_, RegistryState>,
    bundle_id: String,
) -> Result<PreviewBundleStatusWithUsage, crate::response::CommandError> {
    crate::command_error_scope!("uninstall_preview_bundle", async {
        let bundles = state.preview_providers.bundles().for_delivery(&state.app_handle)?;
        let node = sdable_core::node_runtime::unchecked_node_status(None);
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let app = state.app_handle.clone();
        let status = bundles.uninstall(id, &node, |id| {
                let occupied = crate::control_plane::preview::occupied_bundle_ids(
                    &app.state::<RegistryState>(),
                )?;
                if occupied.contains(id.as_str()) {
                    return Err("Bundle is referenced by an unsettled Preview run; stop or recover it before uninstalling".into());
                }
                Ok(())
            }).await?;
        Ok(PreviewBundleStatusWithUsage {
            status,
            in_use: false,
        })
    })
}

#[tauri::command(root = "crate")]
pub async fn retry_preview_bundle_cleanup(
    state: State<'_, RegistryState>,
    bundle_id: String,
) -> Result<PreviewBundleStatusWithUsage, crate::response::CommandError> {
    crate::command_error_scope!("retry_preview_bundle_cleanup", async {
        let bundles = state.preview_providers.bundles().for_delivery(&state.app_handle)?;
        let node = sdable_core::node_runtime::unchecked_node_status(None);
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let status = bundles.retry_cleanup(id, &node).await?;
        let occupied = crate::control_plane::preview::occupied_bundle_ids(&state)?;
        Ok(one_bundle_with_usage(status, &occupied))
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectServiceReadiness {
    checks: Vec<sdable_core::checks::CheckItem>,
    service_id: sdable_core::runtime::ServiceId,
    ready: bool,
    reason: Option<String>,
    qualified_target_ref: Option<String>,
}

#[tauri::command(root = "crate")]
pub async fn get_project_service_readiness(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<ProjectServiceReadiness>, crate::response::CommandError> {
    crate::command_error_scope!("get_project_service_readiness", async {
        let app = state.app_handle.clone();
        crate::control_plane::blocking::run("Project service readiness", move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)?;
            let snapshot = state.runtime.snapshot(&project_id)?;
            let node_basis = read_runtime_for_state(&state)?.execution_basis;
            Ok(snapshot
                .services(&project_id)
                .into_iter()
                .map(|service| {
                    let qualification = snapshot.setup_qualification(&project_id, &service.id);
                    let qualified = service.has_valid_qualification(
                        qualification.as_ref(),
                        node_basis.as_ref().map(|basis| basis.digest.as_str()),
                    );
                    ProjectServiceReadiness {
                        checks: vec![crate::check_projection::condition(
                            "qualification",
                            service.name.clone(),
                            qualified,
                            "serviceUnqualified",
                            "Service has not passed Setup & Start qualification",
                        )],
                        service_id: service.id,
                        ready: qualified,
                        reason: if !qualified {
                            Some("service has not passed Setup & Start qualification".into())
                        } else {
                            None
                        },
                        qualified_target_ref: qualification.map(|item| item.target_ref),
                    }
                })
                .collect())
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub fn list_attempt_services(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<sdable_core::runtime::AttemptServiceBinding>, crate::response::CommandError> {
    crate::command_error_scope!("list_attempt_services", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        let runtime = state.runtime.snapshot(&project_id)?;
        Ok(project_preview_bindings(
            &runtime,
            runtime.bindings_for_project(&project_id),
        ))
    })
}
#[cfg(test)]
mod projection_tests;

use super::*;
