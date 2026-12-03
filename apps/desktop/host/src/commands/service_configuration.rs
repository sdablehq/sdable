use super::*;
use sdable_core::error::ErrorInput;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceConfigurationInput {
    pub name: String,
    pub bundle_id: String,
    pub configuration: serde_json::Value,
}

pub(super) async fn resolve_configuration_input_with_node(
    bundles: &crate::preview_bundle::PreviewBundleRegistry,
    node: &std::path::Path,
    input: ServiceConfigurationInput,
    dependency_ids: Vec<sdable_core::runtime::ServiceId>,
) -> Result<sdable_core::runtime::ProjectServiceConfiguration, ErrorInput> {
    let id = crate::preview_bundle::PreviewBundleId::parse_input(&input.bundle_id)?;
    let mut configuration = sdable_core::runtime::ProjectServiceConfiguration {
        format_version: 1,
        name: input.name,
        bundle: bundles.service_reference(id)?,
        configuration: input.configuration,
        depends_on_service_ids: dependency_ids,
        presentation: None,
        timeout_seconds: 0,
    };
    super::service_material::validate_bundle_configuration_with_node(
        bundles,
        node,
        &mut configuration,
    )
    .await?;
    Ok(configuration)
}

#[tauri::command(root = "crate")]
pub fn list_project_services(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<sdable_core::runtime::ProjectServiceDefinition>, crate::response::CommandError> {
    crate::command_error_scope!("list_project_services", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        Ok(state.runtime.snapshot(&project_id)?.services(&project_id))
    })
}

#[tauri::command(root = "crate")]
pub async fn save_project_service(
    app: tauri::AppHandle,
    project_id: String,
    service_id: Option<String>,
    service: ServiceConfigurationInput,
    expected_revision: Option<u64>,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, crate::response::CommandError> {
    crate::command_error_scope!("save_project_service", async {
        let state = app.state::<RegistryState>();
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        let service =
            save_service_configuration(&state, &project_id, service_id, service, expected_revision)
                .await?;
        emit_preview_projection_invalidation(&state, &project_id);
        Ok(service)
    })
}

#[tauri::command(root = "crate")]
pub fn connect_project_service_dependency(
    state: State<'_, RegistryState>,
    project_id: String,
    service_id: String,
    dependency_service_id: String,
    expected_revision: u64,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, crate::response::CommandError> {
    crate::command_error_scope!("connect_project_service_dependency", {
        change_service_dependency(
            &state,
            &ProjectId::from(project_id),
            service_id,
            dependency_service_id,
            expected_revision,
            true,
        )
    })
}

#[tauri::command(root = "crate")]
pub fn disconnect_project_service_dependency(
    state: State<'_, RegistryState>,
    project_id: String,
    service_id: String,
    dependency_service_id: String,
    expected_revision: u64,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, crate::response::CommandError> {
    crate::command_error_scope!("disconnect_project_service_dependency", {
        change_service_dependency(
            &state,
            &ProjectId::from(project_id),
            service_id,
            dependency_service_id,
            expected_revision,
            false,
        )
    })
}

pub(super) fn change_service_dependency(
    state: &RegistryState,
    project_id: &ProjectId,
    service_id: String,
    dependency_service_id: String,
    expected_revision: u64,
    connect: bool,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    ensure_registered_project(state, project_id)?;
    let id = sdable_core::runtime::ServiceId::parse(service_id).map_err(agents::tool_rejection)?;
    let dependency = sdable_core::runtime::ServiceId::parse(dependency_service_id)
        .map_err(agents::tool_rejection)?;
    let service = state.runtime.update_store(project_id, |store| {
        if connect {
            store.connect_service_dependency(project_id, &id, dependency, expected_revision)
        } else {
            store.disconnect_service_dependency(project_id, &id, dependency, expected_revision)
        }
        .map_err(ErrorInput::source)
    })?;
    emit_preview_projection_invalidation(state, project_id);
    Ok(service)
}

#[tauri::command(root = "crate")]
pub fn delete_project_service(
    state: State<'_, RegistryState>,
    project_id: String,
    service_id: String,
) -> Result<Vec<sdable_core::runtime::ProjectServiceDefinition>, crate::response::CommandError> {
    crate::command_error_scope!("delete_project_service", {
        let project_id = ProjectId::from(project_id);
        ensure_registered_project(&state, &project_id)?;
        let service_id =
            sdable_core::runtime::ServiceId::parse(service_id).map_err(agents::tool_rejection)?;
        let services = state.runtime.update_store(&project_id, |next| {
            next.remove_service(&project_id, &service_id)
                .map_err(ErrorInput::source)?;
            Ok(next.services(&project_id))
        })?;
        emit_preview_projection_invalidation(&state, &project_id);
        Ok(services)
    })
}

#[tauri::command(root = "crate")]
pub fn get_change_runtime_selection(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
) -> Result<Option<sdable_core::runtime::ChangeRuntimeSelection>, crate::response::CommandError> {
    crate::command_error_scope!("get_change_runtime_selection", {
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        let project = state.change.authority.read_owned(&project_id, |authority| {
            authority
                .change(&project_id, &change_id)
                .map(|change| change.project_id)
                .map_err(ErrorInput::from)
        })?;
        let runtime = state.runtime.snapshot(&project_id)?;
        let node = if runtime
            .configured_change_services(&project, &change_id)
            .map_err(ErrorInput::source)?
            .is_empty()
        {
            None
        } else {
            read_runtime_for_state(&state)?.execution_basis
        };
        runtime
            .effective_selection(
                &project,
                &change_id,
                node.as_ref().map(|basis| basis.digest.as_str()),
            )
            .map(Some)
            .map_err(ErrorInput::source)
    })
}

#[tauri::command(root = "crate")]
pub async fn set_change_runtime_selection(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    selected_service_ids: Option<Vec<String>>,
    expected_revision: u64,
) -> Result<sdable_core::runtime::ChangeRuntimeSelection, crate::response::CommandError> {
    crate::command_error_scope!("set_change_runtime_selection", async {
        let project_id = ProjectId::from(project_id);
        let change_id = sdable_core::authority::ChangeId::from(change_id);
        let read_app = app.clone();
        let read_project = project_id.clone();
        let read_change = change_id.clone();
        let next = crate::control_plane::blocking::run(
            "Change runtime selection observation",
            move || {
                let state = read_app.state::<RegistryState>();
                ensure_registered_project(&state, &read_project)?;
                require_change_capability(
                    "Edit Runtime Selection",
                    load_change_runtime(&state, &read_project, &read_change)?
                        .capabilities
                        .edit_runtime_selection,
                )?;
                state.runtime.snapshot(&read_project)
            },
        )
        .await?;
        let state = app.state::<RegistryState>();
        let needs_node = !next.services(&project_id).is_empty()
            && selected_service_ids
                .as_ref()
                .is_none_or(|ids| !ids.is_empty());
        let node_basis = if needs_node {
            super::execution_readiness::read_runtime_for_state_async(&state)
                .await?
                .execution_basis
        } else {
            None
        };
        let current_revision = next
            .selection(&change_id)
            .map_or(0, |selection| selection.revision);
        if current_revision != expected_revision {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "runtime selection revision conflict: expected {expected_revision}, current {current_revision}"
            )));
        }
        let proposed = sdable_core::runtime::ChangeRuntimeSelection {
            inherit_project_defaults: selected_service_ids.is_none(),
            project_id: project_id.clone(),
            change_id: change_id.clone(),
            selected_service_ids: selected_service_ids
                .unwrap_or_default()
                .into_iter()
                .map(|value| {
                    sdable_core::runtime::ServiceId::parse(value).map_err(agents::tool_rejection)
                })
                .collect::<Result<Vec<_>, _>>()?,
            revision: current_revision + 1,
            updated_at_ms: now_ms(),
        };
        let current_effective = next
            .selection(&change_id)
            .map(|selection| next.resolve_selection(&selection))
            .transpose()
            .map_err(ErrorInput::source)?
            .unwrap_or_default()
            .into_iter()
            .map(|service| service.id)
            .collect::<std::collections::BTreeSet<_>>();
        let mut effective_proposed = proposed.clone();
        if proposed.inherit_project_defaults {
            effective_proposed.selected_service_ids = next
                .ready_default_service_ids(
                    &project_id,
                    node_basis.as_ref().map(|basis| basis.digest.as_str()),
                )
                .map_err(ErrorInput::source)?;
        }
        for service in next
            .resolve_selection(&effective_proposed)
            .map_err(ErrorInput::source)?
        {
            if current_effective.contains(&service.id) {
                continue;
            }
            super::service_material::resolve_current_service(&state, &service).await?;
            let qualified = service.has_valid_qualification(
                next.setup_qualification(&project_id, &service.id).as_ref(),
                node_basis.as_ref().map(|basis| basis.digest.as_str()),
            );
            if !qualified {
                return Err(sdable_core::error::ErrorInput::message(format!(
                    "service {} is not ready; prepare it in Settings before selecting it",
                    service.id
                )));
            }
        }
        let write_app = app.clone();
        let write_project = project_id.clone();
        let write_change = change_id.clone();
        let selection = crate::control_plane::blocking::run(
            "Change runtime selection commit",
            move || {
                let state = write_app.state::<RegistryState>();
                require_change_capability(
                    "Edit Runtime Selection",
                    load_change_runtime(&state, &write_project, &write_change)?
                        .capabilities
                        .edit_runtime_selection,
                )?;
                state.runtime.update_store(&write_project, |store| {
                    let revision = store
                        .selection(&write_change)
                        .map_or(0, |selection| selection.revision);
                    if revision != expected_revision {
                        return Err(sdable_core::error::ErrorInput::message(format!(
                            "runtime selection revision conflict: expected {expected_revision}, current {revision}"
                        )));
                    }
                    store.set_selection(proposed).map_err(ErrorInput::source)
                })
            },
        )
        .await?;
        emit_preview_projection_invalidation(&state, &project_id);
        let mut effective = selection;
        if effective.inherit_project_defaults {
            let snapshot_app = app.clone();
            let snapshot_project = project_id.clone();
            let basis = node_basis.as_ref().map(|basis| basis.digest.clone());
            effective.selected_service_ids = crate::control_plane::blocking::run(
                "Change runtime selection readback",
                move || {
                    snapshot_app
                        .state::<RegistryState>()
                        .runtime
                        .snapshot(&snapshot_project)?
                        .ready_default_service_ids(&snapshot_project, basis.as_deref())
                        .map_err(ErrorInput::source)
                },
            )
            .await?
        }
        Ok(effective)
    })
}

#[tauri::command(root = "crate")]
pub fn get_project_runtime_targets(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<Vec<sdable_core::runtime::ServiceId>, crate::response::CommandError> {
    crate::command_error_scope!("get_project_runtime_targets", {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        Ok(state
            .runtime
            .snapshot(&project)?
            .default_service_ids(&project))
    })
}

#[tauri::command(root = "crate")]
pub fn set_project_runtime_targets(
    state: State<'_, RegistryState>,
    project_id: String,
    service_ids: Vec<String>,
) -> Result<Vec<sdable_core::runtime::ServiceId>, crate::response::CommandError> {
    crate::command_error_scope!("set_project_runtime_targets", {
        set_runtime_targets(&state, ProjectId::from(project_id), service_ids)
    })
}

#[tauri::command(root = "crate")]
pub async fn service_bundle_configuration(
    app: tauri::AppHandle,
    bundle_id: String,
    action: String,
    kind: Option<String>,
    configuration: Option<serde_json::Value>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    crate::command_error_scope!("service_bundle_configuration", async {
        let state = app.state::<RegistryState>();
        if !matches!(
            action.as_str(),
            "schema" | "template" | "templates" | "validate"
        ) {
            return Err("Unsupported configuration operation".into());
        }
        let id = crate::preview_bundle::PreviewBundleId::parse(&bundle_id)?;
        let bundle_app = app.clone();
        let prepared = crate::control_plane::blocking::run(
            "Service Bundle configuration material",
            move || {
                let state = bundle_app.state::<RegistryState>();
                let guard = state.preview_providers.bundles().service_guard(false)?;
                let available = state
                    .preview_providers
                    .bundles()
                    .configuration_material_available(id, None)?;
                let reference = available
                    .then(|| state.preview_providers.bundles().service_reference(id))
                    .transpose()?;
                Ok((guard, reference))
            },
        )
        .await?;
        let (_bundle_guard, reference) = prepared;
        let Some(reference) = reference else {
            return Ok(
                serde_json::json!({"availability":"unavailable","bundle":null,"result":null}),
            );
        };
        let node = super::execution_readiness::node_execution_basis_async(&state)
            .await?
            .command;
        let result = crate::service_bundle::call(state.preview_providers.bundles(),&node,&reference,
            serde_json::json!({"protocolVersion":1,"bundleId":bundle_id,"action":action,"kind":kind,"configuration":configuration}),std::time::Duration::from_secs(30)).await?;
        Ok(serde_json::json!({"bundle":reference,"result":result}))
    })
}

pub(super) async fn save_service_configuration(
    state: &RegistryState,
    project_id: &ProjectId,
    service_id: Option<String>,
    service: ServiceConfigurationInput,
    expected_revision: Option<u64>,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    let guard_app = state.app_handle.clone();
    let _bundle_guard =
        crate::control_plane::blocking::run("Service configuration component guard", move || {
            guard_app
                .state::<RegistryState>()
                .preview_providers
                .bundles()
                .service_guard(false)
        })
        .await?;
    let id = service_id
        .map(|value| sdable_core::runtime::ServiceId::parse(value).map_err(agents::tool_rejection))
        .transpose()?;
    let dependencies = match id.as_ref() {
        Some(id) => {
            let snapshot_app = state.app_handle.clone();
            let snapshot_project = project_id.clone();
            let snapshot_id = id.clone();
            let current = crate::control_plane::blocking::run(
                "Service configuration observation",
                move || {
                    snapshot_app
                        .state::<RegistryState>()
                        .runtime
                        .snapshot(&snapshot_project)?
                        .service(&snapshot_project, &snapshot_id)
                        .ok_or_else(|| agents::tool_rejection("Service is not configured"))
                },
            )
            .await?;
            if expected_revision != Some(current.revision) {
                return Err(agents::tool_rejection(
                    "Service configuration changed; reload before saving",
                ));
            }
            current.depends_on_service_ids.clone()
        }
        None => Vec::new(),
    };
    let node = super::execution_readiness::node_execution_basis_async(state)
        .await?
        .command;
    let configuration = resolve_configuration_input_with_node(
        state.preview_providers.bundles(),
        &node,
        service,
        dependencies,
    )
    .await?;
    let write_app = state.app_handle.clone();
    let write_project = project_id.clone();
    let service = crate::control_plane::blocking::run("Service configuration commit", move || {
        write_app
            .state::<RegistryState>()
            .runtime
            .update_store(&write_project, |next| {
                match id {
                    Some(id) => next.update_service_configuration(
                        write_project.clone(),
                        id,
                        configuration,
                        expected_revision.ok_or("Service revision is required")?,
                    ),
                    None => next.create_service(write_project.clone(), configuration),
                }
                .map_err(ErrorInput::source)
            })
    })
    .await?;
    Ok(service)
}

#[allow(
    clippy::disallowed_methods,
    reason = "ACP Service mutation handlers execute on their dedicated synchronous bridge thread"
)]
pub(super) fn save_service_configuration_blocking(
    state: &RegistryState,
    project: &ProjectId,
    id: Option<String>,
    service: ServiceConfigurationInput,
    revision: Option<u64>,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ErrorInput> {
    tauri::async_runtime::block_on(save_service_configuration(
        state, project, id, service, revision,
    ))
}

#[cfg(test)]
mod tests;

pub(super) fn set_runtime_targets(
    state: &RegistryState,
    project: ProjectId,
    service_ids: Vec<String>,
) -> Result<Vec<sdable_core::runtime::ServiceId>, ErrorInput> {
    ensure_registered_project(&state, &project)?;
    let ids = service_ids
        .into_iter()
        .map(|value| sdable_core::runtime::ServiceId::parse(value).map_err(agents::tool_rejection))
        .collect::<Result<Vec<_>, _>>()?;
    let result = state.runtime.update_store(&project, |store| {
        store
            .set_default_service_ids(&project, ids)
            .map_err(ErrorInput::source)?;
        Ok(store.default_service_ids(&project))
    })?;
    emit_preview_projection_invalidation(&state, &project);
    Ok(result)
}
